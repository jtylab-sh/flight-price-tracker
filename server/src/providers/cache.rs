//! The request cache: every answer a source gave, by cache key, in SQLite.
//! Trips that ask the same thing inside the freshness window share one call.

use std::time::Duration;

use sqlx::SqlitePool;

use super::Quote;

/// Answers older than this are deleted; none is fresh for that long.
const KEEP_SECS: i64 = 24 * 3600;

/// The stored answer to `cache_key`, if it is younger than `fresh_for`.
pub async fn fresh(
    db: &SqlitePool,
    cache_key: &str,
    fresh_for: Duration,
) -> Result<Option<Vec<Quote>>, sqlx::Error> {
    let max_age = i64::try_from(fresh_for.as_secs()).unwrap_or(KEEP_SECS);
    let quotes = sqlx::query_scalar!(
        r#"SELECT quotes AS "quotes!" FROM price_cache
        WHERE cache_key = ?1 AND fetched_at > unixepoch() - ?2"#,
        cache_key,
        max_age,
    )
    .fetch_optional(db)
    .await?;
    // An answer stored by an older version may not parse: then it is a miss.
    Ok(quotes.and_then(|json| serde_json::from_str(&json).ok()))
}

/// Stores a new answer and forgets old ones.
pub async fn store(db: &SqlitePool, cache_key: &str, quotes: &[Quote]) -> Result<(), sqlx::Error> {
    let json = serde_json::to_string(quotes).map_err(|error| sqlx::Error::Encode(error.into()))?;
    sqlx::query!(
        "INSERT INTO price_cache (cache_key, fetched_at, quotes) VALUES (?1, unixepoch(), ?2)
        ON CONFLICT (cache_key) DO UPDATE
        SET fetched_at = excluded.fetched_at, quotes = excluded.quotes",
        cache_key,
        json,
    )
    .execute(db)
    .await?;
    sqlx::query!(
        "DELETE FROM price_cache WHERE fetched_at < unixepoch() - ?1",
        KEEP_SECS
    )
    .execute(db)
    .await?;
    Ok(())
}
