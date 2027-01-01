//! The hot deal rule, and the fields a trip carries for it.

use serde_json::{Value, json};
use sqlx::SqlitePool;

use super::{ada, create, madeira};
use crate::{
    dates,
    testing::{body_json, option, run, send, signed_in},
    trips::recent::{RecentPrices, recent},
};

const DAY: i64 = 24 * 3600;
const NOW: i64 = 1_800_000_000;

/// A check of trip 1 that found `price`.
async fn check(db: &SqlitePool, checked_at: i64, price: i64) {
    sqlx::query(
        "INSERT INTO price_history (trip_id, user_id, checked_at, price_minor, currency)
        VALUES (1, 1, ?1, ?2, 'EUR')",
    )
    .bind(checked_at)
    .bind(price)
    .execute(db)
    .await
    .unwrap();
}

/// What is known at `NOW` of a trip with these checks: how long ago, in
/// seconds, and the price.
async fn after(checks: &[(i64, i64)]) -> RecentPrices {
    let (app, db, cookie) = ada(true).await;
    create(&app, &cookie, madeira()).await;
    for (age, price) in checks {
        check(&db, NOW - age, *price).await;
    }
    recent(&db, 1, None, NOW).await.unwrap()[&1]
}

#[tokio::test]
async fn exactly_a_quarter_under_the_average_is_hot() {
    let even = after(&[(8 * DAY, 9_000), (DAY, 11_000)]).await;
    assert_eq!(even.average(), Some(10_000));
    assert!(even.is_hot(7_500));
    assert!(!even.is_hot(7_501));

    // The mean is 10000.33: three quarters of it are 7500.25.
    let uneven = after(&[(8 * DAY, 10_000), (DAY, 10_000), (0, 10_001)]).await;
    assert_eq!(uneven.average(), Some(10_000));
    assert!(uneven.is_hot(7_500));
    assert!(!uneven.is_hot(7_501));

    // The mean is 9999.5, shown as 10000: three quarters are 7499.63.
    let rounded_up = after(&[(8 * DAY, 9_999), (DAY, 10_000)]).await;
    assert_eq!(rounded_up.average(), Some(10_000));
    assert!(!rounded_up.is_hot(7_500));
}

#[tokio::test]
async fn the_history_must_reach_back_a_week() {
    let six_days = after(&[(6 * DAY, 10_000), (DAY, 10_000)]).await;
    assert_eq!((six_days.average(), six_days.week_ago), (None, None));
    assert!(!six_days.is_hot(1_000));
    let almost = after(&[(7 * DAY - 1, 10_000)]).await;
    assert!(!almost.is_hot(1_000));

    let seven_days = after(&[(7 * DAY, 10_000), (DAY, 10_000)]).await;
    assert_eq!(seven_days.average(), Some(10_000));
    assert!(seven_days.is_hot(1_000));
}

#[tokio::test]
async fn checks_older_than_thirty_days_are_not_in_the_average() {
    let prices = after(&[(30 * DAY + 1, 90_000), (30 * DAY, 10_000), (DAY, 20_000)]).await;
    assert_eq!(prices.average(), Some(15_000));

    let old = after(&[(31 * DAY, 10_000)]).await;
    assert_eq!((old.average(), old.week_ago), (None, None));
    assert!(!old.is_hot(1_000));
}

#[tokio::test]
async fn a_week_ago_is_the_newest_check_at_least_a_week_old() {
    let checks = [
        (9 * DAY, 9_000),
        (7 * DAY + 60, 8_000),
        (7 * DAY - 60, 7_000),
    ];
    assert_eq!(after(&checks).await.week_ago, Some(8_000));
}

#[tokio::test]
async fn a_week_ago_is_at_most_fifteen_days_ago() {
    let oldest = after(&[(15 * DAY, 9_000), (DAY, 8_000)]).await;
    assert_eq!(oldest.week_ago, Some(9_000));
    let older = after(&[(15 * DAY + 1, 9_000), (DAY, 8_000)]).await;
    assert_eq!(older.week_ago, None);
    assert_eq!(older.average(), Some(8_500), "its history reaches back");
}

#[tokio::test]
async fn a_price_is_fresh_for_two_check_intervals() {
    let two_days = after(&[(8 * DAY, 10_000), (2 * DAY, 7_000)]).await;
    assert!(two_days.is_fresh(24 * 60));
    assert!(!two_days.is_fresh(24 * 60 - 1));

    // The longest interval a server takes, and its 5% of jitter.
    let weekly = after(&[(15 * DAY, 10_000), (7 * DAY + DAY / 2, 7_000)]).await;
    assert!(weekly.is_fresh(7 * 24 * 60));
    assert!(!after(&[]).await.is_fresh(60));
}

#[tokio::test]
async fn one_check_or_none_makes_no_deal_of_its_own_price() {
    let one = after(&[(8 * DAY, 10_000)]).await;
    assert_eq!(one.average(), Some(10_000));
    assert!(!one.is_hot(10_000));
    let none = after(&[]).await;
    assert_eq!(none, RecentPrices::default());
    assert!(!none.is_hot(0));
}

#[tokio::test]
async fn an_average_of_zero_is_never_a_deal() {
    let free = after(&[(8 * DAY, 0), (DAY, 0)]).await;
    assert_eq!(free.average(), Some(0));
    assert!(!free.is_hot(0));
}

#[tokio::test]
async fn the_list_and_the_trip_say_it_until_the_search_changes() {
    let (app, db, ada) = ada(true).await;
    let path = create(&app, &ada, madeira()).await;
    let fields = async || {
        let list = body_json(send(&app, "GET", "/api/trips", &ada, Value::Null).await).await;
        let detail = body_json(send(&app, "GET", &path, &ada, Value::Null).await).await;
        let of = |trip: &Value| {
            ["hotDeal", "averagePrice", "weekAgoPrice"].map(|field| trip.get(field).cloned())
        };
        assert_eq!(of(&list[0]), of(&detail["trip"]), "the same in both");
        of(&detail["trip"]).map(|field| field.expect("the field is there"))
    };
    let eur = |amount: i64| json!({ "amount": amount, "currency": "EUR" });

    let now = dates::now();
    check(&db, now - 8 * DAY, 12_000).await;
    check(&db, now - 3600, 8_000).await;
    let unpriced = [json!(false), eur(10_000), eur(12_000)];
    assert_eq!(fields().await, unpriced, "no price now");
    option(&db, 1, "travelpayouts", 7_500).await;
    assert_eq!(fields().await, [json!(true), eur(10_000), eur(12_000)]);

    send(&app, "PATCH", &path, &ada, json!({ "maxStayDays": 6 })).await;
    option(&db, 1, "travelpayouts", 1_000).await;
    check(&db, dates::now(), 1_000).await;
    let new_search = [json!(false), Value::Null, Value::Null];
    assert_eq!(fields().await, new_search, "nothing of the old search");
}

#[tokio::test]
async fn only_a_fresh_price_of_a_trip_that_runs_is_hot() {
    let (app, db, ada) = ada(true).await;
    let path = create(&app, &ada, madeira()).await;
    option(&db, 1, "travelpayouts", 6_000).await;
    let hot = async || {
        let detail = body_json(send(&app, "GET", &path, &ada, Value::Null).await).await;
        detail["trip"]["hotDeal"].as_bool().unwrap()
    };
    let now = dates::now();
    check(&db, now - 14 * DAY, 10_000).await;
    check(&db, now - 15 * 3600, 10_000).await;
    assert!(!hot().await, "every check of 15 hours failed");
    // A server that checks once a week, and so does the trip.
    run(&db, "UPDATE trips SET check_interval_minutes = 10080").await;
    assert!(hot().await, "the next check is days away");
    run(&db, "UPDATE trips SET check_interval_minutes = NULL").await;
    check(&db, now - 11 * 3600, 10_000).await;
    assert!(hot().await, "one check of the default 6 hours failed");

    send(&app, "PATCH", &path, &ada, json!({ "paused": true })).await;
    assert!(!hot().await, "paused");
    send(&app, "PATCH", &path, &ada, json!({ "paused": false })).await;
    assert!(hot().await, "resumed");
}

#[tokio::test]
async fn each_trip_has_its_own_prices() {
    let (app, db, ada) = ada(true).await;
    create(&app, &ada, madeira()).await;
    create(&app, &ada, madeira()).await;
    let bob = signed_in(&app, &db, "bob").await;
    create(&app, &bob, madeira()).await;
    check(&db, NOW - 8 * DAY, 10_000).await;
    run(
        &db,
        "INSERT INTO price_history (trip_id, user_id, checked_at, price_minor, currency)
        SELECT 2, 1, checked_at, 20000, 'EUR' FROM price_history",
    )
    .await;
    let all = recent(&db, 1, None, NOW).await.unwrap();
    let of = |recent: &RecentPrices| (recent.average(), recent.week_ago);
    assert_eq!(of(&all[&1]), (Some(10_000), Some(10_000)));
    assert_eq!(of(&all[&2]), (Some(20_000), Some(20_000)));
    let second = recent(&db, 1, Some(2), NOW).await.unwrap();
    assert_eq!(second.into_iter().collect::<Vec<_>>(), [(2, all[&2])]);

    run(
        &db,
        "INSERT INTO price_history (trip_id, user_id, checked_at, price_minor, currency)
        VALUES (3, 2, 1800000000, 30000, 'EUR')",
    )
    .await;
    let bobs = recent(&db, 2, None, NOW).await.unwrap();
    assert_eq!(bobs.len(), 1);
    assert_eq!(of(&bobs[&3]), (None, None), "nothing of Ada's trips");
}
