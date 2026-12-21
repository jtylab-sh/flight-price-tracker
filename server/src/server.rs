use std::net::Ipv4Addr;

use tokio::{
    net::TcpListener,
    signal::unix::{SignalKind, signal},
};
use tracing::{info, warn};

use crate::{airports, config::Config, db, error::BoxError, http};

/// Runs the HTTP server until SIGTERM or Ctrl-C, then lets open requests finish.
pub async fn serve(config: &Config) -> Result<(), BoxError> {
    let airports = airports::init()?;
    info!(airports, "airport data loaded");
    let db = db::connect(&config.database_url).await?;
    if !config.web_dist.join("index.html").is_file() {
        warn!(web_dist = %config.web_dist.display(), "web app not found, serving the api only");
    }
    let app = http::app(db.clone(), &config.web_dist);
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, config.port)).await?;
    let mut terminate = signal(SignalKind::terminate())?;
    let shutdown = async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
        }
        info!("shutting down");
    };

    info!(port = config.port, "listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown)
        .await?;
    db.close().await;
    Ok(())
}
