//! What every source's HTTP calls share: the client, the size limit of an
//! answer, and how statuses and transport errors become failures.

use std::time::Duration;

use reqwest::{
    Client, RequestBuilder, Response, StatusCode,
    header::{HeaderMap, RETRY_AFTER},
    redirect,
};
use serde_json::error::Category;
use tracing::debug;

use super::{Cause, CheckFailure, FetchError, Source};
use crate::error::BoxError;

/// An answer is at most a few hundred kilobytes; one far bigger is not an answer.
pub const MAX_BODY_BYTES: usize = 1024 * 1024;
/// A connection without calls for this long is not used again. A call sent
/// as the source closes its end gets no answer, so ours has to go first:
/// common servers (Node, Apache) wait 5 seconds or more.
const MAX_IDLE: Duration = Duration::from_secs(4);

/// A client that sends our name, gives up on slow sources and never follows
/// a redirect: it would carry a token or key to another host.
pub fn client() -> Result<Client, BoxError> {
    Ok(Client::builder()
        .user_agent(concat!("flight-price-tracker/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .pool_idle_timeout(MAX_IDLE)
        .redirect(redirect::Policy::none())
        .build()?)
}

/// Sends one call; its answer, unless its status says it failed (see
/// `check_status`). A call that got no answer is `Unreachable`, which no
/// status means.
pub async fn send(
    source: Source,
    call: RequestBuilder,
    rate_limit_wait: Duration,
    token: bool,
) -> Result<Response, FetchError> {
    let sent = call.send().await;
    let response = sent.map_err(|error| transport_error(source, error))?;
    let (status, headers) = (response.status(), response.headers());
    check_status(source, status, headers, rate_limit_wait, token)?;
    Ok(response)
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
fn transport_error(source: Source, error: reqwest::Error) -> FetchError {
    let error = error.without_url();
    debug!(provider = source.as_str(), error = %error, "price source unreachable");
    FetchError::new(CheckFailure::Unreachable, error.to_string())
}

/// The failure an unsuccessful status means. A rate limit holds calls for
/// the source's `Retry-After`, or `rate_limit_wait` without one. A redirect,
/// or a refusal when we send no `token`, means the source blocks us or
/// moved: it is held like a rate limit. The detail never has the URL.
fn check_status(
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
/// page in its place: the source blocks us or moved), or a bad answer to
/// this call: in a shape we cannot read, empty or cut short.
pub fn unreadable(source: Source, error: &serde_json::Error) -> FetchError {
    let detail = format!("unreadable {} answer: {error}", source.as_str());
    match error.classify() {
        Category::Syntax => blocked(detail),
        _ => FetchError::new(CheckFailure::BadAnswer, detail),
    }
}

/// The source blocks us or changed: held like a rate limit.
fn blocked(detail: String) -> FetchError {
    FetchError::new(CheckFailure::RateLimited, detail).caused(Cause::Blocked)
}

#[cfg(test)]
mod tests {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        time::sleep,
    };

    use super::*;

    #[tokio::test]
    async fn a_connection_idle_for_as_long_as_a_source_keeps_one_is_not_used() {
        let source = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", source.local_addr().unwrap());
        // Answers one call on each connection and closes it at the next: what
        // a call meets when it is sent as the source closes the connection.
        tokio::spawn(async move {
            loop {
                let (mut connection, _) = source.accept().await.unwrap();
                let mut call = [0; 1024];
                assert_ne!(connection.read(&mut call).await.unwrap(), 0);
                let answer = b"HTTP/1.1 204 No Content\r\n\r\n";
                connection.write_all(answer).await.unwrap();
                let _ = connection.read(&mut call).await;
            }
        });
        let client = client().unwrap();
        client.get(&url).send().await.unwrap();
        sleep(Duration::from_secs(5)).await;
        client.get(&url).send().await.unwrap();
    }
}
