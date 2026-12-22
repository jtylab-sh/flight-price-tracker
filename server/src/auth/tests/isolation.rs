//! One account never reads or changes what is another's. The passkeys'
//! test is with the other passkey tests.

use axum::{Router, http::StatusCode};
use serde_json::{Value, json};

use super::with_admin;
use crate::{
    airports, dates,
    testing::{SECRET_URL, body_json, send, signed_in},
};

async fn get(app: &Router, path: &str, cookie: &str) -> Value {
    let response = send(app, "GET", path, cookie, Value::Null).await;
    assert_eq!(response.status(), StatusCode::OK, "{path}");
    body_json(response).await
}

/// Milan to Madeira a month from now: the new trip's id.
async fn add_trip(app: &Router, cookie: &str) -> i64 {
    let day = |days| dates::add_days(dates::today(), days).unwrap().to_string();
    let trip = json!({
        "name": "Madeira", "origins": ["MXP"], "destinations": ["FNC"],
        "earliestDeparture": day(30), "latestReturn": day(45),
        "minStayDays": 5, "maxStayDays": 7,
    });
    let response = send(app, "POST", "/api/trips", cookie, trip).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    body_json(response).await["trip"]["id"].as_i64().unwrap()
}

#[tokio::test]
async fn trips_with_their_options_and_history_stay_with_their_owner() {
    airports::init().unwrap();
    let (app, db, ada) = with_admin(None).await;
    let bob = signed_in(&app, &db, "bob").await;
    let id = add_trip(&app, &ada).await;
    let departure = dates::add_days(dates::today(), 31).unwrap().to_string();
    let prices = [
        "INSERT INTO trip_options (trip_id, user_id, origin, destination, departure_date,
            return_date, return_origin, return_destination, price_minor, currency, source,
            observed_at, expires_at)
        SELECT id, user_id, 'MXP', 'FNC', ?2, ?2, 'FNC', 'MXP', 9900, 'EUR', 'ryanair',
            unixepoch(), 4102444800 FROM trips WHERE id = ?1",
        "INSERT INTO price_history (trip_id, user_id, checked_at, price_minor, currency)
        SELECT id, user_id, unixepoch(), 9900, 'EUR' FROM trips WHERE id = ?1",
    ];
    for sql in prices {
        let query = sqlx::query(sql).bind(id).bind(&departure);
        query.execute(&db).await.unwrap();
    }

    let path = format!("/api/trips/{id}");
    let calls = [
        ("GET", path.clone(), Value::Null),
        (
            "PATCH",
            path.clone(),
            json!({ "name": "Bob's now", "paused": true }),
        ),
        ("DELETE", path.clone(), Value::Null),
        ("POST", format!("{path}/check"), Value::Null),
    ];
    for (method, path, body) in calls {
        let response = send(&app, method, &path, &bob, body).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{method} {path}");
    }
    assert_eq!(get(&app, "/api/trips", &bob).await, json!([]));
    // Bob's own trip to the same place shows none of Ada's prices.
    let bobs = add_trip(&app, &bob).await;
    let bobs = get(&app, &format!("/api/trips/{bobs}"), &bob).await;
    assert_eq!(
        (&bobs["cheapest"], &bobs["history"]),
        (&json!([]), &json!([]))
    );

    let adas = get(&app, &path, &ada).await;
    assert_eq!(adas["trip"]["name"], "Madeira");
    assert_eq!(adas["trip"]["paused"], false);
    assert_eq!(adas["cheapest"][0]["price"]["amount"], 9900);
    assert_eq!(adas["history"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn alerts_and_notification_addresses_stay_with_their_owner() {
    airports::init().unwrap();
    let (app, db, ada) = with_admin(None).await;
    let bob = signed_in(&app, &db, "bob").await;
    let path = "/api/me/notifications";
    let urls = json!({ "urls": [SECRET_URL], "newLowAlerts": false });
    assert_eq!(
        send(&app, "PUT", path, &ada, urls).await.status(),
        StatusCode::OK
    );
    add_trip(&app, &ada).await;
    // An alert of Ada's that could not be delivered.
    sqlx::query(
        "INSERT INTO alerts (trip_id, user_id, kind, price_minor, currency, origin,
            destination, departure_date, created_at, next_attempt_at, failed_at, last_error)
        SELECT id, user_id, 'first_price', 9900, 'EUR', 'MXP', 'FNC', '2027-01-01',
            unixepoch(), unixepoch(), unixepoch(), 'refused' FROM trips",
    )
    .execute(&db)
    .await
    .unwrap();
    let adas = get(&app, path, &ada).await;

    let bobs = get(&app, path, &bob).await;
    assert_eq!(bobs["urlsSet"], false);
    assert_eq!(bobs["maskedUrls"], json!([]));
    assert_eq!(bobs["lastFailure"], Value::Null);
    assert_eq!(bobs["newLowAlerts"], true);
    let clear = json!({ "urls": [], "newLowAlerts": true });
    assert_eq!(
        send(&app, "PUT", path, &bob, clear).await.status(),
        StatusCode::OK
    );

    assert_eq!(get(&app, path, &ada).await, adas);
    assert_eq!(adas["urlsSet"], true);
    assert_eq!(adas["lastFailure"]["error"], "refused");
    assert_eq!(adas["newLowAlerts"], false);
}

#[tokio::test]
async fn settings_stay_with_their_owner() {
    let (app, db, ada) = with_admin(None).await;
    let bob = signed_in(&app, &db, "bob").await;
    let path = "/api/me/blocked-airlines";
    let blocked = json!({ "airlines": ["FR"], "safetyLists": [] });
    assert_eq!(
        send(&app, "PUT", path, &ada, blocked).await.status(),
        StatusCode::OK
    );
    let italian = send(&app, "PATCH", "/api/me", &ada, json!({ "locale": "it" })).await;
    assert_eq!(italian.status(), StatusCode::OK);

    let bobs = get(&app, path, &bob).await;
    assert_eq!(bobs["airlines"], json!([]));
    let his = json!({ "airlines": ["U2"] });
    assert_eq!(
        send(&app, "PUT", path, &bob, his).await.status(),
        StatusCode::OK
    );
    assert_eq!(
        get(&app, "/api/auth/status", &bob).await["user"]["locale"],
        "en"
    );

    let adas = get(&app, path, &ada).await;
    assert_eq!(
        adas["airlines"],
        json!([{ "code": "FR", "name": "Ryanair" }])
    );
    assert_eq!(adas["safetyLists"][0]["on"], false);
    assert_eq!(
        get(&app, "/api/auth/status", &ada).await["user"]["locale"],
        "it"
    );
}
