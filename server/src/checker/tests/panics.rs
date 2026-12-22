use std::time::Duration;

use url::Url;

use super::{checker, scalar};
use crate::{
    checker::ERROR_SLEEP,
    providers::{BoxFuture, Capabilities, FetchError, Provider, Query, Quote, Request},
};

/// A source with a bug: every call panics.
struct Panicking;

impl Provider for Panicking {
    fn name(&self) -> &'static str {
        "panicking"
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            min_call_gap: Duration::ZERO,
            fresh_for: Duration::ZERO,
        }
    }

    fn plan(&self, query: &Query) -> Vec<Request> {
        vec![Request {
            cache_key: "panicking".into(),
            url: Url::parse("http://localhost/").unwrap(),
            currency: query.currency,
        }]
    }

    fn fetch<'a>(&'a self, request: &'a Request) -> BoxFuture<'a, Result<Vec<Quote>, FetchError>> {
        Box::pin(async move {
            assert!(request.cache_key.is_empty(), "a bug in the source");
            Ok::<Vec<Quote>, FetchError>(Vec::new())
        })
    }
}

#[tokio::test]
async fn a_panic_fails_the_check_and_the_checker_carries_on() {
    let (mut checker, db) = checker(Box::new(Panicking)).await;

    assert_eq!(checker.step().await, ERROR_SLEEP);
    let error: String = sqlx::query_scalar("SELECT last_error FROM trips")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(error, "internal");
    assert_eq!(scalar(&db, "SELECT failures FROM trips").await, 1);
    // It backs off like any failure instead of panicking again at once.
    assert!(checker.step().await > Duration::from_secs(800));
}
