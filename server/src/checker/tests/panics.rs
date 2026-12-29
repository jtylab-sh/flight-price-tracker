use std::time::Duration;

use super::{checker, meanwhile::source, scalar};
use crate::checker::ERROR_SLEEP;

#[tokio::test]
async fn a_panic_fails_the_check_and_the_checker_carries_on() {
    let buggy = source(true).after(async { panic!("a bug in the source") });
    let (mut checker, db) = checker(Box::new(buggy)).await;

    assert_eq!(checker.step().await, Duration::ZERO);
    let error: String = sqlx::query_scalar("SELECT last_error FROM trips")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(error, "internal");
    assert_eq!(scalar(&db, "SELECT failures FROM trips").await, 1);
    // It backs off like any failure instead of panicking again at once.
    assert!(checker.step().await > Duration::from_secs(800));
}

#[tokio::test]
async fn a_check_that_cannot_be_saved_lets_the_other_trips_go_on() {
    let (mut checker, db) = checker(Box::new(source(true))).await;
    for sql in [
        "INSERT INTO trips (user_id, trip_type, origins, destinations, earliest_departure,
            latest_return, min_stay_days, max_stay_days, currency, next_check_at)
        SELECT user_id, trip_type, origins, destinations, earliest_departure, latest_return,
            min_stay_days, max_stay_days, currency, next_check_at FROM trips",
        "CREATE TRIGGER refused BEFORE INSERT ON trip_options WHEN NEW.trip_id = 1
        BEGIN SELECT RAISE(ABORT, 'refused'); END",
    ] {
        sqlx::query(sql).execute(&db).await.unwrap();
    }

    // Nobody waits for the trip that failed.
    assert_eq!(checker.step().await, Duration::ZERO);
    assert_eq!(checker.step().await, Duration::ZERO);
    let failed = "SELECT failures FROM trips WHERE id = 1 AND last_error = 'internal'";
    assert_eq!(scalar(&db, failed).await, 1);
    let price = "SELECT lowest_price FROM trips WHERE id = 2";
    assert_eq!(scalar(&db, price).await, 14_200);
}

#[tokio::test]
async fn the_checker_rests_when_not_even_the_failure_can_be_saved() {
    let (mut checker, db) = checker(Box::new(source(true))).await;
    let refused = "CREATE TRIGGER refused BEFORE UPDATE ON trips
        BEGIN SELECT RAISE(ABORT, 'refused'); END";
    sqlx::query(refused).execute(&db).await.unwrap();

    // The trip stays due: without the rest it would be asked for again at once.
    assert_eq!(checker.step().await, ERROR_SLEEP);
}
