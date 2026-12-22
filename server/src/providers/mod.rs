//! Price sources. Each one implements [`Provider`]: it says what it can do,
//! turns a query into requests and runs one request. The [`Engine`] around
//! it caches answers, paces and retries calls and counts them. Nothing
//! outside this module knows which source answered.

mod cache;
mod engine;
mod query;
mod travelpayouts;

#[cfg(test)]
mod tests;

use std::{future::Future, pin::Pin, time::Duration};

use serde::Serialize;
use url::Url;
use utoipa::ToSchema;

pub use engine::{Engine, QuoteError};
pub use query::{Query, Quote};

use crate::{config::Config, error::BoxError, money::Currency};

/// What a source can do, and how often it may be called.
#[derive(Debug, Clone, Copy)]
pub struct Capabilities {
    /// The shortest gap between two calls the engine keeps.
    pub min_call_gap: Duration,
    /// How long an answer is as good as a new one; the request cache reuses it that long.
    pub fresh_for: Duration,
}

/// One call to a source.
#[derive(Debug, Clone)]
pub struct Request {
    /// Same key, same answer: the request cache's key. Starts with the source's name.
    pub cache_key: String,
    pub url: Url,
    /// The currency prices were asked in.
    pub currency: Currency,
}

/// Why the last check of a trip failed, for its owner (the web app words it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum CheckFailure {
    /// The price source could not be reached or did not answer in time.
    Unreachable,
    /// The price source asked us to slow down.
    RateLimited,
    /// The price source had an error of its own.
    SourceError,
    /// The price source refused the token.
    TokenRefused,
    /// The price source refused the request or sent an answer we cannot read.
    BadAnswer,
    /// Something broke on this server; its log says what.
    Internal,
}

/// A failed call: what kind of failure, and details for the log.
#[derive(Debug, thiserror::Error)]
#[error("{detail}")]
pub struct FetchError {
    pub failure: CheckFailure,
    /// What happened, without secrets.
    pub detail: String,
    /// When the source asked to be called again.
    pub retry_after: Option<Duration>,
}

impl FetchError {
    pub fn new(failure: CheckFailure, detail: impl Into<String>) -> Self {
        Self {
            failure,
            detail: detail.into(),
            retry_after: None,
        }
    }

    /// Whether another try may work.
    pub fn is_temporary(&self) -> bool {
        matches!(
            self.failure,
            CheckFailure::Unreachable | CheckFailure::RateLimited | CheckFailure::SourceError
        )
    }
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait Provider: Send + Sync {
    /// Short lowercase name, stored with every quote and used in logs.
    fn name(&self) -> &'static str;

    fn capabilities(&self) -> Capabilities;

    /// The calls that answer `query`, each with a stable cache key.
    fn plan(&self, query: &Query) -> Vec<Request>;

    /// Runs one call. The quotes may go beyond the query; the engine filters them.
    fn fetch<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, Result<Vec<Quote>, FetchError>>;
}

/// The price source the configuration enables, if any.
pub fn configured(config: &Config) -> Result<Option<Box<dyn Provider>>, BoxError> {
    let token = config
        .travelpayouts_token
        .as_ref()
        .map(|token| token.expose().trim())
        .filter(|token| !token.is_empty());
    let Some(token) = token else {
        return Ok(None);
    };
    let provider = travelpayouts::Travelpayouts::new(token, &config.travelpayouts_base_url)?;
    Ok(Some(Box::new(provider)))
}

#[cfg(test)]
pub mod testing {
    use url::Url;

    pub use super::{query::tests::madeira, travelpayouts::tests::SAMPLE};

    /// Travelpayouts at a mock server's address.
    pub fn travelpayouts(base_url: &str) -> Box<dyn super::Provider> {
        let base_url = Url::parse(base_url).unwrap();
        Box::new(super::travelpayouts::Travelpayouts::new("test-token", &base_url).unwrap())
    }
}
