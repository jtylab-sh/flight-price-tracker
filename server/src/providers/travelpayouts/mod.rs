//! Travelpayouts, the Aviasales data API: prices that Aviasales users found
//! in the last days, cached on their side, so dates nobody searched are
//! missing. One `grouped_prices` call per origin, destination and departure
//! month gives the cheapest round trip of each departure day in a stay range.
//! A one-way or open-jaw trip asks `prices_for_dates` with `one_way=true` per
//! route and month, each way: the cheapest one-way fare of each departure day
//! (checked live in December 2026), which the engine pairs into open jaws.
//! Explore asks `prices_for_dates` without a destination: every round trip
//! leaving one airport in a month, any destination and stay.

mod answer;

use std::time::Duration;

use reqwest::{Client, header::HeaderValue};
use time::Date;
use url::Url;

use super::{
    Answer, BoxFuture, Capabilities, DatePair, FetchError, Provider, Query, Request, Source,
    TripType, http,
};
use crate::{config, dates, error::BoxError, money::Currency};

const SOURCE: Source = Source::Travelpayouts;
/// Their limit is 600 calls a minute; one a second stays far below it. Their
/// data changes when Aviasales users search, so an hour-old answer is as good.
/// They report prices found in the last 48 hours, so a price is kept that long.
pub const CAPABILITIES: Capabilities = Capabilities {
    min_call_gap: Duration::from_secs(1),
    fresh_for: Duration::from_secs(3600),
    no_data_for: Duration::from_secs(3600),
    stale_after: Duration::from_secs(48 * 3600),
    limits: None,
    open_jaw: true,
};
/// The most fares an Explore answer holds (their documented maximum);
/// beyond it the dearest are cut.
pub const ANYWHERE_LIMIT: usize = 1000;
/// A 429 blocks the token for the rest of the minute.
const RATE_LIMIT_WAIT: Duration = Duration::from_secs(60);

pub struct Travelpayouts {
    client: Client,
    token: HeaderValue,
    endpoint: Url,
    prices_for_dates: Url,
}

impl Travelpayouts {
    pub fn new(token: &str, base_url: &Url) -> Result<Self, BoxError> {
        let mut token = HeaderValue::from_str(token)?;
        token.set_sensitive(true);
        let client = http::client()?;
        let base_url = config::base_url(base_url);
        let endpoint = base_url.join("aviasales/v3/grouped_prices")?;
        let prices_for_dates = base_url.join("aviasales/v3/prices_for_dates")?;
        Ok(Self {
            client,
            token,
            endpoint,
            prices_for_dates,
        })
    }

    /// Every round trip from `origin` leaving in `month`, cheapest first, to
    /// any destination with any return date, `ANYWHERE_LIMIT` at most;
    /// Malpensa had 465 for February 2027.
    pub(super) fn anywhere(
        &self,
        origin: &str,
        month: Date,
        currency: Currency,
        direct: bool,
    ) -> Request {
        let month = month_param(month);
        let code = currency.code().to_lowercase();
        let mut url = self.prices_for_dates.clone();
        url.query_pairs_mut()
            .append_pair("origin", origin)
            .append_pair("departure_at", &month)
            .append_pair("one_way", "false")
            .append_pair("sorting", "price")
            .append_pair("limit", &ANYWHERE_LIMIT.to_string())
            .append_pair("currency", &code);
        let mut cache_key = format!("travelpayouts:prices_for_dates:{origin}:{month}:{code}");
        if direct {
            url.query_pairs_mut().append_pair("direct", "true");
            cache_key.push_str(":direct");
        }
        Request {
            cache_key,
            url,
            currency,
            dates_only: false,
        }
    }

    /// The cheapest one-way fare of each day of `month` from `from` to `to`.
    fn one_way(&self, from: &str, to: &str, month: Date, query: &Query) -> Request {
        let month = month_param(month);
        let currency = query.currency.code().to_lowercase();
        let mut url = self.prices_for_dates.clone();
        url.query_pairs_mut()
            .append_pair("origin", from)
            .append_pair("destination", to)
            .append_pair("departure_at", &month)
            .append_pair("one_way", "true")
            .append_pair("sorting", "price")
            .append_pair("limit", &ANYWHERE_LIMIT.to_string())
            .append_pair("currency", &currency);
        let cache_key = format!("travelpayouts:one_way:{from}:{to}:{month}:{currency}");
        direct_only(url, cache_key, query)
    }

    fn request(&self, origin: &str, destination: &str, month: Date, query: &Query) -> Request {
        let month = month_param(month);
        let (min, max) = (query.min_stay_days, query.max_stay_days);
        let currency = query.currency.code().to_lowercase();
        let mut url = self.endpoint.clone();
        url.query_pairs_mut()
            .append_pair("origin", origin)
            .append_pair("destination", destination)
            .append_pair("departure_at", &month)
            .append_pair("group_by", "departure_at")
            .append_pair("min_trip_duration", &min.to_string())
            .append_pair("max_trip_duration", &max.to_string())
            .append_pair("currency", &currency);
        let cache_key = format!(
            "travelpayouts:grouped_prices:{origin}:{destination}:{month}:{min}-{max}:{currency}"
        );
        direct_only(url, cache_key, query)
    }

    pub(super) async fn get(&self, request: &Request) -> Result<Answer, FetchError> {
        let response = self
            .client
            .get(request.url.clone())
            .header("x-access-token", self.token.clone())
            .send()
            .await
            .map_err(|error| http::transport_error(SOURCE, error))?;
        http::check_status(
            SOURCE,
            response.status(),
            response.headers(),
            RATE_LIMIT_WAIT,
            true,
        )?;
        let body = http::read_body(SOURCE, response).await?;
        let one_way = request
            .url
            .query_pairs()
            .any(|pair| pair == ("one_way".into(), "true".into()));
        answer::read(&body, request.currency, dates::now(), one_way)
    }
}

/// `2027-02` for February 2027.
fn month_param(month: Date) -> String {
    format!("{}-{:02}", month.year(), u8::from(month.month()))
}

/// The request, asking for direct flights only when the trip wants them: on
/// their side too, so a direct fare is not hidden behind a cheaper
/// connection.
fn direct_only(mut url: Url, mut cache_key: String, query: &Query) -> Request {
    if query.filters.max_stops == Some(0) {
        url.query_pairs_mut().append_pair("direct", "true");
        cache_key.push_str(":direct");
    }
    Request {
        cache_key,
        url,
        currency: query.currency,
        dates_only: false,
    }
}

impl Provider for Travelpayouts {
    fn source(&self) -> Source {
        SOURCE
    }

    fn capabilities(&self) -> Capabilities {
        CAPABILITIES
    }

    fn plan(&self, query: &Query, _promising: &[DatePair]) -> Vec<Request> {
        if query.trip_type != TripType::RoundTrip {
            let calendars = query.one_way_months().into_iter();
            let one_way = |(from, to, month)| self.one_way(from, to, month, query);
            return calendars.map(one_way).collect();
        }
        let months = query.departure_months();
        let mut requests = Vec::new();
        for origin in &query.origins {
            for destination in &query.destinations {
                for month in &months {
                    requests.push(self.request(origin, destination, *month, query));
                }
            }
        }
        requests
    }

    fn fetch<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, Result<Answer, FetchError>> {
        Box::pin(self.get(request))
    }
}

#[cfg(test)]
pub mod tests;
