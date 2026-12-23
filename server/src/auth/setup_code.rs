use std::sync::{Mutex, PoisonError};

use sqlx::SqlitePool;
use tracing::warn;

use super::{
    secret::{digests_match, random_hex, sha256},
    user,
};
use crate::error::AppError;

/// The target of this module's log lines, which `LOG_LEVEL` never hides.
pub const TARGET: &str = module_path!();

/// A one-time code that proves whoever creates the first account can read
/// the server's log. Without it, whoever reached a fresh install first (a
/// scanner that found the new hostname in certificate logs, a page using DNS
/// rebinding on the LAN) would become its admin.
#[derive(Default)]
pub struct SetupCode {
    digest: Mutex<Option<[u8; 32]>>,
}

impl SetupCode {
    /// While no account exists, makes a new code and logs it. Returns it, for tests.
    pub async fn offer(&self, db: &SqlitePool) -> Result<Option<String>, AppError> {
        if user::any_exists(db).await? {
            return Ok(None);
        }
        let hex = random_hex::<8>()?;
        let code = format!(
            "{}-{}-{}-{}",
            &hex[..4],
            &hex[4..8],
            &hex[8..12],
            &hex[12..]
        );
        *self.lock() = Some(sha256(&normalize(&code)));
        // The one secret this server logs, on purpose: the log is where only
        // the operator can read it, and it is useless once setup is done.
        // `telemetry` shows it whatever `LOG_LEVEL` says: the operator must act.
        warn!(
            setup_code = %code,
            "no account yet, open the web app and create the admin with this setup code"
        );
        Ok(Some(code))
    }

    /// Whether `attempt` is the code, ignoring case, spaces and dashes.
    pub fn matches(&self, attempt: &str) -> bool {
        let attempt = sha256(&normalize(attempt));
        self.lock()
            .as_ref()
            .is_some_and(|digest| digests_match(digest, &attempt))
    }

    /// Setup is done: the code stops working.
    pub fn retire(&self) {
        *self.lock() = None;
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<[u8; 32]>> {
        self.digest.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn normalize(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}
