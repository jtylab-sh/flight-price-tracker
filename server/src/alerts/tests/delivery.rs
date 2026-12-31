//! Delivery when addresses are slow, messages old, or alerts replaced
//! while one is on its way.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use sqlx::SqlitePool;
use tokio::{
    net::TcpListener,
    sync::watch,
    task::JoinHandle,
    time::{sleep, timeout},
};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_string_contains, method},
};

use super::{SETTINGS, ada, deliver, pending_alert};
use crate::{
    alerts::{self, Notifier},
    state::AppState,
    testing::{SECRET_URL, apprise, body_json, notifier, run, scalar, send, signed_in},
};

/// An Apprise that takes every message, the ones for `mailto://` after
/// `delay`.
async fn slow_mail(delay: Duration) -> MockServer {
    let apprise = MockServer::start().await;
    let late = ResponseTemplate::new(200).set_delay(delay);
    let mail = Mock::given(body_string_contains("mailto://"));
    mail.respond_with(late).mount(&apprise).await;
    let others = Mock::given(method("POST")).respond_with(ResponseTemplate::new(200));
    others.mount(&apprise).await;
    apprise
}

#[tokio::test]
async fn slow_urls_hold_up_neither_another_url_nor_another_account() {
    // Longer than a call may take.
    let apprise = slow_mail(Duration::from_secs(5)).await;
    let (app, db, ada) = ada(Some(&apprise)).await;
    let bob = signed_in(&app, &db, "bob").await;
    let slow = ["mailto://a.invalid", "mailto://b.invalid", SECRET_URL];
    send(&app, "PUT", SETTINGS, &ada, json!({ "urls": slow })).await;
    let bobs = json!({ "urls": ["ntfy://ntfy.sh/bob"] });
    send(&app, "PUT", SETTINGS, &bob, bobs).await;
    // Two alerts each, Ada's due first.
    for _ in 0..4 {
        pending_alert(&db).await;
    }
    let to_bob = "UPDATE alerts SET user_id = 2, next_attempt_at = 1 WHERE id > 2";
    run(&db, to_bob).await;

    let started = Instant::now();
    deliver(&db, &notifier(&apprise)).await.unwrap();
    // One call's timeout (2 seconds here), not one per URL or alert.
    let took = started.elapsed();
    assert!(took < Duration::from_secs(4), "{took:?}");
    let sent = "SELECT COUNT(*) FROM alerts WHERE user_id = 2 AND sent_at IS NOT NULL";
    assert_eq!(scalar(&db, sent).await, 2);
    // Ada's good URL has her first alert; her second waits for the next
    // round, so Bob's next one does not wait for it.
    let tried = "SELECT attempts FROM alerts WHERE user_id = 1 ORDER BY id";
    let tried: Vec<i64> = sqlx::query_scalar(tried).fetch_all(&db).await.unwrap();
    assert_eq!(tried, [1, 0]);
    let requests = apprise.received_requests().await.unwrap();
    let good = |call: &&wiremock::Request| {
        String::from_utf8_lossy(&call.body).contains("fpt-secret-topic")
    };
    assert_eq!(requests.iter().filter(good).count(), 1);
}

/// Starts the sender, as the server does.
fn sender(db: &SqlitePool, apprise: &MockServer) -> (watch::Sender<bool>, JoinHandle<()>) {
    let (stop, stopped) = watch::channel(false);
    let state = AppState::new(db.clone(), None);
    let sender = alerts::spawn(Arc::new(notifier(apprise)), &state, stopped);
    (stop, sender)
}

/// Waits until `sql` counts `expected`, `within` at most.
async fn reaches(db: &SqlitePool, sql: &'static str, expected: i64, within: Duration) {
    let reached = async {
        while scalar(db, sql).await < expected {
            sleep(Duration::from_millis(50)).await;
        }
    };
    timeout(within, reached).await.unwrap();
}

#[tokio::test]
async fn the_sender_wakes_by_itself_and_stops_with_the_server() {
    let apprise = apprise(200).await;
    let (app, db, ada) = ada(Some(&apprise)).await;
    send(&app, "PUT", SETTINGS, &ada, json!({ "urls": [SECRET_URL] })).await;
    // A failed alert, tried again in a second.
    pending_alert(&db).await;
    let later = "UPDATE alerts SET next_attempt_at = unixepoch() + 1";
    run(&db, later).await;

    let (stop, sender) = sender(&db, &apprise);
    let sent = "SELECT COUNT(sent_at) FROM alerts";
    reaches(&db, sent, 1, Duration::from_secs(10)).await;
    stop.send(true).unwrap();
    let ended = timeout(Duration::from_secs(10), sender).await;
    ended.unwrap().unwrap();
}

#[tokio::test]
async fn slow_alerts_and_summaries_do_not_wait_for_each_other() {
    let apprise = slow_mail(Duration::from_secs(5)).await;
    let (app, db, ada) = ada(Some(&apprise)).await;
    let bob = signed_in(&app, &db, "bob").await;
    for (cookie, url) in [(&ada, "mailto://a.invalid"), (&bob, SECRET_URL)] {
        send(&app, "PUT", SETTINGS, cookie, json!({ "urls": [url] })).await;
    }
    // An alert and a summary each, Ada's due first and slow.
    pending_alert(&db).await;
    pending_alert(&db).await;
    for sql in [
        "UPDATE alerts SET user_id = 2, next_attempt_at = 1 WHERE id = 2",
        "INSERT INTO digests (user_id, due_at, title, body, created_at, next_attempt_at)
        SELECT id, 0, 'Your trips', 'Madeira', unixepoch(), id FROM users",
    ] {
        run(&db, sql).await;
    }

    let (_stop, _sender) = sender(&db, &apprise);
    let bobs = "SELECT (SELECT COUNT(sent_at) FROM alerts WHERE user_id = 2)
        + (SELECT COUNT(sent_at) FROM digests WHERE user_id = 2)";
    // Before Ada's calls time out (2 seconds here).
    reaches(&db, bobs, 2, Duration::from_millis(1500)).await;
}

#[tokio::test]
async fn an_alert_a_day_old_is_given_up_without_sending_it() {
    let apprise = apprise(200).await;
    let (app, db, ada) = ada(Some(&apprise)).await;
    send(&app, "PUT", SETTINGS, &ada, json!({ "urls": [SECRET_URL] })).await;
    // Recorded, then the server was off for a day (and 30 seconds, as the
    // clock may step back).
    pending_alert(&db).await;
    let old = "UPDATE alerts SET created_at = created_at - 86430";
    run(&db, old).await;

    assert_eq!(deliver(&db, &notifier(&apprise)).await.unwrap(), None);
    assert!(apprise.received_requests().await.unwrap().is_empty());
    let read = send(&app, "GET", SETTINGS, &ada, Value::Null).await;
    assert_eq!(body_json(read).await["lastFailure"]["error"], "failed");
}

/// The checker replaces a trip's alert while the sender delivers it: a
/// reused id would mark the new one as sent.
#[tokio::test]
async fn a_delivery_under_way_leaves_the_alert_that_replaced_its_own() {
    let apprise = slow_mail(Duration::from_millis(500)).await;
    let (app, db, ada) = ada(Some(&apprise)).await;
    let urls = json!({ "urls": ["mailto://a.invalid"] });
    send(&app, "PUT", SETTINGS, &ada, urls).await;
    pending_alert(&db).await;

    let replaced = async {
        let called = async {
            while apprise.received_requests().await.unwrap().is_empty() {
                sleep(Duration::from_millis(5)).await;
            }
        };
        let called = timeout(Duration::from_secs(10), called).await;
        called.expect("the delivery never called Apprise");
        let gone = "DELETE FROM alerts";
        run(&db, gone).await;
        pending_alert(&db).await;
    };
    let notifier = notifier(&apprise);
    let (delivered, ()) = tokio::join!(deliver(&db, &notifier), replaced);
    delivered.unwrap();
    assert_eq!(apprise.received_requests().await.unwrap().len(), 1);
    let waiting = "SELECT COUNT(*) FROM alerts WHERE sent_at IS NULL AND attempts = 0";
    assert_eq!(scalar(&db, waiting).await, 1);
}

#[tokio::test]
async fn a_delivery_the_server_was_killed_in_is_sent_again() {
    let working = apprise(200).await;
    let (app, db, ada) = ada(Some(&working)).await;
    send(&app, "PUT", SETTINGS, &ada, json!({ "urls": [SECRET_URL] })).await;
    pending_alert(&db).await;

    // An Apprise that takes the call and never answers it.
    let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", silent.local_addr().unwrap());
    let silent_notifier = Notifier::new(&address.parse().unwrap(), None).unwrap();
    // The delivery ends where it is, waiting for the answer.
    tokio::select! {
        biased;
        call = silent.accept() => drop(call.unwrap()),
        _ = deliver(&db, &silent_notifier) => panic!("nobody answered"),
    }

    deliver(&db, &notifier(&working)).await.unwrap();
    assert_eq!(working.received_requests().await.unwrap().len(), 1);
    let sent = "SELECT COUNT(*) FROM alerts WHERE sent_at IS NOT NULL AND attempts = 1";
    assert_eq!(scalar(&db, sent).await, 1);
}
