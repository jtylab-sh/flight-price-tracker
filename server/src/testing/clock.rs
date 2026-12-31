//! Tests that hold when the machine's clock steps back a little between two
//! readings of it, or midnight falls inside a test.

use std::panic::{AssertUnwindSafe, resume_unwind};

use futures_util::FutureExt;
use sqlx::SqlitePool;

use super::{run, scalar};
use crate::dates;

/// Makes the trips due, for longer than the clock may step back.
pub async fn make_due(db: &SqlitePool) {
    run(db, "UPDATE trips SET next_check_at = unixepoch() - 30").await;
}

/// Moves every trip's next check to `at`.
pub async fn plan_check(db: &SqlitePool, at: i64) {
    let plan = sqlx::query("UPDATE trips SET next_check_at = ?1").bind(at);
    plan.execute(db).await.unwrap();
}

/// The seconds until the one trip's next check.
pub async fn next_check_in(db: &SqlitePool) -> i64 {
    scalar(db, "SELECT next_check_at - unixepoch() FROM trips").await
}

/// Checks that `left` seconds are the `expected` ones, 30 more or less.
#[track_caller]
pub fn assert_about(left: i64, expected: i64) {
    let off = (left - expected).abs();
    assert!(off <= 30, "{left}, expected about {expected}");
}

/// Whether `attempt` holds to the second. It gets the time it begins at and
/// counts only when it ends in that same second. The clock may still step
/// back and forward inside one, so one of many that holds is enough: with a
/// fault at the exact second none does.
pub async fn holds_to_the_second(attempt: impl AsyncFn(i64) -> bool) -> bool {
    for _ in 0..50 {
        let now = dates::now();
        if attempt(now).await && dates::now() == now {
            return true;
        }
    }
    false
}

/// Runs `test`, and again when it fails within 30 seconds of midnight UTC:
/// the calls counted today, or this month, may have started over halfway.
pub async fn away_from_midnight(test: impl AsyncFn()) {
    const DAY: i64 = 24 * 3600;
    while let Err(failure) = AssertUnwindSafe(test()).catch_unwind().await {
        if (30..DAY - 30).contains(&dates::now().rem_euclid(DAY)) {
            resume_unwind(failure);
        }
    }
}
