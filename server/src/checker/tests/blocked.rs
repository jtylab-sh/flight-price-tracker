//! A new list of blocked airlines, or a safety list turned on or off,
//! restarts the owner's trips without a word.

use axum::http::StatusCode;
use serde_json::{Value, json};
use wiremock::MockServer;

use super::{
    new_lows::{ada, check, recorded},
    scalar,
};
use crate::{
    checker::save,
    dates,
    testing::{body_json, send},
};

const BLOCKED: &str = "/api/me/blocked-airlines";

#[tokio::test]
async fn new_blocked_airlines_restart_trips_quietly() {
    let apprise = MockServer::start().await;
    let (app, db, ada, _) = ada(&apprise).await;
    check(&db, 14_200).await;
    assert_eq!(recorded(&db).await.len(), 1, "tracking started");

    let used = "SELECT COUNT(*) FROM immediate_checks";
    let used_before = scalar(&db, used).await;
    sqlx::query("UPDATE trips SET next_check_at = unixepoch() + 21600")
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
    // go, and so does the undelivered alert. The clock may step back, so any
    // time within the hour is at once.
    let due = "SELECT next_check_at < unixepoch() + 3600 FROM trips";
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

#[tokio::test]
async fn a_safety_list_restarts_trips_when_what_is_left_out_changes() {
    let apprise = MockServer::start().await;
    let (app, db, ada, _) = ada(&apprise).await;
    check(&db, 14_200).await;
    let revision = || scalar(&db, "SELECT search_revision FROM trips");
    // An account made in the database, with no list on.
    let before = body_json(send(&app, "GET", BLOCKED, &ada, Value::Null).await).await;
    let eu = &before["safetyLists"][0];
    assert_eq!(
        (eu["id"].as_str(), eu["on"].as_bool()),
        (Some("eu"), Some(false))
    );
    assert!(eu["airlines"].as_u64().unwrap() > 10);

    let on = json!({ "safetyLists": ["eu"] });
    let saved = body_json(send(&app, "PUT", BLOCKED, &ada, on).await).await;
    assert_eq!(saved["safetyLists"][0]["on"], true);
    assert_eq!(revision().await, 1);
    let trip = save::next_due(&db).await.unwrap().unwrap();
    let left_out = trip.query(dates::today()).filters.blocked_airlines;
    assert!(left_out.contains(&"SU".to_owned()) && !left_out.contains(&"FR".to_owned()));
    // Its first price says nothing.
    check(&db, 15_000).await;
    assert!(recorded(&db).await.is_empty());

    // Blocking an airline the list has already left out changes nothing;
    // the lists, not in the body, stay on.
    let own = json!({ "airlines": ["SU"] });
    let saved = body_json(send(&app, "PUT", BLOCKED, &ada, own).await).await;
    assert_eq!(saved["safetyLists"][0]["on"], true);
    assert_eq!(revision().await, 1);
    // Off again: the other listed airlines come back, a new search.
    let off = json!({ "airlines": ["SU"], "safetyLists": [] });
    send(&app, "PUT", BLOCKED, &ada, off).await;
    assert_eq!(revision().await, 2);

    let unknown = json!({ "safetyLists": ["moon"] });
    let refused = send(&app, "PUT", BLOCKED, &ada, unknown).await;
    assert!(refused.status().is_client_error());
    assert_eq!(revision().await, 2);
}
