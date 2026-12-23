//! Calls to one source: one at a time with a gap between them, each taken
//! from the source's caps before it is sent. A source without a quota is
//! retried while the failure is temporary and its wait is short; a search that
//! may cost money is never sent twice.

use std::time::Duration;

use sqlx::SqlitePool;
use tokio::time::{Instant, sleep, sleep_until};
use tracing::{debug, error, warn};

use super::{
    Answer, Cause, CheckFailure, FetchError, Provider, Request, SkipReason, Source, holds, usage,
};
use crate::dates;

/// Calls per request at most, the first one included.
const MAX_ATTEMPTS: u32 = 3;
/// The wait before the first retry; it triples with each retry.
const FIRST_RETRY_WAIT: Duration = Duration::from_secs(5);
/// The longest a check waits for a source. One that asks to wait longer is
/// held for the whole server: the trip's other sources are asked instead.
const MAX_RETRY_WAIT: Duration = Duration::from_secs(60);
/// The longest a source's `Retry-After` holds it.
const MAX_HOLD: Duration = Duration::from_secs(24 * 3600);
/// A source that refuses us, redirects us or stops answering JSON.
const BLOCKED_HOLD: Duration = Duration::from_secs(3600);
/// A source that bills its answers when we can no longer read them.
const UNREADABLE_HOLD: Duration = Duration::from_secs(24 * 3600);

/// A source and the state of its calls, shared by every trip.
pub struct Paced {
    provider: Box<dyn Provider>,
    /// No call before this: the gap after the last one, or longer when the
    /// source asked to wait.
    next_call: Instant,
    /// A request failed, its retries too, and none was answered since: each
    /// is sent once, so a source that is down holds up the trips less.
    failing: bool,
}

/// Why a source's calls stopped.
pub enum Stop {
    /// No call was sent: one of its caps is reached, or it has nothing for
    /// this trip (its currency).
    Skipped(SkipReason),
    /// This request gave nothing; the source's other requests may.
    Refused(FetchError),
    /// The source is done for this check.
    Failed(FetchError),
    Database(sqlx::Error),
}

impl From<sqlx::Error> for Stop {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error)
    }
}

impl Paced {
    pub fn new(provider: Box<dyn Provider>) -> Self {
        Self {
            provider,
            next_call: Instant::now(),
            failing: false,
        }
    }

    pub fn source(&self) -> Source {
        self.provider.source()
    }

    pub fn provider(&self) -> &dyn Provider {
        self.provider.as_ref()
    }

    /// Whether the source has a quota.
    pub fn capped(&self) -> bool {
        self.provider.capabilities().limits.is_some()
    }

    /// One request, retried while the failure is temporary if the source has
    /// no quota. `calls` counts the calls sent.
    pub async fn call(
        &mut self,
        db: &SqlitePool,
        request: &Request,
        calls: &mut u32,
    ) -> Result<Answer, Stop> {
        let (source, capabilities) = (self.source(), self.provider.capabilities());
        let mut attempt = 1;
        loop {
            let day = dates::today();
            usage::reserve(db, source, capabilities.limits, day)
                .await?
                .map_err(Stop::Skipped)?;
            self.pace(capabilities.min_call_gap).await;
            *calls += 1;
            debug!(cache_key = %request.cache_key, attempt, "price request");
            let error = match self.provider.fetch(request).await {
                Ok(answer) => {
                    self.failing = false;
                    return Ok(answer);
                }
                Err(error) => error,
            };
            if let Some(wait) = error.retry_after {
                let asked = Instant::now() + wait.min(MAX_RETRY_WAIT);
                self.next_call = self.next_call.max(asked);
            }
            if error.free {
                usage::refund(db, source, day).await?;
            }
            // A source with a quota may bill a failed call, even one its
            // answer calls free: never sent again.
            let capped = capabilities.limits.is_some();
            let billed = capped && !error.free;
            if capped || self.failing || !retryable(&error, attempt) {
                return Err(self.stop(db, error, billed).await?);
            }
            let wait = retry_wait(attempt, error.retry_after);
            let wait_secs = wait.as_secs();
            let provider = source.as_str();
            warn!(provider, error = %error, wait_secs, "price request failed, retrying");
            sleep(wait).await;
            attempt += 1;
        }
    }

    /// What a failure that is not retried means for the source. One that
    /// asks to wait or blocks us is held for the whole server; one that only
    /// fails is not, since it may fail for this trip alone.
    async fn stop(
        &mut self,
        db: &SqlitePool,
        error: FetchError,
        billed: bool,
    ) -> Result<Stop, sqlx::Error> {
        if error.cause == Cause::Currency {
            return Ok(Stop::Skipped(SkipReason::Currency));
        }
        if error.failure == CheckFailure::BadAnswer && !billed {
            return Ok(Stop::Refused(error));
        }
        let again = std::mem::replace(&mut self.failing, true);
        let mut wait = hold_for(&error);
        if again && error.failure == CheckFailure::BadAnswer {
            let provider = self.source().as_str();
            error!(provider, error = %error, "price source unreadable, held for a day");
            wait = Some(UNREADABLE_HOLD);
        }
        if let Some(wait) = wait {
            hold(db, self.source(), wait, error.failure).await?;
        }
        Ok(Stop::Failed(error))
    }

    async fn pace(&mut self, gap: Duration) {
        sleep_until(self.next_call).await;
        self.next_call = Instant::now() + gap;
    }
}

/// The hold for the whole server a failure asks for, as a check sets it: a
/// `Retry-After` too long to wait for, or a source that blocks us. Explore,
/// which calls without waiting, sets the same holds.
pub fn hold_for(error: &FetchError) -> Option<Duration> {
    let long = error.retry_after.filter(|wait| *wait > MAX_RETRY_WAIT);
    let blocked = (error.cause == Cause::Blocked).then_some(BLOCKED_HOLD);
    long.map(|wait| wait.min(MAX_HOLD)).max(blocked)
}

/// Holds `source` for `wait` from now.
pub async fn hold(
    db: &SqlitePool,
    source: Source,
    wait: Duration,
    reason: CheckFailure,
) -> Result<(), sqlx::Error> {
    let secs = i64::try_from(wait.as_secs()).unwrap_or(i64::MAX);
    holds::set(db, source, dates::now().saturating_add(secs), reason).await
}

/// A temporary failure of its own (not a block, not a currency the source
/// lacks) with a short wait, retried a few times.
fn retryable(error: &FetchError, attempt: u32) -> bool {
    let short = error.retry_after.is_none_or(|wait| wait <= MAX_RETRY_WAIT);
    let plain = error.cause == Cause::Plain;
    plain && error.is_temporary() && short && attempt < MAX_ATTEMPTS
}

fn retry_wait(attempt: u32, retry_after: Option<Duration>) -> Duration {
    let backoff = FIRST_RETRY_WAIT.saturating_mul(3_u32.saturating_pow(attempt - 1));
    retry_after.unwrap_or(backoff).min(MAX_RETRY_WAIT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_wait_longer_each_time_and_respect_the_source() {
        assert_eq!(retry_wait(1, None), Duration::from_secs(5));
        assert_eq!(retry_wait(2, None), Duration::from_secs(15));
        assert_eq!(retry_wait(1, Some(Duration::ZERO)), Duration::ZERO);
        let limited = |retry_after| FetchError {
            retry_after,
            ..FetchError::new(CheckFailure::RateLimited, "429")
        };
        assert!(retryable(&limited(Some(MAX_RETRY_WAIT)), 1));
        assert!(!retryable(&limited(Some(MAX_RETRY_WAIT)), MAX_ATTEMPTS));
        // A source that asks for an hour is left for the next sources.
        assert!(!retryable(&limited(Some(Duration::from_secs(3600))), 1));
        let refused = FetchError::new(CheckFailure::TokenRefused, "401");
        assert!(!retryable(&refused, 1));
        // A source that blocks us is not asked again in this check.
        assert!(!retryable(&limited(None).caused(Cause::Blocked), 1));
    }
}
