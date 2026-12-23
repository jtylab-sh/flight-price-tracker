use serde::Serialize;
use sqlx::{SqliteConnection, SqlitePool};
use time::OffsetDateTime;
use utoipa::ToSchema;
use webauthn_rs::prelude::{CredentialID, Passkey, Uuid};

use crate::{
    auth::{
        secret::sha256,
        user::{Locale, User},
    },
    dates,
    error::AppError,
};

/// A passkey, as its owner sees it.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PasskeyInfo {
    pub id: i64,
    pub name: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    /// Null until it signs someone in.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    last_used_at: Option<OffsetDateTime>,
}

impl PasskeyInfo {
    fn new(id: i64, name: String, created_at: i64, last_used_at: Option<i64>) -> Self {
        Self {
            id,
            name,
            created_at: dates::instant(created_at),
            last_used_at: last_used_at.map(dates::instant),
        }
    }
}

/// A passkey that may sign its owner in.
pub struct SignInKey {
    pub user: User,
    pub passkey_id: i64,
    pub passkey: Passkey,
}

pub async fn list(db: &SqlitePool, user_id: i64) -> Result<Vec<PasskeyInfo>, AppError> {
    let rows = sqlx::query!(
        r#"SELECT id AS "id!", name, created_at, last_used_at FROM passkeys
        WHERE user_id = ?1 ORDER BY id"#,
        user_id,
    )
    .fetch_all(db)
    .await?;
    let passkeys = rows
        .into_iter()
        .map(|row| PasskeyInfo::new(row.id, row.name, row.created_at, row.last_used_at));
    Ok(passkeys.collect())
}

/// The account's WebAuthn user handle.
pub async fn handle(db: &SqlitePool, user_id: i64) -> Result<Uuid, AppError> {
    let handle = sqlx::query_scalar!("SELECT passkey_handle FROM users WHERE id = ?1", user_id)
        .fetch_optional(db)
        .await?
        .ok_or(AppError::Unauthorized)?;
    Uuid::from_slice(&handle).map_err(|error| AppError::Internal(error.into()))
}

/// The credentials the account has, so an authenticator does not add one twice.
pub async fn credential_ids(db: &SqlitePool, user_id: i64) -> Result<Vec<CredentialID>, AppError> {
    Ok(sqlx::query_scalar!(
        "SELECT credential_id FROM passkeys WHERE user_id = ?1",
        user_id,
    )
    .fetch_all(db)
    .await?)
}

/// Saves a new passkey; `None` when its credential is saved already.
pub async fn add(
    db: &SqlitePool,
    user_id: i64,
    name: &str,
    passkey: &Passkey,
) -> Result<Option<PasskeyInfo>, AppError> {
    let credential_id = passkey.cred_id().as_slice();
    let credential = to_json(passkey)?;
    let row = sqlx::query!(
        r#"INSERT INTO passkeys (user_id, credential_id, name, credential)
        VALUES (?1, ?2, ?3, ?4) ON CONFLICT (credential_id) DO NOTHING
        RETURNING id AS "id!", name, created_at"#,
        user_id,
        credential_id,
        name,
        credential,
    )
    .fetch_optional(db)
    .await
    .map_err(AppError::of_account)?;
    Ok(row.map(|row| PasskeyInfo::new(row.id, row.name, row.created_at, None)))
}

pub async fn rename(
    db: &SqlitePool,
    user_id: i64,
    id: i64,
    name: &str,
) -> Result<Option<PasskeyInfo>, AppError> {
    let row = sqlx::query!(
        r#"UPDATE passkeys SET name = ?3 WHERE id = ?2 AND user_id = ?1
        RETURNING id AS "id!", name, created_at, last_used_at"#,
        user_id,
        id,
        name,
    )
    .fetch_optional(db)
    .await?;
    Ok(row.map(|row| PasskeyInfo::new(row.id, row.name, row.created_at, row.last_used_at)))
}

/// Removes one of the account's passkeys and ends every other session of
/// the account: one may have been opened with that passkey, and whoever
/// removes it may be shutting someone out. `session_token` is the session
/// that stays.
pub async fn remove(
    db: &SqlitePool,
    user_id: i64,
    id: i64,
    session_token: &str,
) -> Result<bool, AppError> {
    let mut transaction = db.begin().await?;
    let deleted = sqlx::query!(
        "DELETE FROM passkeys WHERE id = ?2 AND user_id = ?1",
        user_id,
        id,
    )
    .execute(&mut *transaction)
    .await?;
    if deleted.rows_affected() == 0 {
        return Ok(false);
    }
    let kept = sha256(session_token).to_vec();
    sqlx::query!(
        "DELETE FROM sessions WHERE user_id = ?1 AND token_hash <> ?2",
        user_id,
        kept,
    )
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(true)
}

/// The passkey with this credential id, if it belongs to the account with
/// this user handle: the answer's handle must name the passkey's owner.
pub async fn for_sign_in(
    db: &SqlitePool,
    handle: Uuid,
    credential_id: &[u8],
) -> Result<Option<SignInKey>, AppError> {
    let handle = handle.as_bytes().as_slice();
    let row = sqlx::query!(
        r#"SELECT p.id AS "passkey_id!", p.credential AS "credential!", u.id AS "user_id!",
            u.username AS "username!", u.is_admin AS "is_admin!: bool",
            u.locale AS "locale!: Locale"
        FROM passkeys p JOIN users u ON u.id = p.user_id
        WHERE p.credential_id = ?1 AND u.passkey_handle = ?2"#,
        credential_id,
        handle,
    )
    .fetch_optional(db)
    .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let passkey =
        serde_json::from_str(&row.credential).map_err(|error| AppError::Internal(error.into()))?;
    let user = User {
        id: row.user_id,
        username: row.username,
        is_admin: row.is_admin,
        locale: row.locale,
    };
    Ok(Some(SignInKey {
        user,
        passkey_id: row.passkey_id,
        passkey,
    }))
}

/// Records a sign-in with the passkey, and its credential when the sign-in
/// changed it (a higher signature counter, a new backup state). False when
/// the passkey was removed meanwhile: then it must sign nobody in.
pub async fn used(
    connection: &mut SqliteConnection,
    id: i64,
    changed: Option<&Passkey>,
) -> Result<bool, AppError> {
    let credential = changed.map(to_json).transpose()?;
    let updated = sqlx::query!(
        "UPDATE passkeys SET last_used_at = unixepoch(), credential = coalesce(?2, credential)
        WHERE id = ?1",
        id,
        credential,
    )
    .execute(connection)
    .await?;
    Ok(updated.rows_affected() > 0)
}

fn to_json(passkey: &Passkey) -> Result<String, AppError> {
    serde_json::to_string(passkey).map_err(|error| AppError::Internal(error.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    #[tokio::test]
    async fn a_passkey_removed_during_its_sign_in_signs_nobody_in() {
        let db = db::connect("sqlite::memory:").await.unwrap();
        let rows = "INSERT INTO users (username, password_hash, locale) VALUES ('ada', '', 'en');
            INSERT INTO passkeys (user_id, credential_id, name, credential)
            VALUES (1, x'01', 'Phone', '{}')";
        sqlx::raw_sql(rows).execute(&db).await.unwrap();
        let mut connection = db.acquire().await.unwrap();
        assert!(used(&mut connection, 1, None).await.unwrap());

        // Removed after the signature was checked, before the session.
        let removal = sqlx::query("DELETE FROM passkeys");
        removal.execute(&mut *connection).await.unwrap();
        assert!(!used(&mut connection, 1, None).await.unwrap());
    }
}
