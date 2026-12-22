//! Digest queries.

use sqlx::SqlitePool;

use super::schedule::GAP;
use crate::{
    alerts::{
        message::Message,
        round::{Attempt, Ending},
    },
    auth::Locale,
};

/// An account whose digest is due.
pub struct Account {
    pub id: i64,
    pub locale: Locale,
}

/// A recorded digest not delivered yet, with where it goes.
pub struct Pending {
    pub id: i64,
    pub user_id: i64,
    pub title: String,
    pub body: String,
    pub created_at: i64,
    pub done_urls: String,
    pub failed_urls: String,
    pub refused_urls: i64,
    pub apprise_urls: Option<String>,
}

/// The accounts that get the digest of `due_at` and do not have it yet:
/// notification URLs set, no digest recorded less than `GAP` before it.
/// Which trips it lists, if any, is the summary's business.
pub async fn due_accounts(db: &SqlitePool, due_at: i64) -> Result<Vec<Account>, sqlx::Error> {
    sqlx::query_as!(
        Account,
        r#"SELECT u.id AS "id!", u.locale AS "locale!: Locale" FROM users u
        WHERE u.apprise_urls IS NOT NULL AND NOT EXISTS (
            SELECT 1 FROM digests d WHERE d.user_id = u.id AND d.due_at > ?1 - ?2)
        ORDER BY u.id"#,
        due_at,
        GAP,
    )
    .fetch_all(db)
    .await
}

/// Records the account's digest of `due_at`, due for delivery at once;
/// nothing when the admin removed the account meanwhile.
pub async fn record(
    db: &SqlitePool,
    user_id: i64,
    due_at: i64,
    text: &Message,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO digests (user_id, due_at, title, body, created_at, next_attempt_at)
        SELECT id, ?2, ?3, ?4, ?5, ?5 FROM users WHERE id = ?1 ON CONFLICT DO NOTHING",
        user_id,
        due_at,
        text.title,
        text.body,
        now,
    )
    .execute(db)
    .await?;
    Ok(())
}

/// The digests due for a round at `now`, oldest first.
pub async fn due(db: &SqlitePool, now: i64, limit: i64) -> Result<Vec<Pending>, sqlx::Error> {
    sqlx::query_as!(
        Pending,
        r#"SELECT d.id AS "id!", d.user_id AS "user_id!", d.title AS "title!",
            d.body AS "body!", d.created_at AS "created_at!", d.done_urls AS "done_urls!",
            d.failed_urls AS "failed_urls!", d.refused_urls AS "refused_urls!",
            u.apprise_urls AS "apprise_urls?"
        FROM digests d JOIN users u ON u.id = d.user_id
        WHERE d.sent_at IS NULL AND d.failed_at IS NULL AND d.next_attempt_at <= ?1
        ORDER BY d.next_attempt_at, d.id LIMIT ?2"#,
        now,
        limit,
    )
    .fetch_all(db)
    .await
}

/// When the next pending digest is due, if any.
pub async fn next_attempt(db: &SqlitePool) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT MIN(next_attempt_at) AS "next?: i64" FROM digests
        WHERE sent_at IS NULL AND failed_at IS NULL"#,
    )
    .fetch_one(db)
    .await
}

/// Saves a round.
pub async fn finish(
    db: &SqlitePool,
    id: i64,
    attempt: &Attempt,
    ending: &Ending,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE digests SET done_urls = ?2, failed_urls = ?3, refused_urls = ?4,
            last_error = ?5, next_attempt_at = ?6, sent_at = ?7, failed_at = ?8
        WHERE id = ?1",
        id,
        attempt.done_urls,
        attempt.failed_urls,
        attempt.refused_urls,
        ending.last_error,
        ending.next_attempt_at,
        ending.sent_at,
        ending.failed_at,
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Ends a digest whose owner removed every URL since it was recorded. Kept as the week's digest, with no error to show.
pub async fn drop_pending(db: &SqlitePool, id: i64, now: i64) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE digests SET failed_at = ?2, last_error = NULL WHERE id = ?1",
        id,
        now,
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Deletes the digests that ended before `before`.
pub async fn forget(db: &SqlitePool, before: i64) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM digests WHERE sent_at < ?1 OR failed_at < ?1",
        before,
    )
    .execute(db)
    .await?;
    Ok(())
}

/// The account's given up digests stop showing in Settings, and still
/// count as their week's.
pub async fn clear_failures(db: &SqlitePool, user_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE digests SET last_error = NULL WHERE user_id = ?1 AND failed_at IS NOT NULL",
        user_id,
    )
    .execute(db)
    .await?;
    Ok(())
}
