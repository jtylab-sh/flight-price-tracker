//! Travelpayouts, the Aviasales data API: prices that Aviasales users found
//! in the last days, cached on their side, so dates nobody searched are
//! missing. One `grouped_prices` call per origin, destination and departure
//! month gives the cheapest round trip of each departure day in a stay range.
//! Explore asks `prices_for_dates` without a destination: every round trip
//! leaving one airport in a month, any destination and stay.

mod answer;

use std::time::Duration;

use reqwest::{Client, header::HeaderValue};
use time::Date;
use url::Url;

use super::{
    Answer, BoxFuture, Capabilities, DatePair, FetchError, Provider, Query, Request, Source, http,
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
    anywhere: Url,
}

impl Travelpayouts {
    pub fn new(token: &str, base_url: &Url) -> Result<Self, BoxError> {
        let mut token = HeaderValue::from_str(token)?;
        token.set_sensitive(true);
        let client = http::client()?;
        let base_url = config::base_url(base_url);
        let endpoint = base_url.join("aviasales/v3/grouped_prices")?;
        let anywhere = base_url.join("aviasales/v3/prices_for_dates")?;
        Ok(Self {
            client,
            token,
            endpoint,
            anywhere,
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
        let month = format!("{}-{:02}", month.year(), u8::from(month.month()));
        let code = currency.code().to_lowercase();
        let mut url = self.anywhere.clone();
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

    fn request(&self, origin: &str, destination: &str, month: Date, query: &Query) -> Request {
        let month = format!("{}-{:02}", month.year(), u8::from(month.month()));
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
        let mut cache_key = format!(
            "travelpayouts:grouped_prices:{origin}:{destination}:{month}:{min}-{max}:{currency}"
        );
        // Direct flights only: asked on their side too, so a direct fare is
        // not hidden behind a cheaper connection.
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
        let quotes = answer::quotes(&body, request.currency, dates::now())?;
        Ok(Answer {
            quotes,
            legs: Vec::new(),
        })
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
