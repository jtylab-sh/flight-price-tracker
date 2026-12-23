use std::io::{IsTerminal, Write, stdin, stdout};

use sqlx::SqlitePool;
use tracing::info;

use super::{password, secret::random_hex, user};
use crate::{
    db,
    error::{AppError, BoxError},
};

/// `fpt reset-password <username>`: the way back in when the password is
/// lost. Sets a new password, ends every session of the account and
/// removes its passkeys and API keys, so no one who took it over stays in.
pub async fn reset_password(database_url: &str, username: &str) -> Result<(), BoxError> {
    let db = db::connect_existing(database_url).await?;
    let generated = stdin().is_terminal();
    let password = if generated {
        random_hex::<10>()?
    } else {
        let mut line = String::new();
        stdin().read_line(&mut line)?;
        // Only the line break goes: every other character is part of it.
        line.trim_end_matches(['\n', '\r']).to_owned()
    };
    user::check_password(&password)?;
    let password_hash = password::hash(password.clone()).await?;
    let user_id = set_password(&db, username.trim(), &password_hash)
        .await?
        .ok_or("no account has that username")?;
    info!(
        user_id,
        "password reset, all sessions ended, passkeys and api keys removed"
    );
    if generated {
        writeln!(stdout().lock(), "{password}")?;
    }
    db.close().await;
    Ok(())
}

/// Replaces the password, ends the account's sessions and removes its
/// passkeys and API keys: whoever took the account may have added one;
/// `None` without such an account.
pub(super) async fn set_password(
    db: &SqlitePool,
    username: &str,
    password_hash: &str,
) -> Result<Option<i64>, AppError> {
    let mut transaction = db.begin().await?;
    let user_id = sqlx::query_scalar!(
        r#"UPDATE users SET password_hash = ?1 WHERE username = ?2 RETURNING id AS "id!""#,
        password_hash,
        username,
    )
    .fetch_optional(&mut *transaction)
    .await?;
    if let Some(user_id) = user_id {
        sqlx::query!("DELETE FROM sessions WHERE user_id = ?1", user_id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query!("DELETE FROM passkeys WHERE user_id = ?1", user_id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query!("DELETE FROM api_keys WHERE user_id = ?1", user_id)
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(user_id)
}
