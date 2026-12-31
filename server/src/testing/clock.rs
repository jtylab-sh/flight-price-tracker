//! Tests that hold when the machine's clock steps back a little between two
//! readings of it, or midnight falls inside a test.

use std::{thread::sleep, time::Duration};

use sqlx::SqlitePool;

use super::{run, scalar};
use crate::dates;

/// Makes the trips due, for longer than the clock may step back.
pub async fn make_due(db: &SqlitePool) {
    run(db, "UPDATE trips SET next_check_at = unixepoch() - 30").await;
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

/// What `attempt` says when it ends in the second it began in. Only one during
/// which the second changed is made again, up to 50 times.
pub async fn holds_to_the_second(attempt: impl AsyncFn() -> bool) -> bool {
    for _ in 0..50 {
        let now = dates::now();
        let holds = attempt().await;
        if dates::now() == now {
            return holds;
        }
    }
    panic!("no result: the second changed during each of 50 attempts, so this step is too slow");
}

/// Waits until midnight UTC is over when it is near: the calls counted today,
/// or this month, start over then.
pub fn past_midnight() {
    const DAY: i64 = 24 * 3600;
    while !(10..DAY - 30).contains(&dates::now().rem_euclid(DAY)) {
        sleep(Duration::from_secs(1));
    }
}
