//! Alerts from the checker's side: recorded with the check that found the
//! low, delivered once to each URL.

use std::{path::Path, time::Duration};

use axum::{Router, http::StatusCode};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use url::Url;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_string_contains, method},
};

use super::{check_at, day, quote, scalar, sources::found};
use crate::{
    airports,
    alerts::{self, Notifier},
    checker::save,
    dates, db,
    http::app,
    state::AppState,
    testing::{SECRET_URL, apprise, body_json, notifier, send, signed_in},
    trips::TripSettings,
};

/// Ada, her notification URL, and her trip from Malpensa to Madeira a month
/// from now, made through the API; alerts go to `apprise`.
pub(super) async fn ada(apprise: &MockServer) -> (Router, SqlitePool, String, Notifier) {
    airports::init().unwrap();
    let db = db::connect("sqlite::memory:").await.unwrap();
    let state = AppState::new(db.clone(), None).with_trips(TripSettings::default());
    let app = app(state, Path::new("missing"));
    let ada = signed_in(&app, &db, "ada").await;
    let trip = json!({
        "origins": ["MXP"], "destinations": ["FNC"],
        "earliestDeparture": day(30), "latestReturn": day(45),
        "minStayDays": 5, "maxStayDays": 7,
    });
    let created = send(&app, "POST", "/api/trips", &ada, trip).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let urls = json!({ "urls": [SECRET_URL] });
    send(&app, "PUT", "/api/me/notifications", &ada, urls).await;
    (app, db, ada, notifier(apprise))
}

/// Saves a check that found one option, at `price`.
pub(super) async fn check(db: &SqlitePool, price: i64) {
    let trip = save::next_due(db).await.unwrap().unwrap();
    let (today, now) = (dates::today(), dates::now());
    let quotes = [quote(31, 37, price, now)];
    let saved = save::quotes(db, &trip, &found(&quotes), &check_at(today, now)).await;
    saved.unwrap().unwrap();
}

async fn run(db: &SqlitePool, sql: &'static str) {
    sqlx::query(sql).execute(db).await.unwrap();
}

/// Each alert recorded: kind, price and the lowest price before it.
pub(super) async fn recorded(db: &SqlitePool) -> Vec<(String, i64, Option<i64>)> {
    let sql = "SELECT kind, price_minor, previous_minor FROM alerts ORDER BY id";
    sqlx::query_as(sql).fetch_all(db).await.unwrap()
}

#[tokio::test]
async fn each_new_low_alerts_once_and_a_new_currency_starts_over() {
    let apprise = MockServer::start().await;
    let (app, db, ada, _) = ada(&apprise).await;
    // The baseline, the same low again, a higher price, a new low, the same.
    for price in [14_200, 14_200, 16_000, 12_000, 12_000] {
        check(&db, price).await;
        // Delivered, so a later alert does not replace it.
        run(&db, "UPDATE alerts SET sent_at = 1 WHERE sent_at IS NULL").await;
    }
    let usd = json!({ "currency": "USD" });
    let changed = send(&app, "PATCH", "/api/trips/1", &ada, usd).await;
    assert_eq!(changed.status(), StatusCode::OK);
    // Higher than the low in euros, but the first price in dollars.
    check(&db, 15_000).await;

    let expected: [(String, i64, Option<i64>); 3] = [
        ("first_price".to_owned(), 14_200, None),
        ("new_low".to_owned(), 12_000, Some(14_200)),
        ("first_price".to_owned(), 15_000, None),
    ];
    assert_eq!(recorded(&db).await, expected);
}

#[tokio::test]
async fn a_later_low_or_a_new_search_replaces_undelivered_alerts() {
    let apprise = MockServer::start().await;
    let (app, db, ada, _) = ada(&apprise).await;
    check(&db, 14_200).await;
    check(&db, 12_000).await;
    let newest = [("new_low".to_owned(), 12_000, Some(14_200))];
    assert_eq!(recorded(&db).await, newest);
    let dates = json!({ "maxStayDays": 6 });
    send(&app, "PATCH", "/api/trips/1", &ada, dates).await;
    assert!(recorded(&db).await.is_empty());
}

#[tokio::test]
async fn without_notification_urls_nothing_is_recorded() {
    let apprise = MockServer::start().await;
    let (_, db, _, _) = ada(&apprise).await;
    run(&db, "UPDATE users SET apprise_urls = NULL").await;
    check(&db, 14_200).await;
    assert!(recorded(&db).await.is_empty());
}

#[tokio::test]
async fn an_alert_goes_out_once_across_a_retry_and_a_restart() {
    let apprise = MockServer::start().await;
    let unavailable = ResponseTemplate::new(503);
    let once = Mock::given(method("POST")).respond_with(unavailable);
    once.up_to_n_times(1).mount(&apprise).await;
    let ok = ResponseTemplate::new(200);
    let always = Mock::given(method("POST")).respond_with(ok);
    always.mount(&apprise).await;
    let (_, db, _, notifier) = ada(&apprise).await;
    check(&db, 14_200).await;

    // Apprise is down: the retry is a minute away, and nothing is due before.
    let next = alerts::deliver(&db, &notifier).await.unwrap();
    let wait = next.unwrap() - dates::now();
    assert!((50..=60).contains(&wait), "{wait}");
    assert_eq!(alerts::deliver(&db, &notifier).await.unwrap(), next);
    // The same low in the next check is no second alert.
    check(&db, 14_200).await;

    // After a restart, once the retry is due, it goes out.
    run(&db, "UPDATE alerts SET next_attempt_at = 0").await;
    let restarted = crate::testing::notifier(&apprise);
    assert_eq!(alerts::deliver(&db, &restarted).await.unwrap(), None);
    assert_eq!(alerts::deliver(&db, &restarted).await.unwrap(), None);

    let requests = apprise.received_requests().await.unwrap();
    assert_eq!(requests.len(), 2);
    let sent = "SELECT COUNT(*) FROM alerts WHERE sent_at IS NOT NULL AND attempts = 2";
    assert_eq!(scalar(&db, sent).await, 1);
    assert_eq!(scalar(&db, "SELECT COUNT(*) FROM alerts").await, 1);
    let message: Value = serde_json::from_slice(&requests[1].body).unwrap();
    assert_eq!(message["urls"], json!([SECRET_URL]));
    assert_eq!(message["title"], "Tracking started for MXP → FNC: €142");
    let body = message["body"].as_str().unwrap();
    let link = "\nTrip: https://flights.example.com/trips/1";
    assert!(body.contains(link), "{body}");
}

/// Ntfy takes every message, the Discord webhook (revoked) none.
async fn ntfy_and_discord() -> MockServer {
    let apprise = MockServer::start().await;
    let refused = ResponseTemplate::new(424);
    let discord = Mock::given(body_string_contains("discord://"));
    discord.respond_with(refused).mount(&apprise).await;
    let ok = ResponseTemplate::new(200);
    let always = Mock::given(method("POST")).respond_with(ok);
    always.mount(&apprise).await;
    apprise
}

#[tokio::test]
async fn only_failing_urls_are_retried_until_a_day_has_passed() {
    let apprise = ntfy_and_discord().await;
    let (app, db, ada, notifier) = ada(&apprise).await;
    let urls = json!({ "urls": [SECRET_URL, "discord://1234/fake-hook"] });
    send(&app, "PUT", "/api/me/notifications", &ada, urls).await;
    check(&db, 14_200).await;
    for _ in 0..3 {
        alerts::deliver(&db, &notifier).await.unwrap();
        run(&db, "UPDATE alerts SET next_attempt_at = 0").await;
    }
    let pending = "SELECT COUNT(*) FROM alerts WHERE failed_at IS NULL AND sent_at IS NULL";
    assert_eq!(scalar(&db, pending).await, 1);
    // A day later the alert is given up, and Settings says so.
    run(&db, "UPDATE alerts SET created_at = created_at - 86400").await;
    alerts::deliver(&db, &notifier).await.unwrap();
    let requests = apprise.received_requests().await.unwrap();
    let to = |scheme: &str| {
        requests
            .iter()
            .filter(|call| String::from_utf8_lossy(&call.body).contains(scheme))
            .count()
    };
    assert_eq!((to("ntfy://"), to("discord://")), (1, 4));
    let read = send(&app, "GET", "/api/me/notifications", &ada, Value::Null).await;
    let failure = body_json(read).await["lastFailure"].clone();
    assert_eq!(failure["error"], "failed");
}

#[tokio::test]
async fn a_url_that_times_out_fails_alone_and_goes_last() {
    let apprise = MockServer::start().await;
    // A mail server that drops packets: Apprise answers after the timeout.
    let late = ResponseTemplate::new(200).set_delay(Duration::from_secs(5));
    let slow = Mock::given(body_string_contains("mailto://"));
    slow.respond_with(late).mount(&apprise).await;
    let ok = ResponseTemplate::new(200);
    let always = Mock::given(method("POST")).respond_with(ok);
    always.mount(&apprise).await;
    let (app, db, ada, notifier) = ada(&apprise).await;
    let (mail, other) = ("mailto://smtp.invalid", "ntfy://ntfy.sh/fpt-other");
    let urls = json!({ "urls": [mail, SECRET_URL] });
    send(&app, "PUT", "/api/me/notifications", &ada, urls).await;
    check(&db, 14_200).await;
    alerts::deliver(&db, &notifier).await.unwrap();
    // On the retry, a URL added since goes before the one that timed out.
    let urls = json!({ "urls": [mail, SECRET_URL, other] });
    send(&app, "PUT", "/api/me/notifications", &ada, urls).await;
    run(&db, "UPDATE alerts SET next_attempt_at = 0").await;
    alerts::deliver(&db, &notifier).await.unwrap();
    let requests = apprise.received_requests().await.unwrap();
    let to: Vec<Value> = requests
        .iter()
        .map(|call| serde_json::from_slice::<Value>(&call.body).unwrap())
        .map(|message| message["urls"][0].clone())
        .collect();
    assert_eq!(to, [mail, SECRET_URL, other, mail]);
    let waiting = "SELECT COUNT(*) FROM alerts
        WHERE failed_at IS NULL AND sent_at IS NULL AND last_error = 'failed'";
    assert_eq!(scalar(&db, waiting).await, 1);
}

#[tokio::test]
async fn an_unreachable_apprise_is_retried_without_giving_up() {
    let (_, db, _, _) = ada(&MockServer::start().await).await;
    let closed = Url::parse("http://127.0.0.1:9").unwrap();
    let notifier = Notifier::new(&closed, None).unwrap();
    check(&db, 14_200).await;
    let next = alerts::deliver(&db, &notifier).await.unwrap();
    assert!(next.unwrap() > dates::now());
    let waiting = "SELECT COUNT(*) FROM alerts
        WHERE failed_at IS NULL AND sent_at IS NULL AND last_error = 'unreachable'";
    assert_eq!(scalar(&db, waiting).await, 1);
}

#[tokio::test]
async fn urls_apprise_cannot_use_are_given_up_at_once() {
    let apprise = apprise(400).await;
    let (_, db, _, notifier) = ada(&apprise).await;
    check(&db, 14_200).await;
    assert_eq!(alerts::deliver(&db, &notifier).await.unwrap(), None);
    let refused = "SELECT COUNT(*) FROM alerts WHERE failed_at IS NOT NULL
        AND attempts = 1 AND last_error = 'refused'";
    assert_eq!(scalar(&db, refused).await, 1);
}
