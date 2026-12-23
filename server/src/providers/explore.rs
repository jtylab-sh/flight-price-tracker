//! Explore's prices: every round trip leaving one airport in a month, to any
//! destination, from Travelpayouts (the only source that answers that in one
//! call). Asked from a request, not the checker: no pacing, so it never
//! waits for a check or delays one. Only a call lost on the way is sent
//! again, once: the source is free, a paid one may bill a lost call. Answers
//! are checked, then go through the request cache for as long as they stay
//! fresh (an hour), so the same airport, month, currency and direct choice
//! is asked once whoever asks: identical searches at the same time wait for
//! the first one's call, and get its failure when it failed. At most
//! `CALLS_AT_ONCE` calls run at once for the whole server, and an account
//! causes `CALLS_PER_HOUR` at most: that also bounds what the cache keeps,
//! since an answer is forgotten after an hour. A held source is not asked,
//! and a source that asks to wait or blocks us is held, for the checker too.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use sqlx::SqlitePool;
use time::Date;
use tokio::sync::{Mutex as KeyLock, Semaphore};
use tracing::warn;
use url::Url;

use super::{
    Answer, CheckFailure, FetchError, Quote, Source, answer::readable, cache, holds, pacing,
    travelpayouts, usage,
};
use crate::{
    airports, dates,
    error::{AppError, BoxError, Refusal},
    money::Currency,
};

const SOURCE: Source = Source::Travelpayouts;
/// Explore's calls in flight, for every request together: a signed-in
/// script cannot spend the shared token's 600 calls a minute.
const CALLS_AT_ONCE: usize = 2;
/// Calls one account's searches cause in an hour, at most: a year of months
/// from the most airports a search takes.
const CALLS_PER_HOUR: u32 = 12 * 12;
const HOUR: Duration = Duration::from_secs(3600);
/// A call lost later than this is not sent again: the person waited enough.
const RETRY_WITHIN: Duration = Duration::from_secs(5);

pub struct Explorer {
    travelpayouts: travelpayouts::Travelpayouts,
    calls: Semaphore,
    /// When each account's hour began, and its calls since. In memory: a
    /// restart forgets it.
    spent: Mutex<HashMap<i64, (Instant, u32)>>,
    /// One lock per cache key being asked, with the failure of the last
    /// call while searches wait for it.
    asking: Mutex<HashMap<String, Arc<KeyLock<Option<Failure>>>>>,
}

impl Explorer {
    pub fn new(token: &str, base_url: &Url) -> Result<Self, BoxError> {
        Ok(Self {
            travelpayouts: travelpayouts::Travelpayouts::new(token, base_url)?,
            calls: Semaphore::new(CALLS_AT_ONCE),
            spent: Mutex::default(),
            asking: Mutex::default(),
        })
    }

    /// Round trips from `origin` leaving in `month`, any destination and
    /// stay, as the source gave them: the caller checks and filters them. A
    /// call to the source counts for `user_id`.
    pub async fn round_trips(
        &self,
        db: &SqlitePool,
        user_id: i64,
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
        self.spend(user_id, Instant::now())
            .map_err(|retry_after| AppError::TooSoon {
                reason: Refusal::ExploreCallsUsed,
                retry_after,
            })?;
        // Counted with the checker's calls; the source has no cap to take.
        let _ = usage::reserve(db, SOURCE, None, dates::today()).await?;
        let asked = Instant::now();
        let mut answer = self.travelpayouts.get(&request).await;
        // No connection, or an answer that ended early: often gone at once.
        let lost = matches!(&answer, Err(error) if error.failure == CheckFailure::Unreachable);
        if lost && asked.elapsed() < RETRY_WITHIN && self.spend(user_id, Instant::now()).is_ok() {
            let _ = usage::reserve(db, SOURCE, None, dates::today()).await?;
            answer = self.travelpayouts.get(&request).await;
        }
        let answer = match answer.and_then(checked) {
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

    /// Takes one of the account's calls of this hour, or says how long until
    /// the next hour begins.
    fn spend(&self, user_id: i64, now: Instant) -> Result<(), Duration> {
        let mut spent = self.spent.lock().unwrap_or_else(PoisonError::into_inner);
        let (since, calls) = spent.entry(user_id).or_insert((now, 0));
        if now >= *since + HOUR {
            (*since, *calls) = (now, 0);
        }
        if *calls == CALLS_PER_HOUR {
            return Err(*since + HOUR - now);
        }
        *calls += 1;
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_accounts_calls_come_back_when_its_hour_is_over() {
        let unused = Url::parse("http://unused.invalid").unwrap();
        let explorer = Explorer::new("token", &unused).unwrap();
        let (start, minute) = (Instant::now(), Duration::from_secs(60));
        for _ in 0..CALLS_PER_HOUR {
            explorer.spend(1, start).unwrap();
        }
        assert_eq!(explorer.spend(1, start + HOUR - minute), Err(minute));
        assert_eq!(explorer.spend(1, start + HOUR), Ok(()));
    }
}
