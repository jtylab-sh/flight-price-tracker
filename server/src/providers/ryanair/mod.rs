//! Ryanair's fare finder: unofficial, no key, Ryanair flights only. One call
//! gives the cheapest fare of every day of a month on one route, one way,
//! with prices a few hours old. Round trips are the engine's pairing of an
//! outbound and a return calendar. Off unless the admin turns it on:
//! Ryanair's terms allow personal, non-commercial use only.

mod answer;

use std::time::Duration;

use reqwest::Client;
use time::Date;
use url::Url;

use super::{
    Answer, BoxFuture, Capabilities, CheckFailure, DatePair, FetchError, Provider, Query, Quote,
    Request, Source, http,
};
use crate::{dates, error::BoxError, money::Currency};

const SOURCE: Source = Source::Ryanair;
/// They publish no limit and their CDN keeps answers for five minutes, so
/// calls are spaced to stay a light visitor. A price a day old is a guess.
/// A route without fares in any month asked (one Ryanair does not fly) is
/// asked again after a week; an empty month of a route with fares (not on
/// sale yet, or sold out), after a day.
pub const CAPABILITIES: Capabilities = Capabilities {
    min_call_gap: Duration::from_secs(2),
    fresh_for: Duration::from_secs(3600),
    no_data_for: Duration::from_secs(7 * 24 * 3600),
    stale_after: Duration::from_secs(24 * 3600),
    limits: None,
};
pub const BASE_URL: &str = "https://services-api.ryanair.com/";
/// Without a `Retry-After`, a 429 holds calls this long.
const RATE_LIMIT_WAIT: Duration = Duration::from_secs(300);
const BOOKING_PAGE: &str = "https://www.ryanair.com/gb/en/trip/flights/select";

pub struct Ryanair {
    client: Client,
    base_url: Url,
}

impl Ryanair {
    pub fn new(base_url: &Url) -> Result<Self, BoxError> {
        if base_url.cannot_be_a_base() {
            return Err("the ryanair base url cannot take a path".into());
        }
        Ok(Self {
            client: http::client()?,
            base_url: base_url.clone(),
        })
    }

    /// One month of fares from `from` to `to`.
    fn request(&self, from: &str, to: &str, month: Date, currency: Currency) -> Request {
        let mut url = self.base_url.clone();
        // Checked in `new`: the base URL takes a path.
        if let Ok(mut path) = url.path_segments_mut() {
            let segments = ["farfnd", "v4", "oneWayFares", from, to, "cheapestPerDay"];
            path.pop_if_empty().extend(segments);
        }
        let month = format!("{}-{:02}-01", month.year(), u8::from(month.month()));
        let code = currency.code();
        url.query_pairs_mut()
            .append_pair("outboundMonthOfDate", &month)
            .append_pair("currency", &code);
        Request {
            cache_key: format!("ryanair:cheapest_per_day:{from}:{to}:{month}:{code}"),
            url,
            currency,
        }
    }

    async fn get(&self, request: &Request) -> Result<Answer, FetchError> {
        let route = route(&request.url).ok_or_else(|| {
            FetchError::new(CheckFailure::Internal, "ryanair request without a route")
        })?;
        let response = self
            .client
            .get(request.url.clone())
            .send()
            .await
            .map_err(|error| http::transport_error(SOURCE, error))?;
        http::check_status(
            SOURCE,
            response.status(),
            response.headers(),
            RATE_LIMIT_WAIT,
            false,
        )?;
        let body = http::read_body(SOURCE, response).await?;
        let legs = answer::legs(&body, route, request.currency, dates::now())?;
        Ok(Answer {
            quotes: Vec::new(),
            legs,
        })
    }
}

/// The airports of a request: the two path segments before the last.
fn route(url: &Url) -> Option<(String, String)> {
    let mut segments = url.path_segments()?.rev().skip(1);
    let to = segments.next()?.to_owned();
    let from = segments.next()?.to_owned();
    Some((from, to))
}

impl Provider for Ryanair {
    fn source(&self) -> Source {
        SOURCE
    }

    fn capabilities(&self) -> Capabilities {
        CAPABILITIES
    }

    /// Per origin and destination: the outbound calendar of every departure
    /// month and the return calendar of every return month.
    fn plan(&self, query: &Query, _promising: &[DatePair]) -> Vec<Request> {
        let (out, back) = (query.departure_months(), query.return_months());
        let mut requests = Vec::new();
        for origin in &query.origins {
            for destination in &query.destinations {
                for month in &out {
                    requests.push(self.request(origin, destination, *month, query.currency));
                }
                for month in &back {
                    requests.push(self.request(destination, origin, *month, query.currency));
                }
            }
        }
        requests
    }

    fn fetch<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, Result<Answer, FetchError>> {
        Box::pin(self.get(request))
    }

    /// A route: a month without fares is reused for a week only when the
    /// route had none in any month asked.
    fn group(&self, request: &Request) -> String {
        let route = route(&request.url).map(|(from, to)| format!("{from}:{to}"));
        route.unwrap_or_default()
    }

    fn round_trip_url(&self, quote: &Quote) -> Option<String> {
        let mut url = Url::parse(BOOKING_PAGE).ok()?;
        url.query_pairs_mut()
            .append_pair("adults", "1")
            .append_pair("dateOut", &quote.departure_date.to_string())
            .append_pair("dateIn", &quote.return_date.to_string())
            .append_pair("isReturn", "true")
            .append_pair("originIata", &quote.origin)
            .append_pair("destinationIata", &quote.destination);
        Some(url.into())
    }
}

#[cfg(test)]
mod tests;
