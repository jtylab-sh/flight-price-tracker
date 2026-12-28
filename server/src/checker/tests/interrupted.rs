//! Checks that something cuts short, a trip's last day, and what the next
//! check makes of it.

use std::{
    future::pending,
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use axum::http::StatusCode;
use serde_json::json;
use tokio::sync::Notify;
use wiremock::MockServer;

use super::{
    checker_at, day,
    meanwhile::{check, source},
    new_lows::{ada, recorded},
    quote, scalar,
};
use crate::{
    checker::Checker,
    dates,
    providers::{Engine, Source, testing::Fake},
    state::AppState,
    testing::{TempDb, notifier, send},
};

#[tokio::test]
async fn a_trip_paused_during_its_check_keeps_the_price_without_an_alert() {
    let apprise = MockServer::start().await;
    let (app, db, cookie, first) = ada(&apprise).await;
    let (web, ada) = (app.clone(), cookie.clone());
    let pause = async move {
        let paused = json!({ "paused": true });
        let answer = send(&web, "PATCH", "/api/trips/1", &ada, paused).await;
        assert_eq!(answer.status(), StatusCode::OK);
    };
    check(&db, first, source(true), pause).await;
    // The search may have been paid for: its price is there once resumed.
    let price = "SELECT lowest_price FROM trips WHERE last_checked_at IS NOT NULL";
    assert_eq!(scalar(&db, price).await, 14_200);
    assert_eq!(scalar(&db, "SELECT COUNT(*) FROM trip_options").await, 1);
    assert!(recorded(&db).await.is_empty());

    let resumed = json!({ "paused": false });
    let response = send(&app, "PATCH", "/api/trips/1", &cookie, resumed).await;
    assert_eq!(response.status(), StatusCode::OK);
    // A lower price is news again.
    let found = vec![quote(31, 37, 12_000, dates::now())];
    let lower = Fake::answering(Source::Travelpayouts, found);
    check(&db, notifier(&apprise), lower, async {}).await;
    let new_low = [("new_low".to_owned(), 12_000, Some(14_200))];
    assert_eq!(recorded(&db).await, new_low);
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

    // Due at once, not an interval of six hours later. The clock may step
    // between the edit and here, so any time within the hour is at once.
    let wait = scalar(&db, "SELECT next_check_at - unixepoch() FROM trips").await;
    assert!(wait < 3600, "{wait}");
    // Only the five days are its price now.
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
    let never_answers = source(true).after(async move {
        reached.notify_one();
        pending().await
    });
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
