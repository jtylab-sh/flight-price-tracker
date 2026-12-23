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
    db, describe,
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
    let describer = describe::configured(&config.describe)?;
    let airports = airports::init()?;
    info!(airports, "airport data loaded");
    // First what another server may hold, the port and the database: one
    // that cannot start must not check a trip.
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, config.port))
        .await
        .map_err(|error| format!("cannot listen on port {}: {error}", config.port))?;
    let db = db::connect(&config.database_url).await?;
    let _lock = db::lock(&db)?;
    if !config.web_dist.join("index.html").is_file() {
        warn!(web_dist = %config.web_dist.display(), "web app not found, serving the api only");
    }
    let setup = providers::configured(config)?;
    let settings = TripSettings::new(config, setup.sources);
    let mut state = AppState::new(db.clone(), config.public_url.0.as_ref())
        .with_trips(settings)
        .with_digest(schedule)
        .with_explorer(setup.explorer)
        .with_describer(describer);
    match &config.apprise_url.0 {
        Some(apprise_url) => {
            let notifier = Notifier::new(apprise_url, config.public_url.0.as_ref())?;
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
    use clap::Parser;
    use tokio::{io::AsyncWriteExt, net::TcpStream, time::timeout};

    use super::*;
    use crate::{healthcheck, testing::TempDb};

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

    fn config(port: u16, file: &TempDb) -> Config {
        let (port, url) = (port.to_string(), file.url());
        let offline = ["--safety-list-refresh-days", "0"];
        let config = ["fpt", "--port", &port, "--database-url", &url];
        Config::try_parse_from([&config[..], &offline].concat()).unwrap()
    }

    /// Why a server on `port` and the database in `file` does not start.
    async fn refused(port: u16, file: &TempDb) -> String {
        let config = config(port, file);
        let served = timeout(Duration::from_secs(60), serve(&config)).await;
        served.expect("it started").unwrap_err().to_string()
    }

    #[tokio::test]
    async fn a_second_server_stops_before_it_starts_anything() {
        let first = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).await.unwrap();
        let port = first.local_addr().unwrap().port();
        let file = TempDb::new("second-server");
        let error = refused(port, &file).await;
        assert!(error.contains(&port.to_string()), "{error}");
        assert!(
            !std::fs::exists(&file.0).unwrap(),
            "the database comes later"
        );
        drop(first);

        let config = config(port, &file);
        let second = async {
            while healthcheck::check(port).await.is_err() {
                sleep(Duration::from_millis(20)).await;
            }
            refused(0, &file).await
        };
        let error = tokio::select! {
            ended = serve(&config) => panic!("the first server ended: {ended:?}"),
            error = second => error,
        };
        assert!(error.contains("another server"), "{error}");
    }
}
