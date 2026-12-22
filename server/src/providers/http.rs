//! What every source's HTTP calls share: the client, the size limit of an
//! answer, and how statuses and transport errors become failures.

use std::time::Duration;

use reqwest::{
    Client, Response, StatusCode,
    header::{HeaderMap, RETRY_AFTER},
    redirect,
};
use serde_json::error::Category;
use tracing::debug;

use super::{Cause, CheckFailure, FetchError, Source};
use crate::error::BoxError;

/// An answer is at most a few hundred kilobytes; one far bigger is not an answer.
pub const MAX_BODY_BYTES: usize = 1024 * 1024;

/// A client that sends our name, gives up on slow sources and never follows
/// a redirect: it would carry a token or key to another host.
pub fn client() -> Result<Client, BoxError> {
    Ok(Client::builder()
        .user_agent(concat!("flight-price-tracker/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .redirect(redirect::Policy::none())
        .build()?)
}

/// The body, up to `MAX_BODY_BYTES`.
pub async fn read_body(source: Source, response: Response) -> Result<Vec<u8>, FetchError> {
    let body = read_capped(response, MAX_BODY_BYTES)
        .await
        .map_err(|error| transport_error(source, error))?;
    body.ok_or_else(|| {
        let detail = format!("{} answer too large", source.as_str());
        FetchError::new(CheckFailure::BadAnswer, detail)
    })
}

/// The body, or None when it is longer than `max` bytes: read no further.
pub async fn read_capped(
    mut response: Response,
    max: usize,
) -> Result<Option<Vec<u8>>, reqwest::Error> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if body.len() + chunk.len() > max {
            return Ok(None);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Some(body))
}

/// Without the URL: a source's key may be one of its query parameters.
pub fn transport_error(source: Source, error: reqwest::Error) -> FetchError {
    let error = error.without_url();
    debug!(provider = source.as_str(), error = %error, "price source unreachable");
    FetchError::new(CheckFailure::Unreachable, error.to_string())
}

/// The failure an unsuccessful status means. A rate limit holds calls for
/// the source's `Retry-After`, or `rate_limit_wait` without one. A redirect,
/// or a refusal when we send no `token`, means the source blocks us or
/// moved: it is held like a rate limit. The detail never has the URL.
pub fn check_status(
    source: Source,
    status: StatusCode,
    headers: &HeaderMap,
    rate_limit_wait: Duration,
    token: bool,
) -> Result<(), FetchError> {
    if status.is_success() {
        return Ok(());
    }
    let detail = format!("{} answered {status}", source.as_str());
    let refused = matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN);
    if status.is_redirection() || (refused && !token) {
        return Err(blocked(detail));
    }
    let (failure, retry_after) = match status {
        StatusCode::TOO_MANY_REQUESTS => (
            CheckFailure::RateLimited,
            Some(retry_after(headers).unwrap_or(rate_limit_wait)),
        ),
        _ if refused => (CheckFailure::TokenRefused, None),
        _ if status.is_server_error() => (CheckFailure::SourceError, retry_after(headers)),
        _ => (CheckFailure::BadAnswer, None),
    };
    Err(FetchError {
        retry_after,
        ..FetchError::new(failure, detail)
    })
}

/// `Retry-After` in seconds; the date form is not used by these sources.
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

/// A body that does not parse as the source's answer: not JSON at all (a
/// page in its place: the source blocks us or moved), JSON in a shape we
/// cannot read (the source changed its format), or empty or cut short (a
/// bad answer to this call only).
pub fn unreadable(source: Source, error: &serde_json::Error) -> FetchError {
    let detail = format!("unreadable {} answer: {error}", source.as_str());
    let bad = FetchError::new(CheckFailure::BadAnswer, detail.clone());
    match error.classify() {
        Category::Syntax => blocked(detail),
        Category::Eof => bad,
        Category::Data | Category::Io => bad.caused(Cause::Unreadable),
    }
}

/// The source blocks us or changed: held like a rate limit.
fn blocked(detail: String) -> FetchError {
    FetchError::new(CheckFailure::RateLimited, detail).caused(Cause::Blocked)
}
