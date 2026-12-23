use sqlx::{SqliteConnection, SqlitePool};
use tracing::debug;

use super::{
    secret::{random_hex, sha256},
    user::{Locale, User},
};
use crate::error::AppError;

const DAY_SECS: i64 = 24 * 3600;
/// A session ends after this long without a request...
const IDLE_TIMEOUT_SECS: i64 = 30 * DAY_SECS;
/// ...and this long after sign-in, however busy.
const MAX_LIFETIME_SECS: i64 = 90 * DAY_SECS;

/// Starts a session and returns its token, the cookie's value. Only the
/// token's SHA-256 is stored, so a copy of the database signs nobody in.
/// `connection` may be a transaction the session must be part of.
pub async fn create(connection: &mut SqliteConnection, user_id: i64) -> Result<String, AppError> {
    let token = random_hex::<32>()?;
    let token_hash = sha256(&token).to_vec();
    // Sweeping expired sessions here needs no background job.
    sqlx::query!("DELETE FROM sessions WHERE expires_at <= unixepoch()")
        .execute(&mut *connection)
        .await?;
    sqlx::query!(
        "INSERT INTO sessions (token_hash, user_id, expires_at) VALUES (?1, ?2, unixepoch() + ?3)",
        token_hash,
        user_id,
        IDLE_TIMEOUT_SECS,
    )
    .execute(&mut *connection)
    .await
    .map_err(AppError::of_account)?;
    Ok(token)
}

/// The account a token signs in, renewing the session while it is in use.
pub async fn user(db: &SqlitePool, token: &str) -> Result<Option<User>, AppError> {
    let token_hash = sha256(token).to_vec();
    let Some(row) = sqlx::query!(
        r#"SELECT u.id AS "id!", u.username AS "username!", u.is_admin AS "is_admin!: bool",
            u.locale AS "locale!: Locale", s.created_at AS "created_at!",
            s.expires_at AS "expires_at!", unixepoch() AS "now!: i64"
        FROM sessions s JOIN users u ON u.id = s.user_id
        WHERE s.token_hash = ?1 AND s.expires_at > unixepoch()"#,
        token_hash,
    )
    .fetch_optional(db)
    .await?
    else {
        return Ok(None);
    };
    if let Some(expires_at) = renewed_expiry(row.now, row.created_at, row.expires_at) {
        sqlx::query!(
            "UPDATE sessions SET expires_at = ?1 WHERE token_hash = ?2",
            expires_at,
            token_hash,
        )
        .execute(db)
        .await?;
        debug!(user_id = row.id, "session renewed");
    }
    Ok(Some(User {
        id: row.id,
        username: row.username,
        is_admin: row.is_admin,
        locale: row.locale,
    }))
}

pub async fn delete(db: &SqlitePool, token: &str) -> Result<(), AppError> {
    let token_hash = sha256(token).to_vec();
    sqlx::query!("DELETE FROM sessions WHERE token_hash = ?1", token_hash)
        .execute(db)
        .await?;
    Ok(())
}

/// The new expiry of a session in use, if it moves by at least a day:
/// renewing at most daily keeps reads from turning into writes.
fn renewed_expiry(now: i64, created_at: i64, expires_at: i64) -> Option<i64> {
    let renewed = (now + IDLE_TIMEOUT_SECS).min(created_at + MAX_LIFETIME_SECS);
    (renewed - expires_at >= DAY_SECS).then_some(renewed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renews_daily_until_the_maximum_lifetime() {
        let start = 1_000_000;
        let fresh = start + IDLE_TIMEOUT_SECS;
        assert_eq!(renewed_expiry(start + 3600, start, fresh), None);
        let next_day = start + DAY_SECS;
        assert_eq!(
            renewed_expiry(next_day, start, fresh),
            Some(next_day + IDLE_TIMEOUT_SECS)
        );
        let late = start + 80 * DAY_SECS;
        let end = start + MAX_LIFETIME_SECS;
        assert_eq!(renewed_expiry(late, start, late + DAY_SECS), Some(end));
        assert_eq!(renewed_expiry(late + DAY_SECS, start, end), None);
    }
}
