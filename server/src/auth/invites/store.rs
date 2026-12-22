use sqlx::SqlitePool;

use super::Invite;
use crate::{
    auth::{
        secret::{random_hex, sha256},
        user::{self, Locale, User},
    },
    dates,
    error::AppError,
};

/// How long an invite link works.
const LIFETIME_SECS: i64 = 7 * 24 * 3600;

/// Invites not used, revoked or expired, oldest first. Expired ones are
/// swept here, which needs no background job.
pub async fn pending(db: &SqlitePool) -> Result<Vec<Invite>, AppError> {
    sqlx::query!("DELETE FROM invites WHERE expires_at <= unixepoch()")
        .execute(db)
        .await?;
    let rows =
        sqlx::query!(r#"SELECT id AS "id!", created_at, expires_at FROM invites ORDER BY id"#)
            .fetch_all(db)
            .await?;
    let invites = rows.into_iter().map(|row| Invite {
        id: row.id,
        created_at: dates::instant(row.created_at),
        expires_at: dates::instant(row.expires_at),
    });
    Ok(invites.collect())
}

/// A new invite and its token, the secret part of the link. Only the
/// token's SHA-256 is stored, so the link can be shown only now.
pub async fn create(db: &SqlitePool) -> Result<(Invite, String), AppError> {
    let token = random_hex::<32>()?;
    let token_hash = sha256(&token).to_vec();
    let row = sqlx::query!(
        r#"INSERT INTO invites (token_hash, expires_at) VALUES (?1, unixepoch() + ?2)
        RETURNING id AS "id!", created_at, expires_at"#,
        token_hash,
        LIFETIME_SECS,
    )
    .fetch_one(db)
    .await?;
    let invite = Invite {
        id: row.id,
        created_at: dates::instant(row.created_at),
        expires_at: dates::instant(row.expires_at),
    };
    Ok((invite, token))
}

/// Whether the invite existed; a revoked link stops working at once.
pub async fn revoke(db: &SqlitePool, id: i64) -> Result<bool, AppError> {
    let deleted = sqlx::query!("DELETE FROM invites WHERE id = ?1", id)
        .execute(db)
        .await?;
    Ok(deleted.rows_affected() > 0)
}

/// Whether `token` belongs to an invite that still works.
pub async fn is_open(db: &SqlitePool, token: &str) -> Result<bool, AppError> {
    let token_hash = sha256(token).to_vec();
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM invites
            WHERE token_hash = ?1 AND expires_at > unixepoch()) AS "open!: bool""#,
        token_hash,
    )
    .fetch_one(db)
    .await?)
}

/// Uses the invite up and creates its account, in one transaction: two
/// requests with the same link cannot both make an account, and a taken
/// username leaves the invite as it was. `Err(BadInvite)` when the invite no
/// longer works, `Ok(None)` when the username is taken.
pub async fn open_account(
    db: &SqlitePool,
    token: &str,
    username: &str,
    password_hash: &str,
    locale: Locale,
) -> Result<Option<User>, AppError> {
    let token_hash = sha256(token).to_vec();
    let mut transaction = db.begin().await?;
    let used = sqlx::query!(
        "DELETE FROM invites WHERE token_hash = ?1 AND expires_at > unixepoch()",
        token_hash,
    )
    .execute(&mut *transaction)
    .await?;
    if used.rows_affected() == 0 {
        return Err(AppError::BadInvite);
    }
    let Some(user) = user::create(&mut transaction, username, password_hash, locale).await? else {
        return Ok(None);
    };
    transaction.commit().await?;
    Ok(Some(user))
}
