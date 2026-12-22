//! The request cache: every answer a source gave, by cache key, in SQLite.
//! Trips that ask the same thing while it is fresh share one call. How long
//! an answer is reused is decided when it is stored (see `run::gather`).

use std::time::Duration;

use sqlx::SqlitePool;

use super::Answer;
use crate::dates;

/// The stored answer to `cache_key`, if it is still reused.
pub async fn fresh(db: &SqlitePool, cache_key: &str) -> Result<Option<Answer>, sqlx::Error> {
    let now = dates::now();
    let quotes = sqlx::query_scalar!(
        r#"SELECT quotes AS "quotes!" FROM price_cache
        WHERE cache_key = ?1 AND fetched_at + reuse_secs > ?2"#,
        cache_key,
        now,
    )
    .fetch_optional(db)
    .await?;
    // An answer stored by an older version may not parse: then it is a miss.
    Ok(quotes.and_then(|quotes| serde_json::from_str(&quotes).ok()))
}

/// Stores a new answer, reused for `reuse`, and forgets the ones no longer
/// reused.
pub async fn store(
    db: &SqlitePool,
    cache_key: &str,
    answer: &Answer,
    reuse: Duration,
) -> Result<(), sqlx::Error> {
    let json = serde_json::to_string(answer).map_err(|error| sqlx::Error::Encode(error.into()))?;
    let reuse = i64::try_from(reuse.as_secs()).unwrap_or(i64::MAX);
    let now = dates::now();
    sqlx::query!(
        "INSERT INTO price_cache (cache_key, fetched_at, quotes, reuse_secs)
        VALUES (?1, ?2, ?3, ?4)
        ON CONFLICT (cache_key) DO UPDATE SET fetched_at = excluded.fetched_at,
            quotes = excluded.quotes, reuse_secs = excluded.reuse_secs",
        cache_key,
        now,
        json,
        reuse,
    )
    .execute(db)
    .await?;
    sqlx::query!(
        "DELETE FROM price_cache WHERE fetched_at + reuse_secs <= ?1",
        now
    )
    .execute(db)
    .await?;
    Ok(())
}
