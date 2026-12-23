use tracing::Metadata;
use tracing_subscriber::{
    EnvFilter,
    filter::{FilterFn, LevelFilter, filter_fn},
    fmt,
    layer::SubscriberExt,
    util::SubscriberInitExt,
};

use crate::{auth::SETUP_CODE_TARGET, config::LogFormat, error::BoxError};

/// Installs the global subscriber. The only place that does.
pub fn init(level: &str, format: LogFormat) -> Result<(), BoxError> {
    let registry = tracing_subscriber::registry()
        .with(filter(level)?)
        .with(quiet_libraries());
    // stderr, so command output on stdout (`fpt openapi`) stays clean.
    let layer = fmt::layer().with_writer(std::io::stderr);
    match format {
        LogFormat::Pretty => registry.with(layer.pretty()).try_init()?,
        LogFormat::Json => registry.with(layer.json().flatten_event(true)).try_init()?,
    }
    Ok(())
}

/// `LOG_LEVEL`, if it can be read. A word that is no level is the name of a
/// module to `EnvFilter`, which then drops everything else: a typo would
/// leave the log empty.
pub fn check_level(level: &str) -> Result<String, String> {
    let known = |part: &str| part.contains('=') || part.parse::<LevelFilter>().is_ok();
    if level.split(',').all(known) && EnvFilter::try_new(level).is_ok() {
        return Ok(level.to_owned());
    }
    Err(
        "expected error, warn, info, debug, trace or off, or levels by module such as \
        info,tower_http=debug"
            .to_owned(),
    )
}

/// What `LOG_LEVEL` lets through, and always the setup code: a new server
/// cannot be used without it, and the log is the only place it shows.
fn filter(level: &str) -> Result<EnvFilter, BoxError> {
    let setup_code = format!("{SETUP_CODE_TARGET}=warn").parse()?;
    Ok(EnvFilter::try_new(level)?.add_directive(setup_code))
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

    /// What `log` writes with `LOG_LEVEL` set to `level`.
    fn logged(level: &str, log: impl FnOnce()) -> String {
        let captured = Captured::default();
        let writer = captured.clone();
        let layer = fmt::layer().with_writer(move || writer.clone());
        let subscriber = tracing_subscriber::registry()
            .with(filter(level).unwrap())
            .with(quiet_libraries())
            .with(layer);
        tracing::subscriber::with_default(subscriber, log);
        String::from_utf8(captured.0.lock().unwrap().clone()).unwrap()
    }

    #[test]
    fn the_setup_code_shows_whatever_the_level_says() {
        for level in ["error", "off", "info,fpt=off", ""] {
            let logged = logged(level, || {
                tracing::warn!(target: SETUP_CODE_TARGET, "setup code");
                tracing::warn!(target: "fpt::auth", "another warning");
            });
            assert!(logged.contains("setup code"), "{level}: {logged}");
            assert!(!logged.contains("another warning"), "{level}: {logged}");
        }
    }

    #[test]
    fn a_level_that_cannot_be_read_is_refused() {
        for fine in [
            "error",
            "WARN",
            "off",
            "",
            "info,tower_http=debug,fpt=trace",
        ] {
            assert!(check_level(fine).is_ok(), "{fine}");
        }
        for typo in ["loud", "info,debgu", "info,fpt=verbose", "info, debug"] {
            assert!(check_level(typo).is_err(), "{typo}");
        }
    }

    #[test]
    fn library_logs_stay_off_whatever_the_level_says() {
        let level = "trace,rmcp=trace,webauthn_rs_core=trace,webauthn_rs_core::core=trace";
        let logged = logged(level, || {
            tracing::error!(target: "webauthn_rs_core::core", "challenge");
            tracing::trace!(target: "webauthn_rs::interface", "credential");
            tracing::error!(target: "rmcp::service", "refused");
            tracing::trace!(target: "fpt::auth", "ours");
        });
        assert!(logged.contains("ours"), "{logged}");
        assert!(!logged.contains("challenge"), "{logged}");
        assert!(!logged.contains("credential"), "{logged}");
        assert!(!logged.contains("refused"), "{logged}");
    }
}
