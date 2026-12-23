use sqlx::SqlitePool;

use super::{ApiKey, CreatedApiKey, KeyHolder, KeyKind};
use crate::{
    auth::{
        secret::{random_hex, sha256},
        user::{Locale, User},
    },
    dates,
    error::AppError,
};

/// Every key starts with it, so people and secret scanners can tell what
/// they found.
pub const PREFIX: &str = "fpt_";
/// Keys per account.
const MAX_KEYS: u32 = 20;
/// `last_used_at` moves at most this often, so reads do not all become writes.
const LAST_USED_STEP_SECS: i64 = 3600;

pub async fn list(db: &SqlitePool, user_id: i64) -> Result<Vec<ApiKey>, AppError> {
    let rows = sqlx::query!(
        r#"SELECT id AS "id!", name, kind AS "kind: KeyKind", created_at, last_used_at
        FROM api_keys WHERE user_id = ?1 ORDER BY id"#,
        user_id,
    )
    .fetch_all(db)
    .await?;
    let keys = rows.into_iter().map(|row| ApiKey {
        id: row.id,
        name: row.name,
        kind: row.kind,
        created_at: dates::instant(row.created_at),
        last_used_at: row.last_used_at.map(dates::instant),
    });
    Ok(keys.collect())
}

/// A new key; `None` when the account has `MAX_KEYS` already. Only the
/// key's SHA-256 is stored, so it can be shown only now.
pub async fn create(
    db: &SqlitePool,
    user_id: i64,
    name: &str,
    kind: KeyKind,
) -> Result<Option<CreatedApiKey>, AppError> {
    let key = format!("{PREFIX}{}", random_hex::<32>()?);
    let key_hash = sha256(&key).to_vec();
    let row = sqlx::query!(
        r#"INSERT INTO api_keys (user_id, name, kind, key_hash)
        SELECT ?1, ?2, ?3, ?4 WHERE (SELECT COUNT(*) FROM api_keys WHERE user_id = ?1) < ?5
        RETURNING id AS "id!", name AS "name!", created_at AS "created_at!""#,
        user_id,
        name,
        kind,
        key_hash,
        MAX_KEYS,
    )
    .fetch_optional(db)
    .await
    .map_err(AppError::of_account)?;
    Ok(row.map(|row| CreatedApiKey {
        details: ApiKey {
            id: row.id,
            name: row.name,
            kind,
            created_at: dates::instant(row.created_at),
            last_used_at: None,
        },
        key,
    }))
}

/// Whether the account had such a key.
pub async fn delete(db: &SqlitePool, user_id: i64, id: i64) -> Result<bool, AppError> {
    let deleted = sqlx::query!(
        "DELETE FROM api_keys WHERE id = ?1 AND user_id = ?2",
        id,
        user_id,
    )
    .execute(db)
    .await?;
    Ok(deleted.rows_affected() > 0)
}

/// Who `key` acts for, if it exists. Never as an admin.
pub async fn holder(db: &SqlitePool, key: &str) -> Result<Option<KeyHolder>, AppError> {
    let key_hash = sha256(key).to_vec();
    let Some(row) = sqlx::query!(
        r#"SELECT k.id AS "id!", k.kind AS "kind!: KeyKind", k.last_used_at,
            u.id AS "user_id!", u.username AS "username!", u.locale AS "locale!: Locale",
            unixepoch() AS "now!: i64"
        FROM api_keys k JOIN users u ON u.id = k.user_id WHERE k.key_hash = ?1"#,
        key_hash,
    )
    .fetch_optional(db)
    .await?
    else {
        return Ok(None);
    };
    if row
        .last_used_at
        .is_none_or(|last| row.now - last >= LAST_USED_STEP_SECS)
    {
        sqlx::query!(
            "UPDATE api_keys SET last_used_at = ?1 WHERE id = ?2",
            row.now,
            row.id,
        )
        .execute(db)
        .await?;
    }
    Ok(Some(KeyHolder {
        user: User {
            id: row.user_id,
            username: row.username,
            is_admin: false,
            locale: row.locale,
        },
        kind: row.kind,
    }))
}
