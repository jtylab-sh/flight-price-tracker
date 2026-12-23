//! Alerts: a message through Apprise when a check finds a new lowest price
//! for a trip. The checker records the alert in the transaction that saves
//! the check, and a task of its own (`sender`) delivers it from the database
//! with retries, so neither a restart nor a failing Apprise loses one.

mod apprise;
mod deliver;
mod digest;
mod en;
mod format;
mod handlers;
mod it;
mod message;
mod round;
mod sender;
mod store;
mod urls;

#[cfg(test)]
mod tests;

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use axum::extract::DefaultBodyLimit;
use tokio::sync::Notify;
use url::Url;
use utoipa_axum::{router::OpenApiRouter, routes};

#[cfg(test)]
pub use deliver::deliver;
pub use digest::{DigestConfig, Schedule};
pub use sender::spawn;
pub use store::{drop_pending, record};

use crate::{config, error::BoxError, state::AppState};

/// Ten URLs of a couple of kilobytes at most.
const BODY_LIMIT: usize = 32 * 1024;
/// The shortest time between two messages an account sends now (a test or
/// the digest).
const TEST_GAP: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(rename_all = "snake_case")]
pub enum AlertKind {
    /// The first check that found a price since the search last changed.
    FirstPrice,
    /// Lower than every price found before.
    NewLow,
}

/// The new-low rule: what a check that left `best` as the cheapest price
/// says, given the lowest price of the checks before it. Both are in the
/// trip's currency: a new currency is a new search, which starts the lowest
/// price over. The same low seen again, or a higher price, says nothing.
pub fn kind(lowest_before: Option<i64>, best: Option<i64>) -> Option<AlertKind> {
    match (lowest_before, best?) {
        (None, _) => Some(AlertKind::FirstPrice),
        (Some(lowest), best) if best < lowest => Some(AlertKind::NewLow),
        _ => None,
    }
}

/// What sends messages: the Apprise API, and the web app's address for
/// links to a trip.
pub struct Notifier {
    apprise: apprise::Apprise,
    public_url: Option<Url>,
    /// When each account last sent a message now.
    tests: Mutex<HashMap<i64, Instant>>,
    wake: Notify,
}

impl Notifier {
    pub fn new(apprise_url: &Url, public_url: Option<&Url>) -> Result<Self, BoxError> {
        Ok(Self {
            apprise: apprise::Apprise::new(apprise_url)?,
            public_url: public_url.map(config::base_url),
            tests: Mutex::default(),
            wake: Notify::new(),
        })
    }

    /// Makes the sender look for messages that are due now.
    pub fn wake(&self) {
        self.wake.notify_one();
    }

    /// The trip's page in the web app; none without `PUBLIC_URL`.
    fn trip_link(&self, trip_id: i64) -> Option<String> {
        let link = self.public_url.as_ref()?.join(&format!("trips/{trip_id}"));
        link.ok().map(String::from)
    }

    /// Lets a message sent now through, or says how long to wait. In
    /// memory: a restart forgets it, which costs one extra message at most.
    fn may_test(&self, user_id: i64, now: Instant) -> Result<(), Duration> {
        let mut tests = self.tests.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(last) = tests.get(&user_id) {
            let ready_at = *last + TEST_GAP;
            if now < ready_at {
                return Err(ready_at - now);
            }
        }
        tests.insert(user_id, now);
        Ok(())
    }
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(
            handlers::read_notifications,
            handlers::replace_notifications
        ))
        .routes(routes!(handlers::send_test))
        .routes(routes!(digest::handlers::send_digest))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
}

#[cfg(test)]
mod rule_tests {
    use super::*;

    #[test]
    fn the_first_price_sets_the_baseline_and_only_lower_prices_alert() {
        assert_eq!(kind(None, Some(14_200)), Some(AlertKind::FirstPrice));
        assert_eq!(kind(None, None), None);
        assert_eq!(kind(Some(14_200), Some(14_199)), Some(AlertKind::NewLow));
        assert_eq!(kind(Some(14_200), Some(14_200)), None);
        assert_eq!(kind(Some(14_200), Some(16_000)), None);
        // Every option gone (all left or stale): nothing to say.
        assert_eq!(kind(Some(14_200), None), None);
    }

    #[test]
    fn tests_wait_their_gap_per_account() {
        let url = Url::parse("http://apprise:8000").unwrap();
        let notifier = Notifier::new(&url, None).unwrap();
        let now = Instant::now();
        assert_eq!(notifier.may_test(1, now), Ok(()));
        assert_eq!(notifier.may_test(1, now), Err(TEST_GAP));
        assert_eq!(notifier.may_test(2, now), Ok(()));
        assert_eq!(notifier.may_test(1, now + TEST_GAP), Ok(()));
    }

    #[test]
    fn trip_links_keep_the_public_path() {
        let apprise = Url::parse("http://apprise:8000").unwrap();
        let public = Url::parse("https://example.com/flights").unwrap();
        let notifier = Notifier::new(&apprise, Some(&public)).unwrap();
        let link = notifier.trip_link(7);
        assert_eq!(link.as_deref(), Some("https://example.com/flights/trips/7"));
        assert_eq!(Notifier::new(&apprise, None).unwrap().trip_link(7), None);
    }
}
