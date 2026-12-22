use std::net::Ipv4Addr;

use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
    sync::watch,
};
use tracing::{info, warn};

use crate::{
    airports,
    alerts::Notifier,
    checker,
    config::Config,
    db,
    error::BoxError,
    http,
    providers::{self, Engine},
    state::AppState,
    trips::TripSettings,
};

/// Runs the HTTP server and the price checker until SIGTERM or Ctrl-C, then
/// lets open requests finish and stops the checker.
pub async fn serve(config: &Config) -> Result<(), BoxError> {
    let airports = airports::init()?;
    info!(airports, "airport data loaded");
    let db = db::connect(&config.database_url).await?;
    if !config.web_dist.join("index.html").is_file() {
        warn!(web_dist = %config.web_dist.display(), "web app not found, serving the api only");
    }
    let provider = providers::configured(config)?;
    let capabilities = provider.as_ref().map(|provider| provider.capabilities());
    let settings = TripSettings::new(config, capabilities);
    let mut state = AppState::new(db.clone(), config.public_url.as_ref()).with_trips(settings);
    match &config.apprise_url.0 {
        Some(apprise_url) => {
            let notifier = Notifier::new(apprise_url, config.public_url.as_ref())?;
            state = state.with_notifier(notifier);
        }
        None => warn!(hint = "set APPRISE_URL", "alerts are off"),
    }
    state.auth.setup_code.offer(&db).await?;
    let (stop, stopped) = watch::channel(false);
    let checker = match provider {
        Some(provider) => {
            let engine = Engine::new(provider, db.clone());
            Some(checker::spawn(engine, &state, stopped))
        }
        None => {
            warn!(
                hint = "set TRAVELPAYOUTS_TOKEN",
                "no price source configured"
            );
            None
        }
    };
    let app = http::app(state, &config.web_dist);
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, config.port)).await?;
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
    if let Some(checker) = checker {
        checker.await?;
    }
    db.close().await;
    Ok(())
}
