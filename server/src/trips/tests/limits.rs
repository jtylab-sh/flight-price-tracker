//! The bounds on what a user can make the server ask the price source.

use axum::http::{StatusCode, header};
use serde_json::{Value, json};

use super::{ada, code, create, day, madeira};
use crate::testing::{body_json, send, signed_in};

#[tokio::test]
async fn a_trip_that_is_over_cannot_be_resumed_or_checked() {
    let (app, db, ada) = ada(true).await;
    let trip = create(&app, &ada, madeira()).await;
    send(&app, "PATCH", &trip, &ada, json!({ "paused": true })).await;
    // The window passes while the trip is paused.
    sqlx::query("UPDATE trips SET earliest_departure = ?1, latest_return = ?2")
        .bind(day(-20))
        .bind(day(-1))
        .execute(&db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO price_history (trip_id, user_id, checked_at, price_minor, currency)
        VALUES (1, 1, 0, 14200, 'EUR')",
    )
    .execute(&db)
    .await
    .unwrap();

    let read = body_json(send(&app, "GET", &trip, &ada, Value::Null).await).await;
    assert_eq!(read["trip"]["status"], "over");
    assert_eq!(read["trip"]["nextCheckAt"], Value::Null);
    assert_eq!(read["history"].as_array().unwrap().len(), 1, "kept");
    let resume = send(&app, "PATCH", &trip, &ada, json!({ "paused": false })).await;
    assert_eq!(code(resume, StatusCode::CONFLICT).await, "trip_over");
    let check = send(&app, "POST", &format!("{trip}/check"), &ada, Value::Null).await;
    assert_eq!(code(check, StatusCode::CONFLICT).await, "trip_over");
    let renamed = send(&app, "PATCH", &trip, &ada, json!({ "name": "Done" })).await;
    assert_eq!(renamed.status(), StatusCode::OK);
}

#[tokio::test]
async fn an_account_has_at_most_50_trips() {
    let (app, db, ada) = ada(false).await;
    create(&app, &ada, madeira()).await;
    for _ in 1..50 {
        sqlx::query(
            "INSERT INTO trips (user_id, trip_type, origins, destinations, earliest_departure,
                latest_return, min_stay_days, max_stay_days, currency)
            SELECT user_id, trip_type, origins, destinations, earliest_departure,
                latest_return, min_stay_days, max_stay_days, currency
            FROM trips WHERE id = 1",
        )
        .execute(&db)
        .await
        .unwrap();
    }

    let response = send(&app, "POST", "/api/trips", &ada, madeira()).await;
    assert_eq!(code(response, StatusCode::CONFLICT).await, "too_many_trips");
    let bob = signed_in(&app, &db, "bob").await;
    create(&app, &bob, madeira()).await;
}

#[tokio::test]
async fn immediate_checks_are_limited_per_account_and_hour() {
    let (app, db, ada) = ada(true).await;
    // Adding the trip takes the first of ten.
    let trip = create(&app, &ada, madeira()).await;
    let check = format!("{trip}/check");
    // As if checked meanwhile: a trip that is due costs nothing.
    let in_six_hours = "UPDATE trips SET next_check_at = unixepoch() + 21600";
    for _ in 1..10 {
        sqlx::query(in_six_hours).execute(&db).await.unwrap();
        let queued = send(&app, "POST", &check, &ada, Value::Null).await;
        assert_eq!(queued.status(), StatusCode::ACCEPTED);
    }
    sqlx::query(in_six_hours).execute(&db).await.unwrap();
    let used = send(&app, "POST", &check, &ada, Value::Null).await;
    let retry_after = used.headers()[header::RETRY_AFTER].to_str().unwrap();
    let retry_after: u32 = retry_after.parse().unwrap();
    assert!((3590..=3600).contains(&retry_after), "{retry_after}");
    assert_eq!(
        code(used, StatusCode::TOO_MANY_REQUESTS).await,
        "hourly_checks_used"
    );

    // A new search beyond them is saved, and waits for its schedule.
    let shorter = send(&app, "PATCH", &trip, &ada, json!({ "maxStayDays": 6 })).await;
    assert_eq!(body_json(shorter).await["trip"]["status"], "pending");
    let wait: i64 = sqlx::query_scalar("SELECT next_check_at - unixepoch() FROM trips")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(wait > 21_000, "{wait}");

    // A failing trip waits for its retry, whatever is left.
    sqlx::query(
        "UPDATE trips SET last_checked_at = unixepoch() - 7200, last_error = 'unreachable',
            failures = 3, next_check_at = unixepoch() + 1800",
    )
    .execute(&db)
    .await
    .unwrap();
    let failing = send(&app, "POST", &check, &ada, Value::Null).await;
    assert_eq!(
        code(failing, StatusCode::TOO_MANY_REQUESTS).await,
        "retry_scheduled"
    );
}
