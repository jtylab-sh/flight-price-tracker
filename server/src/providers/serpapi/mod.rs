//! Google Flights through SerpApi, with the server owner's key: live prices
//! of every airline, and a quota (the free plan has 250 searches a month).
//! The caps in `Limits` keep it inside its monthly searches, and `plan`
//! decides which searches a check spends. Cached and failed searches are
//! free on their side; we count what we send unless the answer says it
//! failed.

mod answer;
mod plan;

use std::time::Duration;

use reqwest::Client;
use url::Url;

use super::{
    Answer, BoxFuture, Capabilities, CheckFailure, DatePair, FetchError, Limits, Provider, Query,
    Request, Source, http,
};
use crate::{config, dates, error::BoxError};

const SOURCE: Source = Source::Serpapi;
/// Their cache answers an identical search for an hour, for free.
const FRESH_FOR: Duration = Duration::from_secs(3600);
/// The free plan allows 50 searches an hour; this is far below.
const MIN_CALL_GAP: Duration = Duration::from_secs(1);
/// A 429 means the plan's searches are used up, or this hour's: either
/// way SerpApi is asked again in a day, so a used up plan is not retried
/// every hour.
const RATE_LIMIT_WAIT: Duration = Duration::from_secs(24 * 3600);
/// A live price is kept until this long after the trip may search again,
/// so a trip keeps its SerpApi prices between two searches.
const STALE_MARGIN: Duration = Duration::from_secs(12 * 3600);

/// What SerpApi can do with `monthly` searches and at most one search per
/// trip every `trip_interval`.
pub fn capabilities(monthly: u32, trip_interval: Duration) -> Capabilities {
    Capabilities {
        min_call_gap: MIN_CALL_GAP,
        fresh_for: FRESH_FOR,
        no_data_for: FRESH_FOR,
        stale_after: trip_interval.saturating_add(STALE_MARGIN),
        limits: Some(Limits {
            monthly,
            trip_interval,
            per_check: plan::SEARCHES_PER_CHECK,
        }),
        // Google Flights has multi-city searches, but what the price of the
        // first answer covers is not documented (later legs take a paid
        // `departure_token` search each), its calendar has none, and it
        // could not be tried without a key: open jaws are left to the others.
        open_jaw: false,
    }
}

pub struct Serpapi {
    client: Client,
    /// Sent as a query parameter, so request URLs are never logged with it.
    key: String,
    endpoint: Url,
    capabilities: Capabilities,
}

impl Serpapi {
    pub fn new(key: &str, base_url: &Url, capabilities: Capabilities) -> Result<Self, BoxError> {
        Ok(Self {
            client: http::client()?,
            key: key.to_owned(),
            endpoint: config::base_url(base_url).join("search.json")?,
            capabilities,
        })
    }

    async fn get(&self, request: &Request) -> Result<Answer, FetchError> {
        let mut url = request.url.clone();
        url.query_pairs_mut().append_pair("api_key", &self.key);
        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|error| http::transport_error(SOURCE, error))?;
        // SerpApi's documentation says a failed search is not billed (not
        // confirmed against the service). A 429 (the plan's searches,
        // or this hour's, are used up) holds it for a day whatever
        // `Retry-After` says.
        let status = response.status();
        let headers = response.headers();
        http::check_status(SOURCE, status, headers, RATE_LIMIT_WAIT, true).map_err(|error| {
            let quota = error.failure == CheckFailure::RateLimited;
            FetchError {
                free: true,
                retry_after: quota.then_some(RATE_LIMIT_WAIT).or(error.retry_after),
                ..error
            }
        })?;
        let body = http::read_body(SOURCE, response).await?;
        let observed_at = dates::now();
        let stale_secs = i64::try_from(self.capabilities.stale_after.as_secs());
        let expires_at = observed_at.saturating_add(stale_secs.unwrap_or(i64::MAX));
        let stamps = (observed_at, expires_at);
        let quotes = answer::quotes(&body, &request.url, request.currency, stamps)?;
        Ok(Answer {
            quotes,
            legs: Vec::new(),
        })
    }
}

impl Provider for Serpapi {
    fn source(&self) -> Source {
        SOURCE
    }

    fn capabilities(&self) -> Capabilities {
        self.capabilities
    }

    fn plan(&self, query: &Query, promising: &[DatePair]) -> Vec<Request> {
        plan::plan(&self.endpoint, query, promising)
    }

    fn fetch<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, Result<Answer, FetchError>> {
        Box::pin(self.get(request))
    }

    /// The filters go with each search (`plan::narrowed`), and an answer
    /// describes the outbound flights only (a calendar day, nothing): the
    /// return passes on SerpApi's word. Not confirmed against the service.
    fn vouches(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests;
