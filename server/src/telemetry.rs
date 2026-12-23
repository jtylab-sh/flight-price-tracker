use tracing::{Metadata, warn};
use tracing_subscriber::{
    EnvFilter,
    filter::{FilterFn, LevelFilter, filter_fn},
    fmt,
    layer::SubscriberExt,
    util::SubscriberInitExt,
};

use crate::{config::LogFormat, error::BoxError};

/// The target of the lines an operator cannot do without, such as the setup
/// code and why the server stopped: `LOG_LEVEL` never hides them.
pub const ALWAYS: &str = "fpt::always";

/// How the modules that log here begin: their names alone are a `LOG_LEVEL`.
const MODULES: [&str; 7] = ["axum", "fpt", "h2", "hyper", "reqwest", "sqlx", "tower"];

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
    if !understood(level) {
        warn!(
            target: ALWAYS,
            value = level,
            used = "info",
            allowed = "error, warn, info, debug, trace or off, also by module: info,tower_http=debug",
            "LOG_LEVEL not understood"
        );
    }
    Ok(())
}

/// What `LOG_LEVEL` lets through, `info` when it is not understood, and
/// always the lines for `ALWAYS`.
fn filter(level: &str) -> Result<EnvFilter, BoxError> {
    let level = if understood(level) { level } else { "info" };
    let always = format!("{ALWAYS}=warn").parse()?;
    Ok(EnvFilter::try_new(level)?.add_directive(always))
}

/// Whether some part of `level` lets log lines through on purpose. To
/// `EnvFilter` a word that is no level names a module, and everything else
/// is dropped: a typo would leave the log empty.
fn understood(level: &str) -> bool {
    let on_purpose = |part: &str| {
        let module = part.split(['=', '[']).next().unwrap_or_default();
        let is_path = module
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_:".contains(c));
        let known = MODULES.iter().any(|known| module.starts_with(known));
        part.parse::<LevelFilter>().is_ok() || is_path && (known || part.contains(['=', '[']))
    };
    level.split(',').any(on_purpose) && EnvFilter::try_new(level).is_ok()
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
    fn what_an_operator_needs_shows_whatever_the_level_says() {
        for level in ["error", "off", "0", "info,fpt=off", "tower_http=debug", ""] {
            let logged = logged(level, || {
                tracing::warn!(target: ALWAYS, "setup code");
                tracing::warn!(target: "fpt::auth", "another warning");
            });
            assert!(logged.contains("setup code"), "{level}: {logged}");
            assert!(!logged.contains("another warning"), "{level}: {logged}");
        }
    }

    #[test]
    fn a_level_that_is_not_understood_is_info() {
        let shows = |level: &str| {
            let logged = logged(level, || {
                tracing::info!(target: "fpt::server", "ours");
                tracing::debug!(target: "tower_http::trace", "theirs");
            });
            (logged.contains("ours"), logged.contains("theirs"))
        };
        for typo in [
            "loud",
            "warning",
            "info ",
            "debug\r",
            "info;tower_http=debug",
            "info tower_http=debug",
            "info, tower_http=debug",
            "info,fpt=verbose",
        ] {
            assert!(!understood(typo), "{typo}");
            assert_eq!(shows(typo), (true, false), "{typo}");
        }
        // A module alone means everything it logs.
        for (level, shown) in [
            ("INFO", (true, false)),
            ("3", (true, false)),
            ("off", (false, false)),
            ("info,tower_http", (true, true)),
            ("info,[request]", (true, false)),
            ("info,debgu", (true, false)),
            ("fpt", (true, false)),
            ("fpt::server", (true, false)),
            ("tower_http", (false, true)),
            ("tower_http=debug", (false, true)),
        ] {
            assert!(understood(level), "{level}");
            assert_eq!(shows(level), shown, "{level}");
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
