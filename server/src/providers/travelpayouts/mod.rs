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
        let params = [
            ("origin", origin),
            ("departure_at", &month),
            ("one_way", "false"),
            ("sorting", "price"),
            ("limit", &ANYWHERE_LIMIT.to_string()),
        ];
        let key = format!("prices_for_dates:{origin}:{month}");
        request(&self.prices_for_dates, &params, &key, currency, direct)
    }

    /// The cheapest one-way fare of each day of `month` from `from` to `to`.
    fn one_way(&self, from: &str, to: &str, month: Date, query: &Query) -> Request {
        let month = month_param(month);
        let params = [
            ("origin", from),
            ("destination", to),
            ("departure_at", &month),
            ("one_way", "true"),
            ("sorting", "price"),
            ("limit", &ANYWHERE_LIMIT.to_string()),
        ];
        let key = format!("one_way:{from}:{to}:{month}");
        let direct = direct_only(query);
        request(
            &self.prices_for_dates,
            &params,
            &key,
            query.currency,
            direct,
        )
    }

    /// The cheapest round trip of each departure day of `month`.
    fn round_trips(&self, origin: &str, destination: &str, month: Date, query: &Query) -> Request {
        let month = month_param(month);
        let (min, max) = (query.min_stay_days, query.max_stay_days);
        let params = [
            ("origin", origin),
            ("destination", destination),
            ("departure_at", &month),
            ("group_by", "departure_at"),
            ("min_trip_duration", &min.to_string()),
            ("max_trip_duration", &max.to_string()),
        ];
        let key = format!("grouped_prices:{origin}:{destination}:{month}:{min}-{max}");
        let direct = direct_only(query);
        request(&self.endpoint, &params, &key, query.currency, direct)
    }

    pub(super) async fn get(&self, request: &Request) -> Result<Answer, FetchError> {
        let call = self.client.get(request.url.clone());
        let call = call.header("x-access-token", self.token.clone());
        let response = http::send(SOURCE, call, RATE_LIMIT_WAIT, true).await?;
        let body = http::read_body(SOURCE, response).await?;
        let one_way = request
            .url
            .query_pairs()
            .any(|pair| pair == ("one_way".into(), "true".into()));
        let token = String::from_utf8_lossy(self.token.as_bytes());
        answer::read(&body, request.currency, dates::now(), one_way)
            .map_err(|error| error.without(&token))
    }
}

/// `2027-02` for February 2027.
fn month_param(month: Date) -> String {
    format!("{}-{:02}", month.year(), u8::from(month.month()))
}

/// Direct flights are asked for only when the trip wants just those: on their
/// side too, so a direct fare is not hidden behind a cheaper connection.
fn direct_only(query: &Query) -> bool {
    query.filters.max_stops == Some(0)
}

/// One call: `params`, then what every call has.
fn request(
    endpoint: &Url,
    params: &[(&str, &str)],
    key: &str,
    currency: Currency,
    direct: bool,
) -> Request {
    let code = currency.code().to_lowercase();
    let mut url = endpoint.clone();
    url.query_pairs_mut()
        .extend_pairs(params)
        .append_pair("currency", &code);
    let mut cache_key = format!("travelpayouts:{key}:{code}");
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
                    requests.push(self.round_trips(origin, destination, *month, query));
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
