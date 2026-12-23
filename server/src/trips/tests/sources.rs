//! A trip's sources through the API.

use std::path::Path;

use axum::{Router, http::StatusCode};
use clap::Parser;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use super::{ada, create, day, madeira};
use crate::{
    airports,
    config::Config,
    dates, db,
    http::app,
    providers,
    state::AppState,
    testing::{body_json, new_key, send, send_with_key, signed_in},
    trips::TripSettings,
};

/// Malpensa to Madeira a month from now, from `source`.
async fn option(db: &SqlitePool, source: &str, price: i64) {
    sqlx::query(
        "INSERT INTO trip_options (trip_id, user_id, origin, destination, departure_date,
            return_date, return_origin, return_destination, price_minor, currency, source,
            observed_at, expires_at)
        VALUES (1, 1, 'MXP', 'FNC', ?1, ?2, 'FNC', 'MXP', ?3, 'EUR', ?4, 0, 0)",
    )
    .bind(day(31))
    .bind(day(36))
    .bind(price)
    .bind(source)
    .execute(db)
    .await
    .unwrap();
}

async fn run(db: &SqlitePool, sql: &'static str) {
    sqlx::query(sql).execute(db).await.unwrap();
}

#[tokio::test]
async fn the_cheapest_source_wins_and_the_fresher_one_at_the_same_price() {
    let (app, db, ada) = ada(true).await;
    let trip = create(&app, &ada, madeira()).await;
    option(&db, "travelpayouts", 14_200).await;
    option(&db, "serpapi", 14_200).await;

    let read = body_json(send(&app, "GET", &trip, &ada, Value::Null).await).await;
    assert_eq!(read["cheapest"].as_array().unwrap().len(), 1);
    assert_eq!(read["trip"]["best"]["source"], "serpapi");
    let cheaper = "UPDATE trip_options SET price_minor = 13900 WHERE source = 'travelpayouts'";
    run(&db, cheaper).await;
    let list = body_json(send(&app, "GET", "/api/trips", &ada, Value::Null).await).await;
    assert_eq!(list[0]["best"]["source"], "travelpayouts");
    assert_eq!(list[0]["best"]["price"]["amount"], 13900);
}

#[tokio::test]
async fn a_trip_chooses_its_sources_and_sees_what_each_did() {
    let (app, db, ada) = ada(true).await;
    let mut trip = madeira();
    trip["sources"] = json!(["ryanair", "serpapi", "ryanair"]);
    let path = create(&app, &ada, trip).await;
    let read = body_json(send(&app, "GET", &path, &ada, Value::Null).await).await;
    assert_eq!(read["trip"]["sources"], json!(["ryanair", "serpapi"]));
    assert!(read.get("sources").is_none(), "not checked yet");

    option(&db, "ryanair", 13_000).await;
    run(
        &db,
        "INSERT INTO trip_sources (trip_id, user_id, source, position, outcome, skipped,
            failure, prices, held_until, tried_at)
        VALUES (1, 1, 'ryanair', 0, 'answered', NULL, NULL, 1, NULL, 100),
            (1, 1, 'serpapi', 1, 'failed', NULL, 'bad_answer', 0, 4102444800, 100),
            (1, 1, 'travelpayouts', NULL, 'answered', NULL, NULL, 4, NULL, NULL)",
    )
    .await;
    // Back to the default sources: not a new search, the prices stay.
    let reset = json!({ "sources": null });
    let changed = body_json(send(&app, "PATCH", &path, &ada, reset).await).await;
    assert!(changed["trip"].get("sources").is_none());
    assert_eq!(changed["cheapest"].as_array().unwrap().len(), 1);
    let hold = json!({ "until": "2100-01-01T00:00:00Z", "reason": "bad_answer" });
    let report = json!([
        { "source": "ryanair", "outcome": "answered", "skipped": null, "failure": null,
            "hold": null, "prices": 1, "leftOut": 0,
            "faresOut": 0, "faresBack": 0 },
        { "source": "serpapi", "outcome": "failed", "skipped": null,
            "failure": "bad_answer", "hold": hold, "prices": 0, "leftOut": 0,
            "faresOut": 0, "faresBack": 0 },
    ]);
    assert_eq!(changed["sources"], report);
    // A new search: the outcomes go, when each source was last asked stays.
    let longer = json!({ "maxStayDays": 8 });
    let changed = body_json(send(&app, "PATCH", &path, &ada, longer).await).await;
    assert!(changed.get("sources").is_none());
    let tried = "SELECT COUNT(*) FROM trip_sources WHERE tried_at = 100 AND position IS NULL";
    let tried: i64 = sqlx::query_scalar(tried).fetch_one(&db).await.unwrap();
    assert_eq!(tried, 2);

    let unknown = json!({ "sources": ["kiwi"] });
    let refused = send(&app, "PATCH", &path, &ada, unknown).await;
    assert_eq!(refused.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

/// A server with SerpApi (100 searches a month) and Ryanair, and its admin.
async fn with_sources() -> (Router, SqlitePool, String) {
    airports::init().unwrap();
    let args = [
        "fpt",
        "--serpapi-key=test-key",
        "--serpapi-monthly-searches=100",
        "--ryanair-enabled",
    ];
    let config = Config::try_parse_from(args).unwrap();
    let setup = providers::configured(&config).unwrap();
    assert_eq!(setup.providers.len(), 2);
    let db = db::connect("sqlite::memory:").await.unwrap();
    let settings = TripSettings::new(&config, setup.sources);
    let state = AppState::new(db.clone(), None).with_trips(settings);
    let app = app(state, Path::new("missing"));
    let ada = signed_in(&app, &db, "ada").await;
    run(
        &db,
        "UPDATE users SET is_admin = TRUE WHERE username = 'ada'",
    )
    .await;
    (app, db, ada)
}

#[tokio::test]
async fn the_server_reports_every_source_with_its_caps_and_calls() {
    let (app, db, ada) = with_sources().await;
    let today = dates::today();
    sqlx::query("INSERT INTO source_usage (source, day, calls) VALUES ('serpapi', ?1, 5)")
        .bind(today)
        .execute(&db)
        .await
        .unwrap();
    let held = "INSERT INTO source_holds (source, until, reason)
        VALUES ('serpapi', 4102444800, 'bad_answer'), ('ryanair', 1, 'rate_limited')";
    run(&db, held).await;

    let info = body_json(send(&app, "GET", "/api/server", &ada, Value::Null).await).await;
    assert_eq!(info["defaultSources"], json!(["serpapi", "ryanair"]));
    // Today's calls do not change today's share: the month's spread over
    // the days left.
    let next_month = dates::next_month(today).unwrap();
    let days = dates::days_between(today, next_month);
    let daily_share = 100_u64.div_ceil(u64::try_from(days).unwrap());
    let serpapi = json!({
        "source": "serpapi", "configured": true, "off": null, "setting": "SERPAPI_KEY",
        "staleAfterHours": 36, "monthlyCap": 100,
        "dailyShare": daily_share, "tripIntervalHours": 24,
        "callsThisMonth": 5, "callsToday": 5,
        "hold": { "until": "2100-01-01T00:00:00Z", "reason": "bad_answer" },
        "resetsAt": format!("{next_month}T00:00:00Z"),
    });
    assert_eq!(info["sources"][0], serpapi);
    // A hold that ended is not shown; the counts are the admin's only.
    assert_eq!(info["sources"][1]["hold"], Value::Null);
    let bob = signed_in(&app, &db, "bob").await;
    let info = body_json(send(&app, "GET", "/api/server", &bob, Value::Null).await).await;
    let calls = (
        &info["sources"][0]["callsThisMonth"],
        &info["sources"][0]["callsToday"],
        &info["sources"][0]["dailyShare"],
    );
    assert_eq!(calls, (&Value::Null, &Value::Null, &Value::Null));
    assert_eq!(info["sources"][0]["monthlyCap"], 100);
    // An admin's key is no admin.
    let key = new_key(&app, &ada, "read").await;
    let keys_info = send_with_key(&app, "GET", "/api/server", &key, Value::Null).await;
    assert_eq!(body_json(keys_info).await["sources"], info["sources"]);
    let ryanair = &info["sources"][1];
    assert_eq!(ryanair["configured"], true);
    assert_eq!(ryanair["monthlyCap"], Value::Null);
    let travelpayouts = &info["sources"][2];
    assert_eq!(travelpayouts["off"], "no_key");
    assert_eq!(travelpayouts["setting"], "TRAVELPAYOUTS_TOKEN");
}
