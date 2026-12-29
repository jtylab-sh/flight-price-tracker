//! Tests that hold when the machine's clock steps back a little between two
//! readings of it: what is due has been due for 30 seconds, and a time left
//! may be 30 seconds off.

use sqlx::SqlitePool;

use super::{run, scalar};

const STEP_SECS: i64 = 30;

/// Makes the trips due.
pub async fn make_due(db: &SqlitePool) {
    run(db, "UPDATE trips SET next_check_at = unixepoch() - 30").await;
}

/// The seconds until the one trip's next check. Under 30 it is due at once.
pub async fn next_check_in(db: &SqlitePool) -> i64 {
    scalar(db, "SELECT next_check_at - unixepoch() FROM trips").await
}

/// Checks that `left` seconds are the `expected` ones.
#[track_caller]
pub fn assert_about(left: i64, expected: i64) {
    let off = (left - expected).abs();
    assert!(off <= STEP_SECS, "{left}, expected about {expected}");
}
