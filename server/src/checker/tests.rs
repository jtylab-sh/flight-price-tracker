use std::time::Duration;

use serde_json::json;
use sqlx::SqlitePool;
use time::Date;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

use super::{Checker, MAX_SLEEP, save};
use crate::{
    airports, dates, db,
    providers::{Engine, Provider, Quote, testing::travelpayouts},
    state::AppState,
    trips::TripSettings,
};
use sources::found;

mod blocked;
mod new_lows;
mod panics;
mod sources;
mod trip_types;

/// A Travelpayouts answer around a month from now, whatever today is:
/// two round trips that fit the trip, one from another airport and one
/// that stays too long.
fn answer(today: Date) -> serde_json::Value {
    let day = |days| dates::add_days(today, days).unwrap();
    let entry = |airport: &str, out, back, price| {
        json!({
            "origin": "MIL", "destination": "FNC",
            "origin_airport": airport, "destination_airport": "FNC",
            "price": price, "airline": "W4", "flight_number": "6301",
            "departure_at": format!("{}T08:00:00+01:00", day(out)),
            "return_at": format!("{}T10:00:00Z", day(back)),
            "transfers": 0, "return_transfers": 0,
            "duration_to": 250, "duration_back": 220,
            "link": "/search/x"
        })
    };
    json!({
        "success": true,
        "currency": "eur",
        "data": {
            "a": entry("MXP", 31, 37, 150),
            "b": entry("MXP", 33, 38, 120),
            "c": entry("BGY", 34, 39, 99),
            "d": entry("MXP", 32, 41, 80),
        }
    })
}

async fn scalar(db: &SqlitePool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.unwrap()
}

fn day(days: i64) -> Date {
    dates::add_days(dates::today(), days).unwrap()
}

/// A checker on `provider`, and one trip from Malpensa to Madeira a month
/// from now, due.
async fn checker(provider: Box<dyn Provider>) -> (Checker, SqlitePool) {
    airports::init().unwrap();
    let db = db::connect("sqlite::memory:").await.unwrap();
    sqlx::query("INSERT INTO users (username, password_hash, locale) VALUES ('ada', 'x', 'en')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO trips (user_id, trip_type, origins, destinations, earliest_departure,
            latest_return, min_stay_days, max_stay_days, currency)
        VALUES (1, 'round_trip', 'MXP', 'FNC', ?1, ?2, 5, 7, 'EUR')",
    )
    .bind(day(30))
    .bind(day(45))
    .execute(&db)
    .await
    .unwrap();
    let state = AppState::new(db.clone(), None).with_trips(TripSettings::default());
    let engine = Engine::new(vec![provider], db.clone());
    (Checker::new(engine, &state), db)
}

#[tokio::test]
async fn a_failed_check_keeps_the_old_prices_and_backs_off() {
    let server = MockServer::start().await;
    let body = answer(dates::today());
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(&server)
        .await;
    let (mut checker, db) = checker(travelpayouts(&server.uri())).await;

    assert_eq!(checker.step().await, Duration::ZERO);
    assert_eq!(scalar(&db, "SELECT COUNT(*) FROM trip_options").await, 2);
    let best = "SELECT price_minor FROM price_history WHERE airline = 'W4'";
    assert_eq!(scalar(&db, best).await, 12_000);
    let next = scalar(&db, "SELECT next_check_at - last_checked_at FROM trips").await;
    assert!((21_600..=21_600 + 1080).contains(&next), "{next}");

    server.reset().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    for sql in [
        "DELETE FROM price_cache",
        "UPDATE trips SET next_check_at = 0",
    ] {
        sqlx::query(sql).execute(&db).await.unwrap();
    }
    assert_eq!(checker.step().await, Duration::ZERO);
    assert_eq!(scalar(&db, "SELECT COUNT(*) FROM trip_options").await, 2);
    assert_eq!(scalar(&db, "SELECT failures FROM trips").await, 1);
    let error: String = sqlx::query_scalar("SELECT last_error FROM trips")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(error, "token_refused");
    let retry = scalar(&db, "SELECT next_check_at - last_checked_at FROM trips").await;
    assert!((900..=900 + 45).contains(&retry), "{retry}");
    // Not due again until then.
    assert!(checker.step().await > Duration::from_secs(800));
}

#[tokio::test]
async fn a_check_of_a_search_that_changed_meanwhile_is_dropped() {
    let server = MockServer::start().await;
    let (_, db) = checker(travelpayouts(&server.uri())).await;
    let trip = save::next_due(&db).await.unwrap().unwrap();
    sqlx::query("UPDATE trips SET search_revision = search_revision + 1")
        .execute(&db)
        .await
        .unwrap();

    let saved = save::quotes(&db, &trip, &found(&[]), &check_at(day(0), 0)).await;
    assert_eq!(saved.unwrap(), None);
    assert_eq!(
        scalar(
            &db,
            "SELECT COUNT(*) FROM trips WHERE last_checked_at IS NULL"
        )
        .await,
        1
    );
}

/// A Travelpayouts quote from Malpensa, leaving and back `out` and `back`
/// days from today, kept 48 hours.
fn quote(out: i64, back: i64, price: i64, observed_at: i64) -> Quote {
    serde_json::from_value(json!({
        "origin": "MXP", "destination": "FNC",
        "departure_date": day(out), "return_date": day(back),
        "price": price, "currency": "EUR", "observed_at": observed_at,
        "expires_at": observed_at + 48 * 3600, "source": "travelpayouts",
    }))
    .unwrap()
}

/// How tests save a check: the 3 cheapest options kept, alerts on.
pub fn check_at(today: Date, now: i64) -> save::Check {
    save::Check {
        keep: 3,
        today,
        now,
        next_check_at: 0,
        alerts: true,
    }
}

/// Saves a check's quotes: the lowest price before it, and the best after.
async fn save_at(
    db: &SqlitePool,
    quotes: &[Quote],
    today: Date,
    now: i64,
) -> (Option<i64>, Option<i64>) {
    let trip = save::next_due(db).await.unwrap().unwrap();
    let saved = save::quotes(db, &trip, &found(quotes), &check_at(today, now)).await;
    let saved = saved.unwrap().unwrap();
    (saved.lowest_before, saved.best)
}

#[tokio::test]
async fn sparse_answers_keep_known_prices_until_they_are_stale() {
    let server = MockServer::start().await;
    let (_, db) = checker(travelpayouts(&server.uri())).await;
    let (today, now) = (dates::today(), dates::now());
    let low = |at| quote(31, 37, 14_200, at);
    let high = |at| quote(33, 38, 16_200, at);

    let first = save_at(&db, &[low(now)], today, now).await;
    assert_eq!(first, (None, Some(14_200)));
    // The 142 is missing from the next answer: it stays the best.
    let second = save_at(&db, &[high(now + 1)], today, now + 1).await;
    assert_eq!(second, (Some(14_200), Some(14_200)));
    // Back again, it is not a new lowest price.
    let third = save_at(&db, &[low(now + 2)], today, now + 2).await;
    assert_eq!(third, (Some(14_200), Some(14_200)));
    let history = "SELECT COUNT(*) FROM price_history WHERE price_minor = 14200";
    assert_eq!(scalar(&db, history).await, 3);

    // Not seen for 48 hours, the 142 goes; an empty answer drops nothing fresh.
    let later = now + 2 + 48 * 3600 + 1;
    let fourth = save_at(&db, &[high(later)], today, later).await;
    assert_eq!(fourth, (Some(14_200), Some(16_200)));
    let empty = save_at(&db, &[], today, later + 1).await;
    assert_eq!(empty.1, Some(16_200));
    // Once its day has passed, an option is gone too.
    let gone = save_at(&db, &[], day(34), later + 2).await;
    assert_eq!(gone.1, None);
}

#[tokio::test]
async fn a_day_answered_again_replaces_its_option() {
    let server = MockServer::start().await;
    let (_, db) = checker(travelpayouts(&server.uri())).await;
    let (today, now) = (dates::today(), dates::now());
    let first = quote(31, 37, 10_000, now);
    let second = quote(31, 36, 13_000, now + 1);
    save_at(&db, &[first], today, now).await;
    // The source gives the cheapest per day: back a day earlier and dearer
    // means the cheaper one is gone.
    let next = save_at(&db, &[second], today, now + 1).await;
    assert_eq!(next, (Some(10_000), Some(13_000)));
    assert_eq!(scalar(&db, "SELECT COUNT(*) FROM trip_options").await, 1);
}

#[tokio::test]
async fn a_trip_that_is_over_is_never_due() {
    let server = MockServer::start().await;
    let (mut checker, db) = checker(travelpayouts(&server.uri())).await;
    let move_window = |latest_return: Date| {
        sqlx::query("UPDATE trips SET earliest_departure = ?1, latest_return = ?2")
            .bind(day(-10))
            .bind(latest_return)
            .execute(&db)
    };

    // Back in five days: a five-day stay can still leave today.
    move_window(day(5)).await.unwrap();
    assert!(save::next_due(&db).await.unwrap().is_some());
    move_window(day(4)).await.unwrap();
    assert!(save::next_due(&db).await.unwrap().is_none());
    assert_eq!(checker.step().await, MAX_SLEEP);
}
