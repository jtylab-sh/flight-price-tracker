//! A new list of blocked airlines restarts the owner's trips without a word.

use axum::http::StatusCode;
use serde_json::json;
use wiremock::MockServer;

use super::{
    new_lows::{ada, check, recorded},
    scalar,
};
use crate::testing::{body_json, send};

const BLOCKED: &str = "/api/me/blocked-airlines";

#[tokio::test]
async fn new_blocked_airlines_restart_trips_quietly() {
    let apprise = MockServer::start().await;
    let (app, db, ada, _) = ada(&apprise).await;
    check(&db, 14_200).await;
    assert_eq!(recorded(&db).await.len(), 1, "tracking started");

    let used = "SELECT COUNT(*) FROM immediate_checks";
    let used_before = scalar(&db, used).await;
    sqlx::query("UPDATE trips SET next_check_at = unixepoch() + 3600")
        .execute(&db)
        .await
        .unwrap();
    let blocked = json!({ "airlines": ["w4", "FR", "FR"] });
    let saved = send(&app, "PUT", BLOCKED, &ada, blocked).await;
    assert_eq!(saved.status(), StatusCode::OK);
    let airlines = json!([
        { "code": "FR", "name": "Ryanair" },
        { "code": "W4", "name": "Wizz Air Malta" },
    ]);
    assert_eq!(body_json(saved).await["airlines"], airlines);
    // A new search, due at once without an immediate check: the prices
    // go, and so does the undelivered alert.
    let due = "SELECT next_check_at <= unixepoch() FROM trips";
    assert_eq!(scalar(&db, due).await, 1);
    assert_eq!(scalar(&db, used).await, used_before);
    assert_eq!(scalar(&db, "SELECT search_revision FROM trips").await, 1);
    assert_eq!(scalar(&db, "SELECT COUNT(*) FROM trip_options").await, 0);
    assert!(recorded(&db).await.is_empty());
    // Its first price says nothing; a lower one alerts as ever.
    check(&db, 15_000).await;
    assert!(recorded(&db).await.is_empty());
    check(&db, 13_000).await;
    let new_low = ("new_low".to_owned(), 13_000, Some(15_000));
    assert_eq!(recorded(&db).await, [new_low]);

    // The same list in another order changes nothing.
    let same = json!({ "airlines": ["W4", "FR"] });
    send(&app, "PUT", BLOCKED, &ada, same).await;
    assert_eq!(scalar(&db, "SELECT search_revision FROM trips").await, 1);
}
