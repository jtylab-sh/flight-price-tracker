//! Checks out of schedule: Check now, a new trip, a changed search. They
//! are capped per account and hour, since each one spends source calls.

use std::time::Duration;

use sqlx::SqliteConnection;

use super::IMMEDIATE_CHECKS_PER_HOUR;
use crate::dates;

/// Moves the trip's next check to now, unless it is already due.
pub async fn check_soon(
    connection: &mut SqliteConnection,
    user_id: i64,
    id: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE trips SET next_check_at = MIN(next_check_at, unixepoch())
        WHERE user_id = ?1 AND id = ?2",
        user_id,
        id,
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Takes one of the user's immediate checks of the last hour, or says how
/// long until one is free again.
pub async fn take_immediate_check(
    connection: &mut SqliteConnection,
    user_id: i64,
) -> Result<Result<(), Duration>, sqlx::Error> {
    sqlx::query!("DELETE FROM immediate_checks WHERE requested_at <= unixepoch() - 3600")
        .execute(&mut *connection)
        .await?;
    let taken = sqlx::query!(
        "INSERT INTO immediate_checks (user_id, requested_at) SELECT ?1, unixepoch()
        WHERE (SELECT COUNT(*) FROM immediate_checks WHERE user_id = ?1) < ?2",
        user_id,
        IMMEDIATE_CHECKS_PER_HOUR,
    )
    .execute(&mut *connection)
    .await?;
    if taken.rows_affected() == 1 {
        return Ok(Ok(()));
    }
    let oldest = sqlx::query_scalar!(
        r#"SELECT MIN(requested_at) AS "oldest?: i64" FROM immediate_checks WHERE user_id = ?1"#,
        user_id,
    )
    .fetch_one(connection)
    .await?;
    let wait = oldest.map_or(1, |oldest| oldest + 3600 - dates::now());
    Ok(Err(Duration::from_secs(wait.max(1).unsigned_abs())))
}
