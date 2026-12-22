//! Travelpayouts, the Aviasales data API: prices that Aviasales users found
//! in the last days, cached on their side, so dates nobody searched are
//! missing. One `grouped_prices` call per origin, destination and departure
//! month gives the cheapest round trip of each departure day in a stay range.

mod answer;

use std::time::Duration;

use reqwest::{
    Client, Response, StatusCode,
    header::{HeaderMap, HeaderValue, RETRY_AFTER},
    redirect,
};
use time::Date;
use tracing::debug;
use url::Url;

use super::{BoxFuture, Capabilities, CheckFailure, FetchError, Provider, Query, Quote, Request};
use crate::{dates, error::BoxError};

const NAME: &str = "travelpayouts";
/// Their limit is 600 calls a minute; one a second stays far below it. Their
/// data changes when Aviasales users search, so an hour-old answer is as good.
const CAPABILITIES: Capabilities = Capabilities {
    min_call_gap: Duration::from_secs(1),
    fresh_for: Duration::from_secs(3600),
};
/// A 429 blocks the token for the rest of the minute.
const RATE_LIMIT_WAIT: Duration = Duration::from_secs(60);
/// An answer is a few kilobytes; one far bigger is not an answer.
const MAX_BODY_BYTES: usize = 1024 * 1024;

pub struct Travelpayouts {
    client: Client,
    token: HeaderValue,
    endpoint: Url,
}

impl Travelpayouts {
    pub fn new(token: &str, base_url: &Url) -> Result<Self, BoxError> {
        let mut token = HeaderValue::from_str(token)?;
        token.set_sensitive(true);
        let client = Client::builder()
            .user_agent(concat!("flight-price-tracker/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            // A redirect would carry the token to another host.
            .redirect(redirect::Policy::none())
            .build()?;
        // A proxy may serve the API under a path: keep it.
        let mut base_url = base_url.clone();
        if !base_url.path().ends_with('/') {
            let path = format!("{}/", base_url.path());
            base_url.set_path(&path);
        }
        let endpoint = base_url.join("aviasales/v3/grouped_prices")?;
        Ok(Self {
            client,
            token,
            endpoint,
        })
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
        Request {
            cache_key: format!(
                "{NAME}:grouped_prices:{origin}:{destination}:{month}:{min}-{max}:{currency}"
            ),
            url,
            currency: query.currency,
        }
    }

    async fn get(&self, request: &Request) -> Result<Vec<Quote>, FetchError> {
        let response = self
            .client
            .get(request.url.clone())
            .header("x-access-token", self.token.clone())
            .send()
            .await
            .map_err(transport_error)?;
        check_status(response.status(), response.headers())?;
        let body = read_body(response).await?;
        answer::quotes(&body, request.currency, dates::now())
    }
}

impl Provider for Travelpayouts {
    fn name(&self) -> &'static str {
        NAME
    }

    fn capabilities(&self) -> Capabilities {
        CAPABILITIES
    }

    fn plan(&self, query: &Query) -> Vec<Request> {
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

    fn fetch<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, Result<Vec<Quote>, FetchError>> {
        Box::pin(self.get(request))
    }
}

/// The body, up to `MAX_BODY_BYTES`.
async fn read_body(mut response: Response) -> Result<Vec<u8>, FetchError> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport_error)? {
        if body.len() + chunk.len() > MAX_BODY_BYTES {
            let detail = "travelpayouts answer too large";
            return Err(FetchError::new(CheckFailure::BadAnswer, detail));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

/// The URL in reqwest's errors holds no secret: the token is a header.
fn transport_error(error: reqwest::Error) -> FetchError {
    debug!(error = %error, "travelpayouts unreachable");
    FetchError::new(CheckFailure::Unreachable, error.to_string())
}

fn check_status(status: StatusCode, headers: &HeaderMap) -> Result<(), FetchError> {
    if status.is_success() {
        return Ok(());
    }
    let detail = format!("travelpayouts answered {status}");
    let (failure, retry_after) = match status {
        StatusCode::TOO_MANY_REQUESTS => (
            CheckFailure::RateLimited,
            Some(retry_after(headers).unwrap_or(RATE_LIMIT_WAIT)),
        ),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => (CheckFailure::TokenRefused, None),
        _ if status.is_server_error() => (CheckFailure::SourceError, retry_after(headers)),
        _ => (CheckFailure::BadAnswer, None),
    };
    Err(FetchError {
        failure,
        detail,
        retry_after,
    })
}

/// `Retry-After` in seconds; the date form is not used by this source.
fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let seconds = headers
        .get(RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(Duration::from_secs(seconds))
}

#[cfg(test)]
pub mod tests;
