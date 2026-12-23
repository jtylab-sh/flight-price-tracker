use std::{io, net::Ipv4Addr, time::Duration};

use axum::{Router, serve::ListenerExt};
use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
    sync::watch,
    time::sleep,
};
use tracing::{debug, info, warn};

use crate::{
    airports,
    alerts::{self, Notifier},
    checker,
    config::Config,
    db,
    error::BoxError,
    http,
    providers::{self, Engine},
    safety_lists,
    state::AppState,
    trips::TripSettings,
};

/// How long open requests may take to finish once the server stops. Docker
/// kills a container 10 seconds after asking it to stop. Short in tests.
const GRACE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 5 });

/// Runs the HTTP server and the background tasks until SIGTERM or Ctrl-C,
/// then stops the tasks and gives open requests `GRACE` to finish.
pub async fn serve(config: &Config) -> Result<(), BoxError> {
    let schedule = config.digest.schedule()?;
    let airports = airports::init()?;
    info!(airports, "airport data loaded");
    let db = db::connect(&config.database_url).await?;
    if !config.web_dist.join("index.html").is_file() {
        warn!(web_dist = %config.web_dist.display(), "web app not found, serving the api only");
    }
    let setup = providers::configured(config)?;
    let settings = TripSettings::new(config, setup.sources);
    let mut state = AppState::new(db.clone(), config.public_url.as_ref())
        .with_trips(settings)
        .with_digest(schedule)
        .with_explorer(setup.explorer);
    match &config.apprise_url.0 {
        Some(apprise_url) => {
            let notifier = Notifier::new(apprise_url, config.public_url.as_ref())?;
            state = state.with_notifier(notifier);
        }
        None => warn!(hint = "set APPRISE_URL", "alerts are off"),
    }
    state.auth.setup_code.offer(&db).await?;
    let (stop, stopped) = watch::channel(false);
    let checker = if setup.providers.is_empty() {
        warn!(
            hint = "set TRAVELPAYOUTS_TOKEN, SERPAPI_KEY or RYANAIR_ENABLED",
            "no price source configured"
        );
        None
    } else {
        let engine = Engine::new(setup.providers, db.clone());
        Some(checker::spawn(engine, &state, stopped))
    };
    let refresh = match config.safety_list_refresh_days {
        0 => {
            info!("safety list refresh is off");
            None
        }
        days => {
            let every = Duration::from_secs(u64::from(days) * 86_400);
            Some(safety_lists::spawn(db.clone(), every, stop.subscribe())?)
        }
    };
    let sender = state
        .notifier
        .clone()
        .map(|notifier| alerts::spawn(notifier, &state, stop.subscribe()));
    let app = http::app(state, &config.web_dist);
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, config.port)).await?;
    let mut terminate = signal(SignalKind::terminate())?;
    let stopping = stop.subscribe();
    tokio::spawn(async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
        }
        info!("shutting down");
        // Every task may be gone already; then there is nothing to stop.
        let _ = stop.send(true);
    });

    info!(port = config.port, "listening");
    answer(listener, app, stopping).await?;
    for task in checker.into_iter().chain(sender).chain(refresh) {
        task.await?;
    }
    db.close().await;
    Ok(())
}

/// Answers requests until `stopping` changes, then gives the open ones
/// `GRACE` to finish: one that waits for a slow service, or a connection
/// that never sends the rest of its request, must not keep the server up.
async fn answer(
    listener: TcpListener,
    app: Router,
    mut stopping: watch::Receiver<bool>,
) -> io::Result<()> {
    let mut stopped = stopping.clone();
    let shutdown = async move {
        let _ = stopped.changed().await;
    };
    // Without this a file's body waits until its headers are confirmed, 40 ms.
    let listener = listener.tap_io(|stream| {
        if let Err(error) = stream.set_nodelay(true) {
            debug!(%error, "nodelay not set");
        }
    });
    let server = axum::serve(listener, app).with_graceful_shutdown(shutdown);
    let overdue = async {
        let _ = stopping.changed().await;
        sleep(GRACE).await;
    };
    tokio::select! {
        served = server.into_future() => served,
        () = overdue => {
            warn!("open requests cut short");
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::{io::AsyncWriteExt, net::TcpStream, time::timeout};

    use super::*;

    #[tokio::test]
    async fn a_request_that_never_ends_does_not_keep_the_server_up() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let mut half_sent = TcpStream::connect(listener.local_addr().unwrap())
            .await
            .unwrap();
        half_sent.write_all(b"GET / HTTP/1.1\r\n").await.unwrap();
        let (stop, stopping) = watch::channel(false);
        let stopped = async {
            sleep(Duration::from_millis(100)).await;
            stop.send(true).unwrap();
        };
        let answering = timeout(GRACE * 3, answer(listener, Router::new(), stopping));
        let (answered, ()) = tokio::join!(answering, stopped);
        answered.unwrap().unwrap();
    }
}
