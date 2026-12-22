//! A list that adds airlines, by refresh or by a newer bundled copy, makes
//! the trips whose prices they may have set forget those prices' options
//! and lowest price, never their history; one that drops airlines changes
//! nothing.

use sqlx::SqlitePool;
use time::macros::date;

use super::{HEADER, ID, database, download, good_rows, workbook};
use crate::{
    dates, db,
    safety_lists::{List, refresh, seed, store},
};

type History = Vec<(i64, i64, Option<String>)>;
type Options = Vec<(i64, String)>;

/// Two accounts, one with the list on, and a trip a month from now each:
/// 1 has an `airline` price in its history under others (on the way back),
/// 2 only `airline` prices (an option back with it, in lower case), 3 only
/// easyJet, 4 (list off) `airline`.
async fn trips(db: &SqlitePool, airline: &str) {
    sqlx::query(
        "INSERT INTO users (id, username, password_hash, locale, safety_lists)
        VALUES (1, 'on', 'x', 'en', 'eu'), (2, 'off', 'x', 'en', NULL)",
    )
    .execute(db)
    .await
    .unwrap();
    let day = |days| dates::add_days(dates::today(), days).unwrap();
    for (id, user, lowest) in [(1, 1, 8000), (2, 1, 8500), (3, 1, 9000), (4, 2, 8000)] {
        sqlx::query(
            "INSERT INTO trips (id, user_id, trip_type, origins, destinations,
                earliest_departure, latest_return, min_stay_days, max_stay_days, currency,
                lowest_price)
            VALUES (?1, ?2, 'round_trip', 'MXP', 'FNC', ?3, ?4, 5, 7, 'EUR', ?5)",
        )
        .bind(id)
        .bind(user)
        .bind(day(30))
        .bind(day(45))
        .bind(lowest)
        .execute(db)
        .await
        .unwrap();
    }
    let history = "INSERT INTO price_history (trip_id, user_id, checked_at, price_minor, \
        currency, airline, return_airline) VALUES (?1, ?2, 1, ?3, 'EUR', ?4, ?5)";
    let points = [
        (1, 1, 8000, Some("U2"), Some(airline)),
        (1, 1, 9000, None, None),
        (1, 1, 9500, Some("U2"), None),
        (2, 1, 8500, Some(airline), None),
        (3, 1, 9000, Some("U2"), None),
        (4, 2, 8000, Some(airline), None),
    ];
    for (trip, user, price, airline, back) in points {
        let query = sqlx::query(history).bind(trip).bind(user).bind(price);
        query.bind(airline).bind(back).execute(db).await.unwrap();
    }
    let option = "INSERT INTO trip_options (trip_id, user_id, origin, destination, \
        departure_date, return_date, return_origin, return_destination, price_minor, currency, \
        airline, return_airline, source, observed_at, expires_at) \
        VALUES (?1, ?2, 'MXP', 'FNC', ?3, ?4, 'FNC', 'MXP', 9900, 'EUR', ?5, ?6, 'travelpayouts', \
            1, 1)";
    let lower = airline.to_lowercase();
    let options = [
        (1, 1, 31, "U2", None),
        (2, 1, 31, "U2", Some(lower.as_str())),
        (2, 1, 32, "U2", None),
        (3, 1, 31, "U2", None),
        (4, 2, 31, airline, None),
    ];
    for (trip, user, out, airline, back) in options {
        let query = sqlx::query(option).bind(trip).bind(user);
        let query = query
            .bind(day(out))
            .bind(day(out + 6))
            .bind(airline)
            .bind(back);
        query.execute(db).await.unwrap();
    }
}

/// Each trip's search revision, quiet flag and lowest price.
async fn trip_states(db: &SqlitePool) -> Vec<(i64, bool, Option<i64>)> {
    let sql = "SELECT search_revision, quiet_restart, lowest_price FROM trips ORDER BY id";
    sqlx::query_as(sql).fetch_all(db).await.unwrap()
}

/// Every history point and option, in order.
async fn prices(db: &SqlitePool) -> (History, Options) {
    let history = "SELECT trip_id, price_minor, airline FROM price_history ORDER BY id";
    let options = "SELECT trip_id, airline FROM trip_options ORDER BY trip_id, departure_date";
    let history = sqlx::query_as(history).fetch_all(db).await.unwrap();
    (
        history,
        sqlx::query_as(options).fetch_all(db).await.unwrap(),
    )
}

/// The trips once the list added `airline`: no history point gone.
async fn forgotten(db: &SqlitePool, history_before: History, airline: &str) {
    let (history, options) = prices(db).await;
    assert_eq!(history, history_before);
    let kept = [(1, "U2"), (2, "U2"), (3, "U2"), (4, airline)];
    let kept: Options = kept.map(|(trip, code)| (trip, code.to_owned())).to_vec();
    assert_eq!(options, kept, "only trip 2 had an option of the airline");
    // Trip 1 falls back on its lowest not set by the airline, trip 2 has
    // none left and starts quietly, 3 and 4 are untouched.
    let expected = [
        (1, false, Some(9000)),
        (1, true, None),
        (0, false, Some(9000)),
        (0, false, Some(8000)),
    ];
    assert_eq!(trip_states(db).await, expected);
}

#[tokio::test]
async fn a_refresh_that_adds_an_airline_forgets_its_prices_but_no_history() {
    let db = database().await;
    trips(&db, "FR").await;
    let (history, _) = prices(&db).await;
    let mut rows = good_rows();
    rows.push(["RYANAIR", "5", "RYR", "Ireland"]);
    let file = workbook("Annex A", HEADER, &rows);
    let today = date!(2026 - 12 - 22);
    let (list, concerned) = refresh::apply(&db, ID, download(file), today, 2000)
        .await
        .unwrap()
        .unwrap();
    assert!(list.airlines.iter().any(|airline| airline.code == "FR"));
    assert_eq!(concerned, 2);
    forgotten(&db, history, "FR").await;
}

#[tokio::test]
async fn a_newer_bundled_list_that_adds_an_airline_does_the_same() {
    let db = db::connect("sqlite::memory:").await.unwrap();
    trips(&db, "SU").await;
    let (history, _) = prices(&db).await;
    // An older release's copy, without Aeroflot: dropping it changes nothing.
    let bundled = seed::bundled(ID.official()).unwrap();
    let without = bundled.airlines.iter().filter(|a| a.code != "SU").cloned();
    let older = List {
        date: date!(2020 - 01 - 01),
        airlines: without.collect(),
        ..bundled
    };
    assert_eq!(
        store::replace(&db, ID, &older, true, 1000).await.unwrap(),
        0
    );
    store::seed(&db).await.unwrap();
    let stored = &store::load(&db).await.unwrap()[0];
    assert_eq!(stored.checked_at, Some(1000), "a seed is not a check");
    forgotten(&db, history, "SU").await;
}

#[tokio::test]
async fn an_airline_leaving_the_list_changes_nothing() {
    let db = database().await;
    trips(&db, "UM").await;
    let before = (prices(&db).await, trip_states(&db).await);
    // Air Zimbabwe (UM) leaves the list.
    let mut rows = good_rows();
    rows[3][2] = "Unknown";
    let file = workbook("Annex A", HEADER, &rows);
    let today = date!(2026 - 12 - 22);
    let (list, concerned) = refresh::apply(&db, ID, download(file), today, 2000)
        .await
        .unwrap()
        .unwrap();
    assert!(!list.airlines.iter().any(|airline| airline.code == "UM"));
    assert_eq!(concerned, 0);
    assert_eq!((prices(&db).await, trip_states(&db).await), before);
}
