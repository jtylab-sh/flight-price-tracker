//! Explore when Travelpayouts is missing, fails or asks to wait.

use std::time::Duration;

use axum::http::StatusCode;
use futures_util::future::join_all;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

use super::http::{ada, get, malpensa, next_month, retry_after};
use crate::{
    dates,
    providers::Source,
    testing::{assert_about, body_json, holds_to_the_second, scalar},
};

#[tokio::test]
async fn a_wait_short_or_long_holds_the_source_and_a_held_source_is_not_called() {
    for wait in [60, 3600] {
        let server = MockServer::start().await;
        let limited = ResponseTemplate::new(429).insert_header("retry-after", wait.to_string());
        Mock::given(method("GET"))
            .respond_with(limited)
            .expect(1)
            .mount(&server)
            .await;
        let (app, db, cookie) = ada(Some(&server)).await;
        let (month, _) = next_month();

        // The next searches find the hold: no call (the mock expects one).
        for _ in 0..3 {
            let held = get(&app, &malpensa(&month), &cookie).await;
            assert_eq!(held.status(), StatusCode::SERVICE_UNAVAILABLE);
            assert_about(retry_after(&held).unwrap().parse().unwrap(), wait);
            let detail = body_json(held).await["detail"].to_string();
            assert!(detail.contains("held"), "{detail}");
        }
        let until: i64 = sqlx::query_scalar("SELECT until FROM source_holds WHERE source = ?1")
            .bind(Source::Travelpayouts)
            .fetch_one(&db)
            .await
            .unwrap();
        assert_about(until - dates::now(), wait);
        let exact = holds_to_the_second(async || {
            let hold = sqlx::query("UPDATE source_holds SET until = ?1").bind(dates::now() + wait);
            hold.execute(&db).await.unwrap();
            let held = get(&app, &malpensa(&month), &cookie).await;
            retry_after(&held) == Some(&wait.to_string())
        });
        assert!(exact.await);
    }
}

#[tokio::test]
async fn searches_waiting_for_a_failed_call_do_not_call_again() {
    let server = MockServer::start().await;
    let failing = ResponseTemplate::new(500).set_delay(Duration::from_millis(200));
    Mock::given(method("GET"))
        .respond_with(failing)
        .expect(1)
        .mount(&server)
        .await;
    let (app, db, cookie) = ada(Some(&server)).await;
    let (month, _) = next_month();

    let query = malpensa(&month);
    let same = (0..5).map(|_| get(&app, &query, &cookie));
    for answer in join_all(same).await {
        assert_eq!(answer.status(), StatusCode::SERVICE_UNAVAILABLE);
    }
    let holds = scalar(&db, "SELECT COUNT(*) FROM source_holds").await;
    assert_eq!(holds, 0, "an ordinary failure holds nothing");
}

#[tokio::test]
async fn without_travelpayouts_or_when_it_fails_the_answer_is_503() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;
    let (month, _) = next_month();
    let query = format!("origins=MXP&month={month}&minStayDays=5&maxStayDays=7");
    let (app, _, cookie) = ada(Some(&server)).await;
    let failed = get(&app, &query, &cookie).await;
    assert_eq!(failed.status(), StatusCode::SERVICE_UNAVAILABLE);
    let detail = &body_json(failed).await["detail"];
    assert_eq!(detail, "travelpayouts did not answer, try again later");

    let (app, _, cookie) = ada(None).await;
    let off = get(&app, &query, &cookie).await;
    assert_eq!(off.status(), StatusCode::SERVICE_UNAVAILABLE);
    let detail = body_json(off).await["detail"].to_string();
    assert!(detail.contains("TRAVELPAYOUTS_TOKEN"), "{detail}");
    let malformed = get(&app, "origins=MXP&month=2027-2&minStayDays=5", &cookie).await;
    assert_eq!(malformed.status(), StatusCode::BAD_REQUEST);
}
