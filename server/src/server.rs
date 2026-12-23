use std::{
    io,
    net::{Ipv4Addr, SocketAddr},
    time::Duration,
};

use axum::serve::{Listener, ListenerExt};
use tokio::{
    net::{TcpListener, TcpStream},
    signal::unix::{SignalKind, signal},
    sync::watch,
};
use tracing::{debug, info, warn};

use crate::{
    airports,
    alerts::Notifier,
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

/// Runs the HTTP server and the price checker until SIGTERM or Ctrl-C, then
/// lets open requests finish and stops the checker and the safety list refresh.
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
    let app = http::app(state, &config.web_dist);
    let listener = listen(config.port).await?;
    let mut terminate = signal(SignalKind::terminate())?;
    let shutdown = async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
        }
        info!("shutting down");
        // The checker may be gone already; then there is nothing to stop.
        let _ = stop.send(true);
    };

    info!(port = config.port, "listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await?;
    for task in checker.into_iter().chain(refresh) {
        task.await?;
    }
    db.close().await;
    Ok(())
}

/// A file goes out as its headers, then its body. On a kept connection the
/// system would hold the body back until the headers are confirmed, about
/// 40 ms, so that wait is switched off.
async fn listen(port: u16) -> io::Result<impl Listener<Io = TcpStream, Addr = SocketAddr>> {
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port)).await?;
    Ok(listener.tap_io(|stream| {
        if let Err(error) = stream.set_nodelay(true) {
            debug!(%error, "nodelay not set");
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn accepted_connections_send_at_once() {
        let mut listener = listen(0).await.unwrap();
        let address = (Ipv4Addr::LOCALHOST, listener.local_addr().unwrap().port());
        let client = TcpStream::connect(address).await.unwrap();

        let (stream, _) = listener.accept().await;

        assert!(stream.nodelay().unwrap());
        drop(client);
    }
}
