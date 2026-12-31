//! The bounds on what a user can make the server ask the price source.

use axum::http::{StatusCode, header};
use serde_json::{Value, json};

use super::{ada, code, create, day, madeira};
use crate::testing::{body_json, holds_to_the_second, run, scalar, send, signed_in};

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
    run(
        &db,
        "INSERT INTO price_history (trip_id, user_id, checked_at, price_minor, currency)
        VALUES (1, 1, 0, 14200, 'EUR')",
    )
    .await;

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
        run(
            &db,
            "INSERT INTO trips (user_id, trip_type, origins, destinations, earliest_departure,
                latest_return, min_stay_days, max_stay_days, currency)
            SELECT user_id, trip_type, origins, destinations, earliest_departure,
                latest_return, min_stay_days, max_stay_days, currency
            FROM trips WHERE id = 1",
        )
        .await;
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
        run(&db, in_six_hours).await;
        let queued = send(&app, "POST", &check, &ada, Value::Null).await;
        assert_eq!(queued.status(), StatusCode::ACCEPTED);
    }
    run(&db, in_six_hours).await;
    let wait = holds_to_the_second(async || {
        run(
            &db,
            "UPDATE immediate_checks SET requested_at = unixepoch()",
        )
        .await;
        let used = send(&app, "POST", &check, &ada, Value::Null).await;
        used.headers()[header::RETRY_AFTER] == "3600"
    });
    assert!(wait.await, "an hour after the first of them");
    let used = send(&app, "POST", &check, &ada, Value::Null).await;
    assert_eq!(
        code(used, StatusCode::TOO_MANY_REQUESTS).await,
        "hourly_checks_used"
    );

    // A new search beyond them is saved, and waits for its schedule.
    let shorter = send(&app, "PATCH", &trip, &ada, json!({ "maxStayDays": 6 })).await;
    assert_eq!(body_json(shorter).await["trip"]["status"], "pending");
    let wait = scalar(&db, "SELECT next_check_at - unixepoch() FROM trips").await;
    assert!(wait > 21_000, "{wait}");

    // A failing trip waits for its retry, whatever is left.
    run(
        &db,
        "UPDATE trips SET last_checked_at = unixepoch() - 7200, last_error = 'unreachable',
            failures = 3, next_check_at = unixepoch() + 1800",
    )
    .await;
    let failing = send(&app, "POST", &check, &ada, Value::Null).await;
    assert_eq!(
        code(failing, StatusCode::TOO_MANY_REQUESTS).await,
        "retry_scheduled"
    );
}
