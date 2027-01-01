//! The digest as the sender runs it, with the clock given: when it is
//! due, at most once a week, what it reads, what a failure leaves.

use serde_json::Value;
use sqlx::SqlitePool;
use time::macros::datetime;
use wiremock::MockServer;

use super::{Schedule, summary::digest};
use crate::{
    alerts::{Notifier, apprise::SendError, store},
    auth::Locale,
    db,
    testing::{SECRET_URL, apprise, notifier, run},
};

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;

/// Monday 4 January 2027, 08:00 UTC: the default digest time.
fn monday() -> i64 {
    datetime!(2027-01-04 08:00 UTC).unix_timestamp()
}

/// Ada with notification URLs and one trip: €142 now, €154 eight days
/// ago, €140 yesterday, €130 at its lowest.
async fn ada_with_a_trip() -> SqlitePool {
    let db = db::connect("sqlite::memory:").await.unwrap();
    sqlx::query(
        "INSERT INTO users (username, password_hash, locale, apprise_urls)
        VALUES ('ada', 'x', 'en', ?1)",
    )
    .bind(SECRET_URL)
    .execute(&db)
    .await
    .unwrap();
    for sql in [
        "INSERT INTO trips (user_id, name, trip_type, origins, destinations, earliest_departure,
            latest_return, min_stay_days, max_stay_days, currency, lowest_price)
        VALUES (1, 'Madeira', 'round_trip', 'MXP', 'FNC', '2027-02-01', '2027-03-01', 5, 7,
            'EUR', 13000)",
        "INSERT INTO trip_options (trip_id, user_id, origin, destination, departure_date,
            return_date, return_origin, return_destination, price_minor, currency, source,
            observed_at, expires_at)
        VALUES (1, 1, 'MXP', 'FNC', '2027-02-05', '2027-02-10', 'FNC', 'MXP', 14200, 'EUR',
            'travelpayouts', 0, 0)",
    ] {
        run(&db, sql).await;
    }
    history(&db, &[(8 * DAY, 15_400), (DAY, 14_000)]).await;
    db
}

/// The trip's whole price history: how long before `monday`, and the price.
async fn history(db: &SqlitePool, checks: &[(i64, i64)]) {
    run(db, "DELETE FROM price_history").await;
    for (age, price) in checks {
        sqlx::query(
            "INSERT INTO price_history (trip_id, user_id, checked_at, price_minor, currency)
            VALUES (1, 1, ?1, ?2, 'EUR')",
        )
        .bind(monday() - age)
        .bind(price)
        .execute(db)
        .await
        .unwrap();
    }
}

async fn messages(apprise: &MockServer) -> Vec<Value> {
    let requests = apprise.received_requests().await.unwrap();
    let body = |request: &wiremock::Request| serde_json::from_slice(&request.body).unwrap();
    requests.iter().map(body).collect()
}

async fn run_at(db: &SqlitePool, notifier: &Notifier, now: i64) -> i64 {
    super::run(db, notifier, &Schedule::default(), now)
        .await
        .unwrap()
}

#[tokio::test]
async fn the_digest_goes_out_once_a_week_across_restarts() {
    let (apprise, db) = (apprise(200).await, ada_with_a_trip().await);
    assert_eq!(
        run_at(&db, &notifier(&apprise), monday() - 60).await,
        monday()
    );
    assert!(messages(&apprise).await.is_empty());

    let next_week = monday() + 7 * DAY;
    assert_eq!(run_at(&db, &notifier(&apprise), monday()).await, next_week);
    // A restart later that day: a new notifier, the same database.
    run_at(&db, &notifier(&apprise), monday() + HOUR).await;
    let sent = messages(&apprise).await;
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0]["urls"][0], SECRET_URL);
    assert_eq!(sent[0]["title"], "Your trips this week");
    let body = "Madeira
Best now: €142, Fri, Feb 5, 2027 to Wed, Feb 10, 2027
€12 lower than a week ago
Lowest so far: €130
Trip: https://flights.example.com/trips/1";
    assert_eq!(sent[0]["body"], body);

    run_at(&db, &notifier(&apprise), next_week).await;
    assert_eq!(messages(&apprise).await.len(), 2);
}

#[tokio::test]
async fn only_a_trip_in_its_first_week_of_prices_is_new() {
    let (apprise, db) = (apprise(200).await, ada_with_a_trip().await);
    let notifier = notifier(&apprise);
    // What the summary says between the price now and the trip's link.
    let says = async |checks: &[(i64, i64)]| {
        history(&db, checks).await;
        let message = digest(&db, &notifier, 1, Locale::En, monday()).await;
        let body = message.unwrap().unwrap().body;
        let lines: Vec<&str> = body.lines().collect();
        lines[2..lines.len() - 1].join(", ")
    };
    let lowest = "Lowest so far: €130";

    let failing = says(&[(16 * DAY, 14_200)]).await;
    assert_eq!(failing, lowest, "every check of 16 days failed");
    let resumed = says(&[(60 * DAY, 15_400), (HOUR, 14_200)]).await;
    assert_eq!(resumed, lowest, "resumed after a long pause");
    let new = says(&[(6 * DAY, 15_400), (HOUR, 14_200)]).await;
    assert_eq!(new, format!("New this week, {lowest}"));
    let healthy = says(&[(8 * DAY, 15_400), (HOUR, 14_200)]).await;
    assert_eq!(healthy, format!("€12 lower than a week ago, {lowest}"));
}

#[tokio::test]
async fn a_server_back_within_a_day_sends_later_it_waits() {
    let apprise = apprise(200).await;
    let (late, too_late) = (ada_with_a_trip().await, ada_with_a_trip().await);
    run_at(&late, &notifier(&apprise), monday() + DAY - 1).await;
    assert_eq!(messages(&apprise).await.len(), 1);
    let next = run_at(&too_late, &notifier(&apprise), monday() + DAY).await;
    assert_eq!(next, monday() + 7 * DAY);
    assert_eq!(messages(&apprise).await.len(), 1);
}

#[tokio::test]
async fn nothing_goes_out_without_an_active_trip_with_the_digest_on() {
    let apprise = apprise(200).await;
    let db = ada_with_a_trip().await;
    let notifier = notifier(&apprise);
    for (change, undo) in [
        (
            "UPDATE trips SET paused = TRUE",
            "UPDATE trips SET paused = FALSE",
        ),
        // Over: no stay of 5 days can leave after 4 January.
        (
            "UPDATE trips SET latest_return = '2027-01-08'",
            "UPDATE trips SET latest_return = '2027-03-01'",
        ),
        (
            "UPDATE trips SET weekly_digest = FALSE",
            "UPDATE trips SET weekly_digest = TRUE",
        ),
        (
            "UPDATE users SET apprise_urls = NULL",
            "UPDATE users SET apprise_urls = 'x'",
        ),
    ] {
        run(&db, change).await;
        run_at(&db, &notifier, monday()).await;
        run(&db, undo).await;
    }
    assert!(messages(&apprise).await.is_empty());
    // The day is not over: the trip is active again, so it goes out.
    sqlx::query("UPDATE users SET apprise_urls = ?1")
        .bind(SECRET_URL)
        .execute(&db)
        .await
        .unwrap();
    run_at(&db, &notifier, monday() + HOUR).await;
    assert_eq!(messages(&apprise).await.len(), 1);
}

#[tokio::test]
async fn the_digest_lists_only_the_trips_with_it_on() {
    let (apprise, db) = (apprise(200).await, ada_with_a_trip().await);
    // Its account's default is off too: only the trip's own switch counts.
    for sql in [
        "UPDATE users SET weekly_digest = FALSE",
        "INSERT INTO trips (user_id, name, trip_type, origins, destinations, earliest_departure,
            latest_return, min_stay_days, max_stay_days, currency, weekly_digest)
        VALUES (1, 'Oslo', 'round_trip', 'MXP', 'OSL', '2027-02-01', '2027-03-01', 5, 7,
            'EUR', FALSE)",
    ] {
        run(&db, sql).await;
    }
    run_at(&db, &notifier(&apprise), monday()).await;
    run(&db, "UPDATE trips SET weekly_digest = NOT weekly_digest").await;
    run_at(&db, &notifier(&apprise), monday() + 7 * DAY).await;
    let bodies: Vec<_> = messages(&apprise)
        .await
        .iter()
        .map(|sent| sent["body"].clone())
        .collect();
    let oslo = "Oslo\nNo price yet\nTrip: https://flights.example.com/trips/2";
    assert!(bodies[0].as_str().unwrap().starts_with("Madeira\n"));
    assert!(!bodies[0].as_str().unwrap().contains("Oslo"));
    assert_eq!(bodies[1], oslo);
}

#[tokio::test]
async fn a_failing_digest_is_retried_for_a_day_then_shown_and_dropped() {
    let (apprise, db) = (apprise(424).await, ada_with_a_trip().await);
    let notifier = notifier(&apprise);
    assert_eq!(run_at(&db, &notifier, monday()).await, monday() + 60);
    assert_eq!(store::last_failure(&db, 1).await.unwrap(), None);
    run_at(&db, &notifier, monday() + DAY).await;
    let failed = Some((monday() + DAY, SendError::Failed));
    assert_eq!(store::last_failure(&db, 1).await.unwrap(), failed);
    run_at(&db, &notifier, monday() + DAY + HOUR).await;
    // A day old, it was given up without another try.
    assert_eq!(messages(&apprise).await.len(), 1);
}

#[tokio::test]
async fn a_cleared_failure_still_counts_as_the_weeks_digest() {
    let (apprise, db) = (apprise(400).await, ada_with_a_trip().await);
    let notifier = notifier(&apprise);
    run_at(&db, &notifier, monday()).await;
    let refused = Some((monday(), SendError::Refused));
    assert_eq!(store::last_failure(&db, 1).await.unwrap(), refused);
    store::clear_failures(&db, 1).await.unwrap();
    assert_eq!(store::last_failure(&db, 1).await.unwrap(), None);
    run_at(&db, &notifier, monday() + HOUR).await;
    assert_eq!(messages(&apprise).await.len(), 1);
}
