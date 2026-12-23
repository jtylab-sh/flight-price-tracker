mod at_once;
mod filters;
mod limits;
mod notify;
mod repeats;
mod sources;
mod types;

use std::path::Path;

use axum::{
    Router,
    body::Body,
    http::{StatusCode, header},
    response::Response,
};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tower::ServiceExt;

use super::TripSettings;
use crate::{
    airports, dates, db,
    http::app,
    state::AppState,
    testing::{body_json, request, send, signed_in},
};

/// The app, with or without a price source, and Ada signed in.
async fn ada(price_source: bool) -> (Router, SqlitePool, String) {
    ada_at("sqlite::memory:", price_source).await
}

/// The same with the database at `url`.
async fn ada_at(url: &str, price_source: bool) -> (Router, SqlitePool, String) {
    airports::init().unwrap();
    let db = db::connect(url).await.unwrap();
    let settings = TripSettings {
        price_source,
        open_jaw_source: price_source,
        ..TripSettings::default()
    };
    let state = AppState::new(db.clone(), None).with_trips(settings);
    let app = app(state, Path::new("missing"));
    let cookie = signed_in(&app, &db, "ada").await;
    (app, db, cookie)
}

fn day(days: i64) -> String {
    dates::add_days(dates::today(), days).unwrap().to_string()
}

/// The problem's `code`, once the status is right.
async fn code(response: Response, status: StatusCode) -> Value {
    assert_eq!(response.status(), status);
    body_json(response).await["code"].clone()
}

/// Milan to Madeira, a month from now.
fn madeira() -> Value {
    json!({
        "name": "Madeira",
        "origins": ["mxp", "LIN", "BGY"],
        "destinations": ["FNC"],
        "earliestDeparture": day(30),
        "latestReturn": day(45),
        "minStayDays": 5,
        "maxStayDays": 7,
    })
}

/// Adds the trip; its path.
async fn create(app: &Router, cookie: &str, trip: Value) -> String {
    let response = send(app, "POST", "/api/trips", cookie, trip).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let detail = body_json(response).await;
    format!("/api/trips/{}", detail["trip"]["id"])
}

#[tokio::test]
async fn another_users_trip_does_not_exist_for_them() {
    let (app, db, ada) = ada(false).await;
    let bob = signed_in(&app, &db, "bob").await;
    let path = create(&app, &ada, madeira()).await;

    let paths = [
        ("GET", path.clone()),
        ("PATCH", path.clone()),
        ("DELETE", path.clone()),
        ("POST", format!("{path}/check")),
    ];
    for (method, path) in paths {
        let response = send(&app, method, &path, &bob, json!({})).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{method} {path}");
    }
    let bobs = send(&app, "GET", "/api/trips", &bob, Value::Null).await;
    assert_eq!(body_json(bobs).await, json!([]));

    let trip = body_json(send(&app, "GET", &path, &ada, Value::Null).await).await;
    assert_eq!(trip["trip"]["origins"], json!(["MXP", "LIN", "BGY"]));
    assert_eq!(trip["trip"]["status"], "no_source", "no price source");
    assert_eq!(trip["trip"]["currency"], "EUR");
    assert_eq!(trip["trip"]["nextCheckAt"], Value::Null);
}

#[tokio::test]
async fn bad_trips_are_refused_with_every_broken_rule() {
    let (app, _, ada) = ada(false).await;
    let mut trip = madeira();
    trip["origins"] = json!(["XXX"]);
    trip["earliestDeparture"] = json!(day(400));
    trip["latestReturn"] = json!(day(410));

    let response = send(&app, "POST", "/api/trips", &ada, trip).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem = body_json(response).await;
    let errors = json!([
        { "field": "origins", "code": "unknown_airport" },
        { "field": "earliestDeparture", "code": "too_far_ahead" },
    ]);
    assert_eq!(problem["errors"], errors);
    let detail = problem["detail"].as_str().unwrap();
    assert!(
        detail.contains("unknown airport") && detail.contains("365"),
        "{detail}"
    );

    let mut over = madeira();
    over["earliestDeparture"] = json!(day(-30));
    over["latestReturn"] = json!(day(-10));
    let response = send(&app, "POST", "/api/trips", &ada, over).await;
    let problem = body_json(response).await;
    assert_eq!(problem["errors"][0]["code"], "in_the_past");

    let mut typo = madeira();
    typo["origin"] = json!(["MXP"]);
    let response = send(&app, "POST", "/api/trips", &ada, typo).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn reads_answer_304_until_something_changes() {
    let (app, _, ada) = ada(true).await;
    let trip = create(&app, &ada, madeira()).await;
    let read = |path: &str, etag: &str| {
        let request = request("GET", path, &ada)
            .header(header::IF_NONE_MATCH, etag)
            .body(Body::empty())
            .unwrap();
        app.clone().oneshot(request)
    };

    for path in ["/api/trips", trip.as_str()] {
        let first = send(&app, "GET", path, &ada, Value::Null).await;
        let etag = first.headers()[header::ETAG].to_str().unwrap().to_owned();
        let same = read(path, &etag).await.unwrap();
        assert_eq!(same.status(), StatusCode::NOT_MODIFIED, "{path}");
        let renamed = json!({ "name": format!("{path} renamed") });
        send(&app, "PATCH", &trip, &ada, renamed).await;
        let changed = read(path, &etag).await.unwrap();
        assert_eq!(changed.status(), StatusCode::OK, "{path}");
    }
}

#[tokio::test]
async fn check_now_needs_a_price_source() {
    let (app, _, ada) = ada(false).await;
    let trip = create(&app, &ada, madeira()).await;
    let check = send(&app, "POST", &format!("{trip}/check"), &ada, Value::Null).await;
    assert_eq!(code(check, StatusCode::CONFLICT).await, "no_price_source");
}

#[tokio::test]
async fn check_now_waits_an_hour_after_a_check_and_skips_paused_trips() {
    let (app, db, ada) = ada(true).await;
    let trip = create(&app, &ada, madeira()).await;
    let check = format!("{trip}/check");
    let queued = send(&app, "POST", &check, &ada, Value::Null).await;
    assert_eq!(queued.status(), StatusCode::ACCEPTED);

    sqlx::query("UPDATE trips SET last_checked_at = unixepoch() - 60")
        .execute(&db)
        .await
        .unwrap();
    let early = send(&app, "POST", &check, &ada, Value::Null).await;
    let retry_after = early.headers()[header::RETRY_AFTER].to_str().unwrap();
    let retry_after: u32 = retry_after.parse().unwrap();
    assert!((3530..=3540).contains(&retry_after), "{retry_after}");
    assert_eq!(
        code(early, StatusCode::TOO_MANY_REQUESTS).await,
        "checked_recently"
    );

    send(&app, "PATCH", &trip, &ada, json!({ "paused": true })).await;
    let paused = send(&app, "POST", &check, &ada, Value::Null).await;
    assert_eq!(code(paused, StatusCode::CONFLICT).await, "trip_paused");
}

#[tokio::test]
async fn a_new_search_starts_the_prices_over() {
    let (app, db, ada) = ada(true).await;
    let trip = create(&app, &ada, madeira()).await;
    sqlx::query(
        "INSERT INTO trip_options (trip_id, user_id, origin, destination, departure_date,
            return_date, return_origin, return_destination, price_minor, currency, source,
            observed_at, expires_at)
        VALUES (1, 1, 'MXP', 'FNC', ?1, ?2, 'FNC', 'MXP', 14200, 'EUR', 'travelpayouts', 0,
            0)",
    )
    .bind(day(31))
    .bind(day(36))
    .execute(&db)
    .await
    .unwrap();
    for sql in [
        "INSERT INTO price_history (trip_id, user_id, checked_at, price_minor, currency)
        VALUES (1, 1, 0, 14200, 'EUR')",
        "UPDATE trips SET last_checked_at = 0",
    ] {
        sqlx::query(sql).execute(&db).await.unwrap();
    }

    // The same airports in another order are the same search.
    let settings = json!({
        "name": null,
        "checkIntervalMinutes": 60,
        "origins": ["BGY", "MXP", "LIN"],
    });
    let kept = body_json(send(&app, "PATCH", &trip, &ada, settings).await).await;
    assert_eq!(kept["trip"]["name"], Value::Null);
    assert_eq!(kept["trip"]["checkIntervalMinutes"], 60);
    assert_eq!(kept["trip"]["status"], "ok");
    assert_eq!(
        kept["trip"]["best"]["price"],
        json!({ "amount": 14200, "currency": "EUR" })
    );
    assert_eq!(kept["history"].as_array().unwrap().len(), 1);

    let shorter = json!({ "maxStayDays": 6 });
    let reset = body_json(send(&app, "PATCH", &trip, &ada, shorter).await).await;
    assert_eq!(reset["trip"]["status"], "pending");
    assert_eq!(reset["trip"]["best"], Value::Null);
    assert_eq!(
        (reset["cheapest"].clone(), reset["history"].clone()),
        (json!([]), json!([]))
    );
}
