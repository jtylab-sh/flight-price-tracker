use tracing::Metadata;
use tracing_subscriber::{
    EnvFilter,
    filter::{FilterFn, filter_fn},
    fmt,
    layer::SubscriberExt,
    util::SubscriberInitExt,
};

use crate::{config::LogFormat, error::BoxError};

/// Installs the global subscriber. The only place that does.
pub fn init(level: &str, format: LogFormat) -> Result<(), BoxError> {
    let registry = tracing_subscriber::registry()
        .with(EnvFilter::try_new(level)?)
        .with(quiet_libraries());
    // stderr, so command output on stdout (`fpt openapi`) stays clean.
    let layer = fmt::layer().with_writer(std::io::stderr);
    match format {
        LogFormat::Pretty => registry.with(layer.pretty()).try_init()?,
        LogFormat::Json => registry.with(layer.json().flatten_event(true)).try_init()?,
    }
    Ok(())
}

/// webauthn-rs logs challenges and credentials at `trace`, and a client's
/// bad answer at `error`. The passkey handlers log what an operator needs,
/// so the library's events are off whatever `LOG_LEVEL` says: a filter of
/// its own on every target of the webauthn crates, which no `LOG_LEVEL`
/// directive, however precise, can turn back on. The same for rmcp: it logs
/// what a client sent at `trace`, and each client mistake at `warn` with an
/// id of the client's choice, however long.
fn quiet_libraries() -> FilterFn<fn(&Metadata<'_>) -> bool> {
    filter_fn(|metadata| {
        let from = |library: &str| metadata.target().starts_with(library);
        !from("webauthn") && !from("rmcp")
    })
}

#[cfg(test)]
mod tests {
    use std::{
        io::Write,
        sync::{Arc, Mutex},
    };

    use super::*;

    #[derive(Clone, Default)]
    struct Captured(Arc<Mutex<Vec<u8>>>);

    impl Write for Captured {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().write(bytes)
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn library_logs_stay_off_whatever_the_level_says() {
        let captured = Captured::default();
        let writer = captured.clone();
        let layer = fmt::layer().with_writer(move || writer.clone());
        let level = "trace,rmcp=trace,webauthn_rs_core=trace,webauthn_rs_core::core=trace";
        let subscriber = tracing_subscriber::registry()
            .with(EnvFilter::try_new(level).unwrap())
            .with(quiet_libraries())
            .with(layer);
        tracing::subscriber::with_default(subscriber, || {
            tracing::error!(target: "webauthn_rs_core::core", "challenge");
            tracing::trace!(target: "webauthn_rs::interface", "credential");
            tracing::error!(target: "rmcp::service", "refused");
            tracing::trace!(target: "fpt::auth", "ours");
        });

        let logged = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
        assert!(logged.contains("ours"), "{logged}");
        assert!(!logged.contains("challenge"), "{logged}");
        assert!(!logged.contains("credential"), "{logged}");
        assert!(!logged.contains("refused"), "{logged}");
    }
}
