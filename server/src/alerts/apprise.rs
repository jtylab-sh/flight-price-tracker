//! The Apprise API's stateless notify endpoint: the URLs travel with each
//! message, so the Apprise container stores nothing. Its answer says only
//! whether every service took the message; its body is never read or
//! logged, since it can quote the URLs.

use std::time::Duration;

use reqwest::{
    Client, StatusCode,
    header::{ACCEPT, CONTENT_TYPE},
    redirect,
};
use serde::Serialize;
use url::Url;
use utoipa::ToSchema;

use super::message::Message;
use crate::{config, error::BoxError};

/// Apprise answers once the service has, and its email plugin alone waits
/// 15 s to connect. A call that times out fails that one URL; only a
/// connection that the sidecar refuses ends a round. Short in tests.
const TIMEOUT: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 30 });

pub struct Apprise {
    client: Client,
    endpoint: Url,
}

/// Why a message did not go out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum SendError {
    /// No connection to Apprise: the sidecar is down.
    Unreachable,
    /// Apprise cannot use the URL.
    Refused,
    /// The service failed, refused the message or did not answer in time,
    /// or Apprise had an error.
    Failed,
}

impl SendError {
    /// The code stored with an alert whose delivery failed.
    pub fn code(self) -> &'static str {
        match self {
            Self::Unreachable => "unreachable",
            Self::Refused => "refused",
            Self::Failed => "failed",
        }
    }
}

#[derive(Serialize)]
struct Notify<'a> {
    urls: [&'a str; 1],
    title: &'a str,
    body: &'a str,
    #[serde(rename = "type")]
    kind: &'static str,
    format: &'static str,
}

impl Apprise {
    pub fn new(base_url: &Url) -> Result<Self, BoxError> {
        let client = Client::builder()
            .user_agent(concat!("flight-price-tracker/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(5))
            .timeout(TIMEOUT)
            // The URLs are in the body: a redirect must not carry them on.
            .redirect(redirect::Policy::none())
            .build()?;
        let endpoint = config::base_url(base_url).join("notify")?;
        Ok(Self { client, endpoint })
    }

    /// Sends `message` to one URL. One URL per call: with several, Apprise
    /// skips the ones it cannot use and fails the whole call when one
    /// service fails, so a retry would repeat the message to the others.
    pub async fn send(&self, url: &str, message: &Message) -> Result<(), SendError> {
        let notify = Notify {
            urls: [url],
            title: &message.title,
            body: &message.body,
            kind: "info",
            format: "text",
        };
        let body = serde_json::to_vec(&notify).map_err(|_| SendError::Failed)?;
        let response = self
            .client
            .post(self.endpoint.clone())
            .header(CONTENT_TYPE, "application/json")
            .header(ACCEPT, "application/json")
            .body(body)
            .send()
            .await
            .map_err(|error| failure(&error))?;
        match response.status() {
            status if status.is_success() => Ok(()),
            StatusCode::BAD_REQUEST => Err(SendError::Refused),
            _ => Err(SendError::Failed),
        }
    }
}

/// No connection means the sidecar is down; any other error (a timeout) is
/// that one URL's failure.
fn failure(error: &reqwest::Error) -> SendError {
    if error.is_connect() {
        SendError::Unreachable
    } else {
        SendError::Failed
    }
}
