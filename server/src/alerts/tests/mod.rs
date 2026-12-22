mod digest;
mod digest_api;
mod messages;
mod money;

use std::{
    cell::RefCell,
    io,
    path::Path,
    sync::{Arc, Mutex, Once},
};

use axum::{
    Router,
    http::{StatusCode, header},
    response::Response,
};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tracing_subscriber::EnvFilter;
use wiremock::MockServer;

use super::{deliver, urls};
use crate::{
    db,
    http::app,
    state::AppState,
    testing::{SECRET_URL, apprise, body_json, notifier, send, signed_in},
};

/// The part of `SECRET_URL` that is the secret.
const SECRET: &str = "fpt-secret-topic";
const SETTINGS: &str = "/api/me/notifications";
const TEST: &str = "/api/me/notifications/test";

/// The app, with alerts through `apprise` when given, and Ada signed in.
async fn ada(apprise: Option<&MockServer>) -> (Router, SqlitePool, String) {
    let db = db::connect("sqlite::memory:").await.unwrap();
    let mut state = AppState::new(db.clone(), None);
    if let Some(apprise) = apprise {
        state = state.with_notifier(notifier(apprise));
    }
    let app = app(state, Path::new("missing"));
    let cookie = signed_in(&app, &db, "ada").await;
    (app, db, cookie)
}

/// The answer's JSON, after checking its status; it never holds the secret.
async fn answer(response: Response, status: StatusCode) -> Value {
    assert_eq!(response.status(), status);
    let body = body_json(response).await;
    assert!(!body.to_string().contains(SECRET), "{body}");
    body
}

#[tokio::test]
async fn urls_are_write_only_and_shown_masked() {
    let apprise = apprise(200).await;
    let (app, _, ada) = ada(Some(&apprise)).await;
    let none = json!({
        "alertsAvailable": true,
        "urlsSet": false,
        "newLowAlerts": true,
        "weeklyDigest": true,
        "maskedUrls": [],
        "lastFailure": null,
    });
    let read = send(&app, "GET", SETTINGS, &ada, Value::Null).await;
    assert_eq!(answer(read, StatusCode::OK).await, none);

    let urls = json!({ "urls": [SECRET_URL, " tgram://123456/789 "] });
    let saved = send(&app, "PUT", SETTINGS, &ada, urls).await;
    let masked = json!({
        "alertsAvailable": true,
        "urlsSet": true,
        "newLowAlerts": true,
        "weeklyDigest": true,
        "maskedUrls": [urls::mask(SECRET_URL), urls::mask("tgram://123456/789")],
        "lastFailure": null,
    });
    assert_eq!(answer(saved, StatusCode::OK).await, masked);
    let read = send(&app, "GET", SETTINGS, &ada, Value::Null).await;
    assert_eq!(answer(read, StatusCode::OK).await, masked);

    let webhook = json!({ "urls": [format!("json://example.com/{SECRET}")] });
    let refused = send(&app, "PUT", SETTINGS, &ada, webhook).await;
    let refused = answer(refused, StatusCode::UNPROCESSABLE_ENTITY).await;
    let rule = json!([{ "field": "urls", "code": "scheme_not_allowed" }]);
    assert_eq!(refused["errors"], rule);
    let typo = json!({ "url": [SECRET_URL] });
    let typo = send(&app, "PUT", SETTINGS, &ada, typo).await;
    assert_eq!(typo.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let cleared = send(&app, "PUT", SETTINGS, &ada, json!({ "urls": [] })).await;
    assert_eq!(answer(cleared, StatusCode::OK).await, none);
}

#[tokio::test]
async fn a_test_message_goes_out_at_most_every_thirty_seconds() {
    let apprise = apprise(200).await;
    let (app, _, ada) = ada(Some(&apprise)).await;
    let early = send(&app, "POST", TEST, &ada, Value::Null).await;
    let early = answer(early, StatusCode::CONFLICT).await;
    assert_eq!(early["code"], "no_notification_urls");

    send(&app, "PUT", SETTINGS, &ada, json!({ "urls": [SECRET_URL] })).await;
    let sent = send(&app, "POST", TEST, &ada, Value::Null).await;
    let delivered = json!({ "delivered": true, "error": null });
    assert_eq!(answer(sent, StatusCode::OK).await, delivered);
    let requests = apprise.received_requests().await.unwrap();
    let message: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(message["urls"], json!([SECRET_URL]));
    assert_eq!(message["title"], "Test notification");
    assert_eq!(message["type"], "info");
    assert_eq!(message["format"], "text");

    let again = send(&app, "POST", TEST, &ada, Value::Null).await;
    assert_eq!(again.headers()[header::RETRY_AFTER], "30");
    let again = answer(again, StatusCode::TOO_MANY_REQUESTS).await;
    assert_eq!(again["code"], "test_sent_recently");
}

#[tokio::test]
async fn without_apprise_alerts_are_off_but_urls_can_be_set() {
    let (app, _, ada) = ada(None).await;
    send(&app, "PUT", SETTINGS, &ada, json!({ "urls": [SECRET_URL] })).await;
    let read = send(&app, "GET", SETTINGS, &ada, Value::Null).await;
    let read = answer(read, StatusCode::OK).await;
    assert_eq!(read["alertsAvailable"], false);
    assert_eq!(read["urlsSet"], true);
    let test = send(&app, "POST", TEST, &ada, Value::Null).await;
    let test = answer(test, StatusCode::CONFLICT).await;
    assert_eq!(test["code"], "alerts_off");
}

#[tokio::test]
async fn new_urls_or_a_delivered_test_clear_the_last_failure() {
    let apprise = apprise(200).await;
    let (app, db, ada) = ada(Some(&apprise)).await;
    let failed = "UPDATE alerts SET failed_at = unixepoch(), last_error = 'failed'";
    for (method, path) in [("PUT", SETTINGS), ("POST", TEST)] {
        pending_alert(&db).await;
        sqlx::query(failed).execute(&db).await.unwrap();
        let read = send(&app, "GET", SETTINGS, &ada, Value::Null).await;
        let read = answer(read, StatusCode::OK).await;
        assert_eq!(read["lastFailure"]["error"], "failed");
        // The same URL twice is kept once, so the test goes out once.
        let twice = json!({ "urls": [SECRET_URL, format!(" {SECRET_URL}")] });
        send(&app, method, path, &ada, twice).await;
        let read = send(&app, "GET", SETTINGS, &ada, Value::Null).await;
        let read = answer(read, StatusCode::OK).await;
        assert_eq!(read["lastFailure"], Value::Null);
        assert_eq!(read["maskedUrls"], json!([urls::mask(SECRET_URL)]));
    }
    assert_eq!(apprise.received_requests().await.unwrap().len(), 1);
}

/// Everything the server logs on the capturing test's thread.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

thread_local! {
    static CAPTURE: RefCell<Option<Log>> = const { RefCell::new(None) };
}

/// Writes into this thread's `Log`, if it captures; elsewhere nowhere.
struct ThreadLog;

impl io::Write for ThreadLog {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        CAPTURE.with_borrow(|log| {
            if let Some(log) = log {
                log.0.lock().unwrap().extend_from_slice(bytes);
            }
        });
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Log {
    /// Captures this thread's log lines. A global subscriber, because a
    /// scoped one misses lines that tests on other threads met first.
    fn capture() -> Self {
        static GLOBAL: Once = Once::new();
        GLOBAL.call_once(|| {
            let subscriber = tracing_subscriber::fmt()
                .with_env_filter(EnvFilter::new("fpt=trace"))
                .with_ansi(false)
                .with_writer(|| ThreadLog)
                .finish();
            tracing::subscriber::set_global_default(subscriber).unwrap();
        });
        let log = Self::default();
        CAPTURE.set(Some(log.clone()));
        log
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

/// A trip and a first price alert for it, due now.
async fn pending_alert(db: &SqlitePool) {
    for sql in [
        "INSERT INTO trips (user_id, trip_type, origins, destinations, earliest_departure,
            latest_return, min_stay_days, max_stay_days, currency)
        VALUES (1, 'round_trip', 'MXP', 'FNC', '2027-01-20', '2027-02-05', 5, 7, 'EUR')",
        "INSERT INTO alerts (trip_id, user_id, kind, price_minor, currency, origin,
            destination, departure_date, return_date, created_at, next_attempt_at)
        VALUES (1, 1, 'first_price', 14200, 'EUR', 'MXP', 'FNC', '2027-01-23', '2027-01-30',
            unixepoch(), 0)",
    ] {
        sqlx::query(sql).execute(db).await.unwrap();
    }
}

#[tokio::test]
async fn urls_never_reach_the_log() {
    let log = Log::capture();
    let apprise = apprise(424).await;
    let (app, db, ada) = ada(Some(&apprise)).await;
    send(&app, "PUT", SETTINGS, &ada, json!({ "urls": [SECRET_URL] })).await;
    send(&app, "GET", SETTINGS, &ada, Value::Null).await;
    let bad = json!({ "urls": [format!("xml://{SECRET}")] });
    send(&app, "PUT", SETTINGS, &ada, bad).await;
    let test = send(&app, "POST", TEST, &ada, Value::Null).await;
    let failed = json!({ "delivered": false, "error": "failed" });
    assert_eq!(answer(test, StatusCode::OK).await, failed);
    pending_alert(&db).await;
    deliver(&db, &notifier(&apprise)).await.unwrap();

    let text = log.text();
    assert!(text.contains("notification urls saved"), "{text}");
    assert!(text.contains("alert not delivered, retrying"), "{text}");
    assert!(!text.contains(SECRET), "{text}");
}
