//! Explore's prices: every round trip leaving one airport in a month, to any
//! destination, from Travelpayouts (the only source that answers that in one
//! call). Asked from a request, not the checker: no pacing or retries, so it
//! never waits for a check or delays one. Answers are checked, then go
//! through the request cache for as long as Travelpayouts' answers stay
//! fresh (an hour), so the same airport, month, currency and direct choice
//! is asked once whoever asks: identical searches at the same time wait for
//! the first one's call, and get its failure when it failed. At most
//! `CALLS_AT_ONCE` calls run at once for the whole server. A held source is
//! not asked, and a source that asks to wait or blocks us is held, for the
//! checker too.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use sqlx::SqlitePool;
use time::Date;
use tokio::sync::{Mutex as KeyLock, Semaphore};
use tracing::warn;
use url::Url;

use super::{
    Answer, FetchError, Quote, Source, answer::readable, cache, holds, pacing, travelpayouts, usage,
};
use crate::{
    airports, dates,
    error::{AppError, BoxError},
    money::Currency,
};

const SOURCE: Source = Source::Travelpayouts;
/// Explore's calls in flight, for every request together: a signed-in
/// script cannot spend the shared token's 600 calls a minute.
const CALLS_AT_ONCE: usize = 2;

pub struct Explorer {
    travelpayouts: travelpayouts::Travelpayouts,
    calls: Semaphore,
    /// One lock per cache key being asked, with the failure of the last
    /// call while searches wait for it.
    asking: Mutex<HashMap<String, Arc<KeyLock<Option<Failure>>>>>,
}

impl Explorer {
    pub fn new(token: &str, base_url: &Url) -> Result<Self, BoxError> {
        Ok(Self {
            travelpayouts: travelpayouts::Travelpayouts::new(token, base_url)?,
            calls: Semaphore::new(CALLS_AT_ONCE),
            asking: Mutex::default(),
        })
    }

    /// Round trips from `origin` leaving in `month`, any destination and
    /// stay, as the source gave them: the caller checks and filters them.
    pub async fn round_trips(
        &self,
        db: &SqlitePool,
        origin: &str,
        month: Date,
        currency: Currency,
        direct: bool,
    ) -> Result<Vec<Quote>, AppError> {
        let request = self.travelpayouts.anywhere(origin, month, currency, direct);
        let key = &request.cache_key;
        if let Some(answer) = cache::fresh(db, key).await? {
            return Ok(answer.quotes);
        }
        let lock = self.lock(key);
        let mut last_failure = lock.lock().await;
        if let Some(answer) = cache::fresh(db, key).await? {
            return Ok(answer.quotes);
        }
        // The call this search waited for failed: not asked again at once.
        if let Some(failure) = *last_failure {
            return Err(failure.into());
        }
        if let Some(hold) = holds::current(db, SOURCE).await? {
            let left = hold.until.unix_timestamp().saturating_sub(dates::now());
            let left = Duration::from_secs(u64::try_from(left).unwrap_or(0));
            return Err(Failure::held(left).into());
        }
        let _call = self
            .calls
            .acquire()
            .await
            .map_err(|error| AppError::Internal(error.into()))?;
        // Counted with the checker's calls; the source has no cap to take.
        let _ = usage::reserve(db, SOURCE, None, dates::today()).await?;
        let answer = match self.travelpayouts.get(&request).await.and_then(checked) {
            Ok(answer) => answer,
            Err(error) => {
                let provider = SOURCE.as_str();
                warn!(provider, origin, error = %error, "explore request failed");
                let failure = match pacing::hold_for(&error).or(error.retry_after) {
                    Some(wait) => {
                        pacing::hold(db, SOURCE, wait, error.failure).await?;
                        Failure::held(wait)
                    }
                    None => Failure::NO_ANSWER,
                };
                *last_failure = Some(failure);
                return Err(failure.into());
            }
        };
        let fresh_for = travelpayouts::CAPABILITIES.fresh_for;
        cache::store(db, key, &answer, fresh_for).await?;
        Ok(answer.quotes)
    }

    /// The lock of `key`; locks nobody holds or waits for are dropped.
    fn lock(&self, key: &str) -> Arc<KeyLock<Option<Failure>>> {
        let mut asking = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        asking.retain(|_, lock| Arc::strong_count(lock) > 1);
        Arc::clone(asking.entry(key.to_owned()).or_default())
    }
}

/// Why Explore could not ask the source, as its answer says it.
#[derive(Debug, Clone, Copy)]
struct Failure {
    detail: &'static str,
    retry_after: Option<Duration>,
}

impl Failure {
    const NO_ANSWER: Self = Self {
        detail: "travelpayouts did not answer, try again later",
        retry_after: None,
    };

    fn held(wait: Duration) -> Self {
        Self {
            detail: "travelpayouts is held: it asked us to wait or refused us, try again later",
            retry_after: Some(wait),
        }
    }
}

impl From<Failure> for AppError {
    fn from(failure: Failure) -> Self {
        Self::Unavailable {
            detail: failure.detail,
            retry_after: failure.retry_after,
        }
    }
}

/// An answer as it may be stored and go out (`readable`'s rule: entries
/// but none readable is a changed format). Each fare's airports upper case
/// and known, or it is dropped; an airline code, flight number or booking
/// link of the wrong shape is dropped (an airline dropped is unknown: left
/// out once any airline is blocked).
fn checked(answer: Answer) -> Result<Answer, FetchError> {
    if answer.quotes.len() >= travelpayouts::ANYWHERE_LIMIT {
        let provider = SOURCE.as_str();
        warn!(
            provider,
            "explore answer at the source's limit, dearer fares cut"
        );
    }
    // Round trips only were asked: one-way fares are not kept.
    let quotes = readable(SOURCE, answer.quotes, checked_quote)?;
    Ok(Answer {
        quotes,
        legs: Vec::new(),
    })
}

/// One fare as `checked` keeps it, or None.
pub fn checked_quote(mut quote: Quote) -> Option<Quote> {
    quote.origin.make_ascii_uppercase();
    quote.destination.make_ascii_uppercase();
    let known = airports::is_known(&quote.origin) && airports::is_known(&quote.destination);
    let code = |code: &String| code.len() == 2 && code.bytes().all(|b| b.is_ascii_alphanumeric());
    let designator = |number: &String| {
        (3..=8).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_alphanumeric())
    };
    quote.airline = quote.airline.map(|airline| airline.to_ascii_uppercase());
    quote.airline = quote.airline.filter(code);
    quote.other_airlines.retain(code);
    quote.flight_number = quote.flight_number.filter(designator);
    quote.booking_url = quote.booking_url.filter(|url| Url::parse(url).is_ok());
    known.then_some(quote)
}
