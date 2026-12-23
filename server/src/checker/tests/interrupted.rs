//! Checks that something cuts short, a trip's last day, and what the next
//! check makes of it.

use std::{
    future::pending,
    sync::{Arc, Mutex, atomic::Ordering},
    time::Duration,
};

use axum::http::StatusCode;
use serde_json::json;
use tokio::sync::Notify;
use wiremock::MockServer;

use super::{
    checker_at, day,
    meanwhile::{Slow, check, source},
    new_lows::{ada, recorded},
    quote, scalar,
};
use crate::{
    checker::Checker,
    dates, mcp,
    providers::{Engine, Source, testing::Fake},
    state::AppState,
    testing::{TempDb, new_key, notifier, send, send_with_key},
};

#[tokio::test]
async fn a_trip_paused_during_its_check_saves_and_sends_nothing() {
    for way in ["session", "key", "agent"] {
        let apprise = MockServer::start().await;
        let (app, db, cookie, first) = ada(&apprise).await;
        let key = new_key(&app, &cookie, "change").await;
        let (web, ada) = (app.clone(), cookie.clone());
        let pause = async move {
            let paused = json!({ "paused": true });
            let path = "/api/trips/1";
            let status = match way {
                "session" => send(&web, "PATCH", path, &ada, paused).await.status(),
                "key" => send_with_key(&web, "PATCH", path, &key, paused)
                    .await
                    .status(),
                _ => {
                    let arguments = json!({ "tripId": 1, "changes": paused });
                    mcp::tests::call(&web, &key, "change_trip", arguments).await;
                    StatusCode::OK
                }
            };
            assert_eq!(status, StatusCode::OK, "{way}");
        };
        check(&db, first, source(true), pause).await;
        assert!(recorded(&db).await.is_empty(), "{way}");
        for nothing in [
            "SELECT COUNT(*) FROM trip_options",
            "SELECT COUNT(*) FROM price_history",
            "SELECT COUNT(*) FROM trips WHERE last_checked_at IS NOT NULL",
        ] {
            assert_eq!(scalar(&db, nothing).await, 0, "{way}: {nothing}");
        }

        // Resumed, the price is news again.
        let resumed = json!({ "paused": false });
        let response = send(&app, "PATCH", "/api/trips/1", &cookie, resumed).await;
        assert_eq!(response.status(), StatusCode::OK);
        check(&db, notifier(&apprise), source(true), async {}).await;
        let first_price = [("first_price".to_owned(), 14_200, None)];
        assert_eq!(recorded(&db).await, first_price, "{way}");
    }
}

#[tokio::test]
async fn a_search_changed_during_its_check_is_asked_again_at_once() {
    let apprise = MockServer::start().await;
    let (app, db, ada, first) = ada(&apprise).await;
    let now = dates::now();
    // Six days at 142, five at 162.
    let both = || {
        let found = vec![quote(31, 37, 14_200, now), quote(32, 37, 16_200, now)];
        Fake::answering(Source::Travelpayouts, found)
    };
    let shorter = async move {
        let changes = json!({ "maxStayDays": 5 });
        let changed = send(&app, "PATCH", "/api/trips/1", &ada, changes).await;
        assert_eq!(changed.status(), StatusCode::OK);
    };
    check(&db, first, both(), shorter).await;
    assert_eq!(scalar(&db, "SELECT COUNT(*) FROM trip_options").await, 0);

    // Due at once, and only the five days are its price now.
    check(&db, notifier(&apprise), both(), async {}).await;
    let price = "SELECT lowest_price FROM trips";
    assert_eq!(scalar(&db, price).await, 16_200);
    let first_price = [("first_price".to_owned(), 16_200, None)];
    assert_eq!(recorded(&db).await, first_price);
}

#[tokio::test]
async fn a_check_the_server_was_killed_in_runs_again() {
    let file = TempDb::new("killed-check");
    let asked = Arc::new(Notify::new());
    let reached = Arc::clone(&asked);
    let never_answers = Slow {
        fake: source(true),
        meanwhile: Mutex::new(Some(Box::pin(async move {
            reached.notify_one();
            pending().await
        }))),
    };
    let (mut checker, db) = checker_at(&file.url(), Box::new(never_answers)).await;
    // The check ends where it is, waiting for its source.
    tokio::select! {
        _ = checker.step() => panic!("the source never answers"),
        () = asked.notified() => {}
    }
    drop(checker);
    let unchecked = "SELECT COUNT(*) FROM trips WHERE last_checked_at IS NULL AND failures = 0
        AND next_check_at <= unixepoch()";
    assert_eq!(scalar(&db, unchecked).await, 1);

    let state = AppState::new(db.clone(), None);
    let engine = Engine::new(vec![Box::new(source(true))], db.clone());
    let mut next = Checker::new(engine, &state);
    assert_eq!(next.step().await, Duration::ZERO);
    assert_eq!(scalar(&db, "SELECT lowest_price FROM trips").await, 14_200);
}

#[tokio::test]
async fn a_trip_that_can_only_leave_today_is_still_checked() {
    let today = quote(0, 5, 14_200, dates::now());
    let fake = Fake::answering(Source::Travelpayouts, vec![today]);
    let calls = Arc::clone(&fake.calls);
    let (mut checker, db) = checker_at("sqlite::memory:", Box::new(fake)).await;
    // Back in five days at the latest: a stay of five leaves today.
    sqlx::query("UPDATE trips SET earliest_departure = ?1, latest_return = ?2")
        .bind(day(-10))
        .bind(day(5))
        .execute(&db)
        .await
        .unwrap();
    checker.step().await;
    if dates::today() != day(0) {
        return; // Midnight passed: the trip is over.
    }
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    assert_eq!(scalar(&db, "SELECT lowest_price FROM trips").await, 14_200);
}
