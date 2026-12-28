//! Price sources. Each one implements [`Provider`]: it says what it can do,
//! turns a query into requests and runs one request. The [`Engine`] around
//! them asks a trip's sources in order, caches answers, paces and retries
//! calls, counts them against each source's caps and pairs one-way fares
//! into round trips. Nothing outside this module knows which source answered.

mod answer;
mod cache;
mod engine;
mod explore;
mod filters;
mod finish;
mod fit;
mod holds;
// The safety list refresh shares the client.
pub mod http;
mod pacing;
mod pairing;
mod query;
mod run;
mod ryanair;
mod serpapi;
mod setup;
mod source;
mod travelpayouts;
mod usage;
mod ways;

#[cfg(test)]
pub mod testing;
#[cfg(test)]
mod tests;

use std::{future::Future, pin::Pin, time::Duration};

use serde::Serialize;
use url::Url;
use utoipa::ToSchema;

pub use answer::{Answer, DatePair, Leg};
pub use engine::{Ask, Checked, Engine};
pub use explore::Explorer;
pub use filters::{Filters, Weekday, Weekdays};
pub use holds::Hold;
pub use query::Ticket;
pub use query::{Query, Quote};
pub use setup::{SourceInfo, SourceSetup, configured, describe};
pub use source::{SkipReason, Source, SourceCheck, SourceOutcome};
pub use usage::reserve_reading;
pub use ways::TripType;

use crate::money::Currency;

/// What a source can do, and how often it may be called.
#[derive(Debug, Clone, Copy)]
pub struct Capabilities {
    /// The shortest gap between two calls the engine keeps.
    pub min_call_gap: Duration,
    /// How long an answer is as good as a new one; the request cache reuses it that long.
    pub fresh_for: Duration,
    /// How long an answer without any price is reused when every request
    /// of the check in its group (`Provider::group`) had none: a route the
    /// source does not fly. In a group with prices (a month not on sale yet,
    /// or sold out) it is reused for a day at most.
    pub no_data_for: Duration,
    /// How long a price is kept without the source offering it again.
    pub stale_after: Duration,
    /// The quota of a source that has one.
    pub limits: Option<Limits>,
    /// Whether it prices open jaws; every source prices round trips and
    /// one-way trips. One that does not is never asked for an open jaw, as
    /// if it were not configured, and such trips do not count as using it.
    pub open_jaw: bool,
}

impl Capabilities {
    /// Until when a price seen at `observed_at` is kept (`stale_after`), in
    /// Unix seconds.
    pub fn expires_at(&self, observed_at: i64) -> i64 {
        let secs = i64::try_from(self.stale_after.as_secs()).unwrap_or(i64::MAX);
        observed_at.saturating_add(secs)
    }
}

/// The caps of a source with a quota. Counted in the database as calls are
/// made, so they hold across restarts and concurrent checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Calls per calendar month (UTC), at most. A UTC day gets at most this
    /// spread over the days of the month, rounded up.
    pub monthly: u32,
    /// The shortest time between two checks of one trip that ask the source.
    /// The engine stretches it when the daily share cannot give every trip
    /// that uses the source its turn.
    pub trip_interval: Duration,
    /// Calls one check of a trip makes at most.
    pub per_check: u32,
}

/// One call to a source.
#[derive(Debug, Clone)]
pub struct Request {
    /// Same key, same answer: the request cache's key. Starts with the source's name.
    pub cache_key: String,
    /// Holds no secret: a provider adds its key when it sends the call.
    pub url: Url,
    /// The currency prices were asked in.
    pub currency: Currency,
    /// Its prices only choose dates for the source's next requests in the
    /// same check, and are not kept (they lack what a filter needs).
    pub dates_only: bool,
}

/// Why the last check of a trip failed, for its owner (the web app words it).
/// `rate_limited` also covers a source whose quota is used up or that blocks
/// this server (a redirect, or a page in place of data).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum CheckFailure {
    /// The price source could not be reached or did not answer in time.
    Unreachable,
    /// The price source asked us to slow down or its quota is used up, or
    /// it blocks this server (a redirect, a page in place of data, or a
    /// refusal of a source that needs no token).
    RateLimited,
    /// The price source had an error of its own.
    SourceError,
    /// The price source refused the token.
    TokenRefused,
    /// The price source refused the request or sent an answer we cannot read.
    BadAnswer,
    /// Something broke on this server; its log says what.
    Internal,
}

/// Characters of a failure's detail logged: a source's answer can be a megabyte.
const DETAIL_CHARS: usize = 200;

/// A failed call: what kind of failure, and details for the log.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{}", for_log(detail))]
pub struct FetchError {
    pub failure: CheckFailure,
    /// What happened, without secrets. It may quote the source: shown, it is
    /// cut and escaped.
    pub detail: String,
    /// When the source asked to be called again.
    pub retry_after: Option<Duration>,
    /// The source's answer says the call was not billed: a refused one then
    /// does not end the source's check. Nobody confirmed it, so the call
    /// still counts against the caps.
    pub free: bool,
    pub cause: Cause,
}

/// What a failure says about the source, beyond its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cause {
    #[default]
    Plain,
    /// Refused without a valid token, redirected or not JSON: the source
    /// blocks us or moved. The source is held at once.
    Blocked,
    /// The source does not quote the trip's currency: no data, not a failure.
    Currency,
}

impl FetchError {
    pub fn new(failure: CheckFailure, detail: impl Into<String>) -> Self {
        Self {
            failure,
            detail: detail.into(),
            retry_after: None,
            free: false,
            cause: Cause::Plain,
        }
    }

    pub fn caused(self, cause: Cause) -> Self {
        Self { cause, ..self }
    }

    /// The same without our key, which a source can repeat in its answer.
    pub fn without(self, key: &str) -> Self {
        let detail = self.detail.replace(key, "[key]");
        Self { detail, ..self }
    }

    /// Whether another try may work.
    pub fn is_temporary(&self) -> bool {
        matches!(
            self.failure,
            CheckFailure::Unreachable | CheckFailure::RateLimited | CheckFailure::SourceError
        )
    }
}

fn for_log(detail: &str) -> String {
    let start = detail.chars().take(DETAIL_CHARS);
    start.flat_map(char::escape_debug).collect()
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait Provider: Send + Sync {
    /// Which source this is, stored with every price it gives.
    fn source(&self) -> Source;

    fn capabilities(&self) -> Capabilities;

    /// The calls that answer `query`, each with a stable cache key.
    /// `promising` holds the trips already known for the query,
    /// cheapest first, for sources that must choose their calls carefully.
    fn plan(&self, query: &Query, promising: &[DatePair]) -> Vec<Request>;

    /// Runs one call. The prices may go beyond the query; the engine filters them.
    fn fetch<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, Result<Answer, FetchError>>;

    /// Where to book, as one booking, a round trip the engine paired from
    /// this source's one-way fares.
    fn round_trip_url(&self, _quote: &Quote) -> Option<String> {
        None
    }

    /// What a request asks about, for the reuse of answers without prices
    /// (see `Capabilities::no_data_for`); each request on its own by default.
    fn group(&self, request: &Request) -> String {
        request.cache_key.clone()
    }

    /// Whether the source applies the trip's filters on its side (they are
    /// sent with each request), so a value its answers leave out passes
    /// them: the return of a SerpApi round trip, a calendar day. Not by
    /// default: an unknown value is left out while its filter is set.
    fn vouches(&self) -> bool {
        false
    }
}
