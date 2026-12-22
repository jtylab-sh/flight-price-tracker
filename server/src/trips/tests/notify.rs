//! What each trip sends: its own two switches, which a new trip takes from
//! the account's defaults.

use serde_json::{Value, json};
use sqlx::SqlitePool;

use super::{ada, create, madeira};
use crate::{
    alerts::{self, AlertKind},
    testing::{SECRET_URL, body_json, send},
};

const SETTINGS: &str = "/api/me/notifications";

async fn switches(app: &axum::Router, cookie: &str, path: &str) -> (Value, Value) {
    let read = body_json(send(app, "GET", path, cookie, Value::Null).await).await;
    let trip = &read["trip"];
    (trip["newLowAlerts"].clone(), trip["weeklyDigest"].clone())
}

#[tokio::test]
async fn a_new_trip_starts_from_the_defaults_and_keeps_its_own() {
    let (app, db, ada) = ada(true).await;
    send(
        &app,
        "PUT",
        SETTINGS,
        &ada,
        json!({ "newLowAlerts": false }),
    )
    .await;
    let quiet = create(&app, &ada, madeira()).await;
    assert_eq!(
        switches(&app, &ada, &quiet).await,
        (json!(false), json!(true))
    );
    let mut own = madeira();
    own["newLowAlerts"] = json!(true);
    own["weeklyDigest"] = json!(false);
    let own = create(&app, &ada, own).await;
    assert_eq!(
        switches(&app, &ada, &own).await,
        (json!(true), json!(false))
    );

    // Changing the defaults later changes no trip.
    let on = json!({ "newLowAlerts": true, "weeklyDigest": true });
    send(&app, "PUT", SETTINGS, &ada, on).await;
    assert_eq!(
        switches(&app, &ada, &quiet).await,
        (json!(false), json!(true))
    );
    // An edit that leaves them out keeps them; a switch is not a new search.
    send(&app, "PATCH", &quiet, &ada, json!({ "name": "Funchal" })).await;
    assert_eq!(
        switches(&app, &ada, &quiet).await,
        (json!(false), json!(true))
    );
    let off = json!({ "weeklyDigest": false });
    send(&app, "PATCH", &quiet, &ada, off).await;
    assert_eq!(
        switches(&app, &ada, &quiet).await,
        (json!(false), json!(false))
    );
    let sql = "SELECT MAX(search_revision) FROM trips";
    let revision: i64 = sqlx::query_scalar(sql).fetch_one(&db).await.unwrap();
    assert_eq!(revision, 0);
}

async fn recorded(db: &SqlitePool) -> i64 {
    let mut connection = db.acquire().await.unwrap();
    alerts::record(&mut connection, 1, AlertKind::FirstPrice, None, 0)
        .await
        .unwrap();
    drop(connection);
    let sql = "SELECT COUNT(*) FROM alerts";
    sqlx::query_scalar(sql).fetch_one(db).await.unwrap()
}

#[tokio::test]
async fn a_trip_with_alerts_off_records_none() {
    let (app, db, ada) = ada(true).await;
    send(&app, "PUT", SETTINGS, &ada, json!({ "urls": [SECRET_URL] })).await;
    let mut trip = madeira();
    trip["newLowAlerts"] = json!(false);
    let path = create(&app, &ada, trip).await;
    sqlx::query(
        "INSERT INTO trip_options (trip_id, user_id, origin, destination, departure_date,
            return_date, return_origin, return_destination, price_minor, currency, source,
            observed_at, expires_at)
        VALUES (1, 1, 'MXP', 'FNC', '2027-02-05', '2027-02-10', 'FNC', 'MXP', 14200, 'EUR',
            'travelpayouts', 0, 0)",
    )
    .execute(&db)
    .await
    .unwrap();
    assert_eq!(recorded(&db).await, 0);
    send(&app, "PATCH", &path, &ada, json!({ "newLowAlerts": true })).await;
    assert_eq!(recorded(&db).await, 1);
    // Turned off again before it went out: the waiting alert goes too.
    send(&app, "PATCH", &path, &ada, json!({ "newLowAlerts": false })).await;
    let sql = "SELECT COUNT(*) FROM alerts";
    let left: i64 = sqlx::query_scalar(sql).fetch_one(&db).await.unwrap();
    assert_eq!(left, 0);
}
