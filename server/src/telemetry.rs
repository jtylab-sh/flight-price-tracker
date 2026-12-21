use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};

use crate::{config::LogFormat, error::BoxError};

/// Installs the global subscriber. The only place that does.
pub fn init(level: &str, format: LogFormat) -> Result<(), BoxError> {
    let registry = tracing_subscriber::registry().with(EnvFilter::try_new(level)?);
    // stderr, so command output on stdout (`fpt openapi`) stays clean.
    let layer = fmt::layer().with_writer(std::io::stderr);
    match format {
        LogFormat::Pretty => registry.with(layer.pretty()).try_init()?,
        LogFormat::Json => registry.with(layer.json().flatten_event(true)).try_init()?,
    }
    Ok(())
}
