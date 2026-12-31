//! Explore through the HTTP app, against a mocked Travelpayouts.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use axum::{Router, body::Body, http::StatusCode, response::Response};
use futures_util::future::join_all;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tower::ServiceExt;
use url::Url;
use wiremock::{
    Mock, MockServer, Respond, ResponseTemplate,
    matchers::{header, method, path, query_param},
};

use crate::{
    dates, db,
    providers::Explorer,
    state::AppState,
    testing::{self, body_json, holds_to_the_second, request, run, signed_in},
    trips::TripSettings,
};

/// The app with Explore asking `source` (None: no Travelpayouts), and Ada signed in.
pub(super) async fn ada(source: Option<&MockServer>) -> (Router, SqlitePool, String) {
    ada_at(source.map(MockServer::uri)).await
}

/// The same, with the source at this address.
pub(super) async fn ada_at(source: Option<String>) -> (Router, SqlitePool, String) {
    let db = db::connect("sqlite::memory:").await.unwrap();
    let explorer = source.map(|address| {
        let base_url = Url::parse(&address).unwrap();
        Explorer::new("test-token", &base_url).unwrap()
    });
    let state = AppState::new(db, None)
        .with_trips(TripSettings::default())
        .with_explorer(explorer);
    testing::ada(state).await
}

pub(super) async fn get(app: &Router, query: &str, cookie: &str) -> axum::response::Response {
    let path = format!("/api/explore?{query}");
    let request = request("GET", &path, cookie).body(Body::empty()).unwrap();
    app.clone().oneshot(request).await.unwrap()
}

/// Next month from Malpensa: Palermo 6 days for 29 on Ryanair, Barcelona 7
/// days for 30 on easyJet.
pub(super) fn next_month() -> (String, Value) {
    let month = dates::next_month(dates::today()).unwrap();
    let day = |days| dates::add_days(month, days).unwrap().to_string();
    let entry = |to: &str, price, airline: &str, out: i64, back: i64| {
        json!({"origin_airport": "MXP", "destination_airport": to, "price": price,
            "airline": airline, "transfers": 0, "return_transfers": 0,
            "departure_at": format!("{}T08:00:00+01:00", day(out)),
            "return_at": format!("{}T20:00:00+01:00", day(back))})
    };
    let body = json!({"success": true, "currency": "eur", "data": [
        entry("PMO", 29, "FR", 2, 8),
        entry("BCN", 30, "U2", 3, 10),
    ]});
    (month.to_string()[..7].to_owned(), body)
}

#[tokio::test]
async fn answers_are_reused_and_blocked_airlines_apply() {
    let server = MockServer::start().await;
    let (month, body) = next_month();
    Mock::given(method("GET"))
        .and(path("/aviasales/v3/prices_for_dates"))
        .and(query_param("origin", "MXP"))
        .and(query_param("departure_at", month.as_str()))
        .and(header("x-access-token", "test-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .expect(1)
        .mount(&server)
        .await;
    let (app, db, cookie) = ada(Some(&server)).await;
    let query = format!("origins=MXP&month={month}&minStayDays=5&maxStayDays=7");

    assert_eq!(
        get(&app, &query, "").await.status(),
        StatusCode::UNAUTHORIZED
    );
    let answer = body_json(get(&app, &query, &cookie).await).await;
    assert_eq!(answer[0]["destination"], "PMO");
    assert_eq!(
        answer[0]["price"],
        json!({"amount": 2900, "currency": "EUR"})
    );
    assert_eq!(answer[0]["airlineName"], "Ryanair");
    assert_eq!(answer[0]["source"], "travelpayouts");
    assert_eq!(answer[1]["destination"], "BCN");
    run(&db, "UPDATE users SET blocked_airlines = 'U2'").await;
    // Another account, another stay: the same answer, from the cache.
    let bob = signed_in(&app, &db, "bob").await;
    let shorter = format!("origins=MXP&month={month}&minStayDays=5&maxStayDays=6");
    let answer = body_json(get(&app, &shorter, &bob).await).await;
    assert_eq!(answer.as_array().unwrap().len(), 1, "{answer}");
    let answer = body_json(get(&app, &query, &cookie).await).await;
    assert_eq!(
        answer.as_array().unwrap().len(),
        1,
        "U2 is blocked: {answer}"
    );
}

/// Answers `body` after `delay`, noting when each call came in.
struct Arrivals {
    body: Value,
    at: Arc<Mutex<Vec<Instant>>>,
}

impl Respond for Arrivals {
    fn respond(&self, _: &wiremock::Request) -> ResponseTemplate {
        self.at.lock().unwrap().push(Instant::now());
        let answer = ResponseTemplate::new(200).set_body_json(&self.body);
        answer.set_delay(Duration::from_millis(300))
    }
}

#[tokio::test]
async fn one_call_per_search_at_a_time_and_the_answers_that_came_are_kept() {
    let server = MockServer::start().await;
    let (month, body) = next_month();
    let slow = ResponseTemplate::new(200)
        .set_body_json(&body)
        .set_delay(Duration::from_millis(200));
    for origin in ["MXP", "CAG"] {
        Mock::given(query_param("origin", origin))
            .respond_with(slow.clone())
            .expect(1)
            .mount(&server)
            .await;
    }
    Mock::given(query_param("origin", "LIN"))
        .respond_with(ResponseTemplate::new(500))
        .expect(2)
        .mount(&server)
        .await;
    let (app, _, cookie) = ada(Some(&server)).await;

    // Five identical searches at once: one call, the others read the cache.
    let query = malpensa(&month);
    let same = (0..5).map(|_| get(&app, &query, &cookie));
    for answer in join_all(same).await {
        assert_eq!(answer.status(), StatusCode::OK);
    }
    // Two calls at a time for the whole server: the third airport's call
    // starts once one of the first two is answered.
    let at = Arc::default();
    let arrivals = Arrivals {
        body,
        at: Arc::clone(&at),
    };
    Mock::given(query_param("currency", "eur"))
        .respond_with(arrivals)
        .expect(3)
        .mount(&server)
        .await;
    let three = format!("origins=BGY,FCO,NAP&month={month}&minStayDays=5&maxStayDays=7");
    assert_eq!(get(&app, &three, &cookie).await.status(), StatusCode::OK);
    let at = at.lock().unwrap().clone();
    assert!(at[1] - at[0] < Duration::from_millis(250), "two at once");
    assert!(
        at[2] - at[0] >= Duration::from_millis(300),
        "the third waits"
    );
    // Linate fails; Cagliari's answer is kept, so the retry asks Linate only.
    let both = format!("origins=CAG,LIN&month={month}&minStayDays=5&maxStayDays=7");
    for _ in 0..2 {
        let failed = get(&app, &both, &cookie).await;
        assert_eq!(failed.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(retry_after(&failed), None);
    }
}

#[tokio::test]
async fn an_answer_is_asked_again_once_an_hour_old() {
    let server = MockServer::start().await;
    let (month, body) = next_month();
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;
    let (app, db, cookie) = ada(Some(&server)).await;

    for _ in 0..2 {
        assert_eq!(
            get(&app, &malpensa(&month), &cookie).await.status(),
            StatusCode::OK
        );
    }
    let calls = async || server.received_requests().await.unwrap().len();
    assert_eq!(calls().await, 1);
    let again = holds_to_the_second(async |now| {
        let before = calls().await;
        let old = sqlx::query("UPDATE price_cache SET fetched_at = ?1").bind(now - 3600);
        old.execute(&db).await.unwrap();
        let answer = get(&app, &malpensa(&month), &cookie).await;
        answer.status() == StatusCode::OK && calls().await == before + 1
    });
    assert!(again.await);
}

pub(super) fn malpensa(month: &str) -> String {
    format!("origins=MXP&month={month}&minStayDays=5&maxStayDays=7")
}

pub(super) fn retry_after(response: &Response) -> Option<&str> {
    let value = response.headers().get("retry-after")?;
    value.to_str().ok()
}
