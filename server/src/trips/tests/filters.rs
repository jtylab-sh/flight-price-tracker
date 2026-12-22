//! A trip's filters, passengers and the airline list through the API.

use axum::http::{StatusCode, header};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use super::{ada, create, madeira};
use crate::testing::{body_json, send};

async fn revision(db: &SqlitePool) -> i64 {
    let sql = "SELECT search_revision FROM trips";
    sqlx::query_scalar(sql).fetch_one(db).await.unwrap()
}

#[tokio::test]
async fn filters_are_part_of_the_search_and_passengers_are_not() {
    let (app, db, ada) = ada(true).await;
    let mut trip = madeira();
    trip["maxStops"] = json!(0);
    trip["departureWeekdays"] = json!(["friday", "monday"]);
    trip["passengers"] = json!(2);
    let path = create(&app, &ada, trip).await;
    let read = body_json(send(&app, "GET", &path, &ada, Value::Null).await).await;
    let trip = &read["trip"];
    assert_eq!(
        (&trip["maxStops"], &trip["maxTravelMinutes"]),
        (&json!(0), &Value::Null)
    );
    assert_eq!(trip["departureWeekdays"], json!(["monday", "friday"]));
    assert_eq!(
        (&trip["returnWeekdays"], &trip["passengers"]),
        (&json!([]), &json!(2))
    );

    let party = json!({ "passengers": 4 });
    send(&app, "PATCH", &path, &ada, party).await;
    assert_eq!(revision(&db).await, 0, "the same search");
    let filters = json!({ "maxStops": null, "maxTravelMinutes": 300 });
    let changed = body_json(send(&app, "PATCH", &path, &ada, filters).await).await;
    assert_eq!(revision(&db).await, 1, "a new search");
    let trip = &changed["trip"];
    assert_eq!(
        (&trip["maxStops"], &trip["maxTravelMinutes"]),
        (&Value::Null, &json!(300))
    );
    assert_eq!(trip["passengers"], 4);

    let bad = json!({ "maxStops": 3, "maxTravelMinutes": 30, "passengers": 10 });
    let refused = send(&app, "PATCH", &path, &ada, bad).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let errors = json!([
        { "field": "maxStops", "code": "not_a_choice" },
        { "field": "maxTravelMinutes", "code": "out_of_range" },
        { "field": "passengers", "code": "out_of_range" },
    ]);
    assert_eq!(body_json(refused).await["errors"], errors);
}

#[tokio::test]
async fn airlines_are_listed_for_a_day_and_unknown_ones_cannot_be_blocked() {
    let (app, _, ada) = ada(true).await;
    let list = send(&app, "GET", "/api/airlines", &ada, Value::Null).await;
    let cache = list.headers()[header::CACHE_CONTROL].to_str().unwrap();
    assert_eq!(cache, "private, max-age=86400");
    let airlines = body_json(list).await;
    let ryanair = json!({ "code": "FR", "name": "Ryanair" });
    assert!(airlines.as_array().unwrap().contains(&ryanair));

    let unknown = json!({ "airlines": ["FR", "XX"] });
    let path = "/api/me/blocked-airlines";
    let refused = send(&app, "PUT", path, &ada, unknown).await;
    let problem = body_json(refused).await;
    let errors = json!([{ "field": "airlines", "code": "unknown_airline" }]);
    assert_eq!(problem["errors"], errors);
    let none = body_json(send(&app, "GET", path, &ada, Value::Null).await).await;
    assert_eq!(none, json!({ "airlines": [] }));
}
