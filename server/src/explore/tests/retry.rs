//! Explore when a call to Travelpayouts is lost on the way.

use std::time::Duration;

use axum::http::StatusCode;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

use super::http::{ada, ada_at, get, malpensa, next_month};
use crate::providers::testing::{calls, losing};

const AT_ONCE: Duration = Duration::ZERO;
const LATE: Duration = Duration::from_secs(5);

/// A search whose first calls are lost: its status, the calls the source
/// got and the calls we counted.
async fn search(lost: &'static [(Duration, usize)]) -> (StatusCode, u32, i64) {
    let (month, body) = next_month();
    let (source, got) = losing(lost, &body.to_string()).await;
    let (app, db, cookie) = ada_at(Some(source)).await;
    let answer = get(&app, &malpensa(&month), &cookie).await;
    let counted = sqlx::query_scalar("SELECT SUM(calls) FROM source_usage")
        .fetch_one(&db)
        .await
        .unwrap();
    (answer.status(), calls(&got), counted)
}

#[tokio::test]
async fn a_call_dropped_before_its_answer_is_sent_again() {
    assert_eq!(search(&[(AT_ONCE, 0)]).await, (StatusCode::OK, 2, 2));
}

#[tokio::test]
async fn a_call_whose_answer_ends_halfway_is_sent_again() {
    assert_eq!(search(&[(AT_ONCE, 200)]).await, (StatusCode::OK, 2, 2));
}

#[tokio::test]
async fn a_lost_call_is_sent_again_once_and_not_after_a_long_wait() {
    let failed = StatusCode::SERVICE_UNAVAILABLE;
    let twice = search(&[(AT_ONCE, 0), (AT_ONCE, 0)]).await;
    assert_eq!(twice, (failed, 2, 2));
    let late = search(&[(LATE, 0)]).await;
    assert_eq!(late, (failed, 1, 1));
}

#[tokio::test]
async fn an_answer_the_source_gave_is_not_asked_for_again() {
    let (month, _) = next_month();
    // The last one is an answer we cannot read.
    for status in [500, 502, 503, 400, 401, 404, 200] {
        let server = MockServer::start().await;
        let answer = ResponseTemplate::new(status).set_body_string(r#"{"data": 1}"#);
        let call = Mock::given(method("GET")).respond_with(answer).expect(1);
        call.mount(&server).await;
        let (app, _, cookie) = ada(Some(&server)).await;
        let failed = get(&app, &malpensa(&month), &cookie).await;
        assert_eq!(failed.status(), StatusCode::SERVICE_UNAVAILABLE, "{status}");
    }
}
