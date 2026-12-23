//! One call to the model, over Anthropic's Messages API. Written from its
//! documentation of December 2026:
//! - the request and the answer: <https://platform.claude.com/docs/en/api/messages/create>
//! - the version header: <https://platform.claude.com/docs/en/api/versioning>
//! - errors: <https://platform.claude.com/docs/en/api/errors>

use std::time::Duration;

use reqwest::{
    Client, StatusCode,
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue},
};
use serde::Deserialize;
use serde_json::json;
use time::Date;
use url::Url;

use super::{answer::Answer, prompt};
use crate::{
    config,
    error::BoxError,
    providers::http::{self, MAX_BODY_BYTES},
};

const API_VERSION: &str = "2026-10-21";
/// The whole call, from the connection to the end of the answer. The web app
/// gives up on a request after 25 seconds. Short in tests.
const DEADLINE: Duration = Duration::from_secs(if cfg!(test) { 2 } else { 20 });
/// What the model may write. It thinks first and that counts too; an answer
/// is a few hundred tokens.
const MAX_TOKENS: u32 = 4000;

pub struct Model {
    client: Client,
    key: HeaderValue,
    messages: Url,
    name: String,
}

/// What a call is billed for.
#[derive(Deserialize)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
}

/// Why a text could not be read, for the log: nothing of the text, the answer
/// or the key, and no message of the provider, which can quote them.
#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error("the provider answered {} ({kind}){}", .status.as_u16(), hint(*.status))]
    Refused { status: StatusCode, kind: String },
    #[error("the provider did not answer in time")]
    Slow,
    #[error("the provider cannot be reached: {0}")]
    Unreachable(reqwest::Error),
    #[error("the model stopped before the end of its answer ({0})")]
    Stopped(String),
    #[error("the answer is not in the form asked for")]
    Unreadable,
}

fn hint(status: StatusCode) -> &'static str {
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => ": check DESCRIBE_API_KEY",
        StatusCode::NOT_FOUND => ": check DESCRIBE_MODEL",
        _ => "",
    }
}

#[derive(Deserialize)]
struct Message {
    content: Vec<Block>,
    stop_reason: String,
    usage: Usage,
}

/// A part of the answer: `text`, or another type without one (`thinking`).
#[derive(Deserialize)]
struct Block {
    r#type: String,
    #[serde(default)]
    text: String,
}

#[derive(Deserialize)]
struct ErrorBody {
    error: ErrorType,
}

#[derive(Deserialize)]
struct ErrorType {
    r#type: String,
}

impl Model {
    pub fn new(key: &str, name: &str, base_url: &Url) -> Result<Self, BoxError> {
        let mut key = HeaderValue::from_str(&format!("Bearer {key}")).map_err(|_| {
            "DESCRIBE_API_KEY has characters no key has: copy the key again, or remove \
            DESCRIBE_API_KEY"
        })?;
        key.set_sensitive(true);
        Ok(Self {
            client: http::client()?,
            key,
            messages: config::base_url(base_url).join("v1/messages")?,
            name: name.to_owned(),
        })
    }

    /// Asks once, never again: a call that failed may have been billed.
    pub async fn ask(&self, today: Date, text: &str) -> Result<(Answer, Usage), Failure> {
        let body = json!({
            "model": self.name,
            "max_tokens": MAX_TOKENS,
            "system": prompt::instructions(today),
            "messages": [{ "role": "user", "content": text }],
            "output_config": {
                "effort": "low",
                "format": { "type": "json_schema", "schema": prompt::schema() },
            },
        });
        let response = self
            .client
            .post(self.messages.clone())
            .timeout(DEADLINE)
            .header(AUTHORIZATION, self.key.clone())
            .header("anthropic-version", API_VERSION)
            .header(CONTENT_TYPE, "application/json")
            .body(body.to_string())
            .send()
            .await
            .map_err(transport)?;
        let status = response.status();
        let body = http::read_capped(response, MAX_BODY_BYTES).await;
        let body = body.map_err(transport)?.unwrap_or_default();
        if !status.is_success() {
            let error = serde_json::from_slice::<ErrorBody>(&body);
            let kind = error.map_or_else(|_| String::new(), |body| body.error.r#type);
            let kind = loggable(kind);
            return Err(Failure::Refused { status, kind });
        }
        let message: Message = serde_json::from_slice(&body).map_err(|_| Failure::Unreadable)?;
        if message.stop_reason != "end_turn" {
            return Err(Failure::Stopped(loggable(message.stop_reason)));
        }
        let mut blocks = message.content.into_iter().rev();
        let written = blocks.find(|block| block.r#type == "text");
        let written = written.ok_or(Failure::Unreadable)?.text;
        // What is wrong with it is not said: serde would quote it.
        let answer = serde_json::from_str(&written).map_err(|_| Failure::Unreadable)?;
        Ok((answer, message.usage))
    }
}

fn transport(error: reqwest::Error) -> Failure {
    if error.is_timeout() {
        Failure::Slow
    } else {
        Failure::Unreachable(error.without_url())
    }
}

/// One of the provider's own words, such as `overloaded_error`. Anything else
/// in its place could be text that must not be in the log.
fn loggable(word: String) -> String {
    let own = |c: char| c.is_ascii_lowercase() || c == '_';
    if !word.is_empty() && word.len() <= 40 && word.chars().all(own) {
        word
    } else {
        "no reason given".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_is_hidden_when_headers_are_printed() {
        let address = Url::parse("http://unused.invalid").unwrap();
        let model = Model::new("fake-model-key", "any", &address).unwrap();
        assert_eq!(format!("{:?}", model.key), "Sensitive");
    }
}
