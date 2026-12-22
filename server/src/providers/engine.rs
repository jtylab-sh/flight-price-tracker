use std::{collections::BTreeMap, time::Duration};

use sqlx::SqlitePool;
use time::Date;
use tokio::time::{Instant, sleep, sleep_until};
use tracing::{debug, warn};

use super::{Capabilities, CheckFailure, FetchError, Provider, Query, Quote, Request, cache};

/// Calls per request at most, the first one included.
const MAX_ATTEMPTS: u32 = 3;
/// The wait before the first retry; it triples with each retry.
const FIRST_RETRY_WAIT: Duration = Duration::from_secs(5);
const MAX_RETRY_WAIT: Duration = Duration::from_secs(60);
/// The longest a source's `Retry-After` holds every call back.
const MAX_HOLD: Duration = Duration::from_secs(3600);

/// Answers queries from one provider. Owns the request cache, the pacing
/// of calls (one at a time, a gap between them), retries and call counts.
pub struct Engine {
    provider: Box<dyn Provider>,
    db: SqlitePool,
    last_call: Option<Instant>,
    /// No call before this: the source asked to wait. It holds for every
    /// trip, so the next trips wait instead of failing too.
    not_before: Option<Instant>,
}

/// The quotes for a query and what they cost.
#[derive(Debug, Default)]
pub struct Fetched {
    /// The cheapest quote per itinerary, inside the query.
    pub quotes: Vec<Quote>,
    /// Calls sent to the source, retries included.
    pub calls: u32,
    /// Requests answered from the cache.
    pub cached: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum QuoteError {
    #[error(transparent)]
    Source(#[from] FetchError),
    #[error("database error")]
    Database(#[from] sqlx::Error),
}

impl QuoteError {
    pub fn failure(&self) -> CheckFailure {
        match self {
            Self::Source(error) => error.failure,
            Self::Database(_) => CheckFailure::Internal,
        }
    }
}

impl Engine {
    pub fn new(provider: Box<dyn Provider>, db: SqlitePool) -> Self {
        Self {
            provider,
            db,
            last_call: None,
            not_before: None,
        }
    }

    pub fn provider_name(&self) -> &'static str {
        self.provider.name()
    }

    /// Every quote for the query. A request the source refuses or answers
    /// badly gives no quotes, and the rest are used: the query fails only
    /// when every request did, or on a failure that would hit them all (the
    /// source down or rate limiting, the token refused). Answers already
    /// fetched stay cached either way.
    pub async fn quotes(&mut self, query: &Query) -> Result<Fetched, QuoteError> {
        let requests = self.provider.plan(query);
        let mut fetched = Fetched::default();
        let mut quotes = Vec::new();
        let mut refused = Vec::new();
        for request in &requests {
            match self.answer(request, &mut fetched).await {
                Ok(answer) => {
                    quotes.extend(answer.into_iter().filter(|quote| query.accepts(quote)));
                }
                Err(QuoteError::Source(error)) if error.failure == CheckFailure::BadAnswer => {
                    refused.push(error);
                }
                Err(error) => return Err(error),
            }
        }
        if refused.len() == requests.len()
            && let Some(error) = refused.pop()
        {
            return Err(error.into());
        }
        if let Some(error) = refused.first() {
            warn!(
                provider = self.provider.name(),
                failed = refused.len(),
                requests = requests.len(),
                error = %error,
                "price requests without a usable answer, the others used"
            );
        }
        fetched.quotes = cheapest_per_itinerary(quotes);
        Ok(fetched)
    }

    /// One request's quotes, from the cache or else from the source.
    async fn answer(
        &mut self,
        request: &Request,
        fetched: &mut Fetched,
    ) -> Result<Vec<Quote>, QuoteError> {
        let capabilities = self.provider.capabilities();
        let cached = cache::fresh(&self.db, &request.cache_key, capabilities.fresh_for).await?;
        if let Some(answer) = cached {
            fetched.cached += 1;
            return Ok(answer);
        }
        let answer = self.call(request, capabilities, &mut fetched.calls).await?;
        cache::store(&self.db, &request.cache_key, &answer).await?;
        Ok(answer)
    }

    /// One request, retried while the failure is temporary.
    async fn call(
        &mut self,
        request: &Request,
        capabilities: Capabilities,
        calls: &mut u32,
    ) -> Result<Vec<Quote>, FetchError> {
        let mut attempt = 1;
        loop {
            self.pace(capabilities.min_call_gap).await;
            *calls += 1;
            debug!(cache_key = %request.cache_key, attempt, "price request");
            let result = self.provider.fetch(request).await;
            if let Some(wait) = result.as_ref().err().and_then(|error| error.retry_after) {
                self.hold(wait);
            }
            match result {
                Err(error) if error.is_temporary() && attempt < MAX_ATTEMPTS => {
                    let wait = retry_wait(attempt, error.retry_after);
                    warn!(
                        provider = self.provider.name(),
                        error = %error,
                        wait_secs = wait.as_secs(),
                        "price request failed, retrying"
                    );
                    sleep(wait).await;
                    attempt += 1;
                }
                result => return result,
            }
        }
    }

    /// Waits until the gap since the last call has passed, and until the
    /// source's last `Retry-After`.
    async fn pace(&mut self, gap: Duration) {
        let ready = self.last_call.map(|last| last + gap).max(self.not_before);
        if let Some(ready) = ready {
            sleep_until(ready).await;
        }
        self.last_call = Some(Instant::now());
    }

    fn hold(&mut self, wait: Duration) {
        let until = Instant::now() + wait.min(MAX_HOLD);
        self.not_before = self.not_before.max(Some(until));
    }
}

fn retry_wait(attempt: u32, retry_after: Option<Duration>) -> Duration {
    let backoff = FIRST_RETRY_WAIT.saturating_mul(3_u32.saturating_pow(attempt - 1));
    retry_after.unwrap_or(backoff).min(MAX_RETRY_WAIT)
}

/// A city's airports answer for each other, so the same itinerary can come
/// twice; the cheaper one stays.
fn cheapest_per_itinerary(quotes: Vec<Quote>) -> Vec<Quote> {
    let mut cheapest: BTreeMap<(String, String, Date, Date), Quote> = BTreeMap::new();
    for quote in quotes {
        let key = (
            quote.origin.clone(),
            quote.destination.clone(),
            quote.departure_date,
            quote.return_date,
        );
        if cheapest
            .get(&key)
            .is_none_or(|kept| quote.price < kept.price)
        {
            cheapest.insert(key, quote);
        }
    }
    cheapest.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_wait_longer_each_time_and_respect_the_source() {
        assert_eq!(retry_wait(1, None), Duration::from_secs(5));
        assert_eq!(retry_wait(2, None), Duration::from_secs(15));
        assert_eq!(retry_wait(1, Some(Duration::ZERO)), Duration::ZERO);
        assert_eq!(
            retry_wait(1, Some(Duration::from_secs(600))),
            MAX_RETRY_WAIT
        );
    }
}
