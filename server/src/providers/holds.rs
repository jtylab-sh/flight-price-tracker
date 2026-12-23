//! Sources held for the whole server: one that asked to wait a long time,
//! refuses us, or bills answers we cannot read is not called until its hold
//! ends. Kept in the database, so a restart keeps them and the API can show
//! them.

use std::collections::HashMap;

use serde::Serialize;
use sqlx::SqlitePool;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::{CheckFailure, Source};
use crate::dates;

/// A source held: no call before `until`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Hold {
    #[serde(with = "time::serde::rfc3339")]
    pub until: OffsetDateTime,
    /// Why: `rate_limited` (it asked to wait, its quota is used up, or it
    /// blocks this server), `source_error` (an error that asked to wait) or
    /// `bad_answer` (it bills answers we cannot read).
    pub reason: CheckFailure,
}

impl Hold {
    pub fn new(until: i64, reason: CheckFailure) -> Self {
        Self {
            until: dates::instant(until),
            reason,
        }
    }
}

/// Holds `source` until `until` (Unix seconds), unless it is held longer.
pub async fn set(
    db: &SqlitePool,
    source: Source,
    until: i64,
    reason: CheckFailure,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO source_holds (source, until, reason) VALUES (?1, ?2, ?3)
        ON CONFLICT (source) DO UPDATE SET until = excluded.until, reason = excluded.reason
        WHERE excluded.until > source_holds.until",
        source,
        until,
        reason,
    )
    .execute(db)
    .await?;
    Ok(())
}

/// The source's hold, if it has not ended.
pub async fn current(db: &SqlitePool, source: Source) -> Result<Option<Hold>, sqlx::Error> {
    Ok(all(db).await?.remove(&source))
}

/// Every hold that has not ended.
pub async fn all(db: &SqlitePool) -> Result<HashMap<Source, Hold>, sqlx::Error> {
    let now = dates::now();
    let rows = sqlx::query!(
        r#"SELECT source AS "source!: Source", until AS "until!: i64",
            reason AS "reason!: CheckFailure"
        FROM source_holds WHERE until > ?1"#,
        now,
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| (row.source, Hold::new(row.until, row.reason)))
        .collect())
}
