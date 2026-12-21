use std::{sync::LazyLock, time::Duration};

use tokio::{sync::Semaphore, task::spawn_blocking, time::timeout};

use crate::error::AppError;

pub const MIN_LENGTH: usize = 12;
pub const MAX_LENGTH: usize = 256;

// Argon2id with the crate defaults (19 MiB, 2 passes, 1 lane: OWASP's first
// recommendation) costs memory per hash, so only two run at once: a burst of
// sign-in attempts queues instead of exhausting a small server's RAM. The
// queue is short, so a flood answers 503 rather than holding the owner's
// sign-in forever.
static HASHING: Semaphore = Semaphore::const_new(2);
const MAX_WAIT: Duration = Duration::from_secs(5);

// Accounts that do not exist are checked against this, so a wrong username
// takes as long as a wrong password and does not reveal which accounts exist.
static UNKNOWN_USER: LazyLock<String> =
    LazyLock::new(|| password_auth::generate_hash("no account has this password"));

/// The PHC string (algorithm, parameters, salt, hash) to store.
pub async fn hash(password: String) -> Result<String, AppError> {
    off_thread(move || password_auth::generate_hash(password)).await
}

/// Constant-time check of `password` against a stored hash, or against a
/// throwaway hash when there is no account.
pub async fn verify(password: String, stored: Option<String>) -> Result<bool, AppError> {
    off_thread(move || {
        let stored = stored.as_deref().unwrap_or(&UNKNOWN_USER);
        password_auth::verify_password(password, stored).is_ok()
    })
    .await
}

/// Hashing takes tens of milliseconds of CPU, so it stays off the async
/// threads. The permit moves into the blocking task: if the client goes away
/// the hash still runs to the end, and still counts against the limit.
async fn off_thread<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
) -> Result<T, AppError> {
    let permit = timeout(MAX_WAIT, HASHING.acquire())
        .await
        .map_err(|_| AppError::Busy)?
        .map_err(|error| AppError::Internal(error.into()))?;
    spawn_blocking(move || {
        let _permit = permit;
        job()
    })
    .await
    .map_err(|error| AppError::Internal(error.into()))
}
