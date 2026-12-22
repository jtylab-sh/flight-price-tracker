use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use utoipa::ToSchema;

use super::password;
use crate::{error::AppError, safety_lists};

const MAX_USERNAME_LENGTH: usize = 64;

/// A signed-in account, as the API shows it.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: i64,
    pub username: String,
    pub is_admin: bool,
    pub locale: Locale,
}

/// Language of the web app and of notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum Locale {
    En,
    It,
}

/// An account with its password hash, for signing in.
pub struct StoredUser {
    pub user: User,
    pub password_hash: String,
}

/// The username trimmed, if it has 1 to 64 characters. Checked before
/// anything else, so no longer string reaches a query or the throttle.
pub fn check_username(username: &str) -> Result<&str, AppError> {
    let username = username.trim();
    if username.is_empty() || username.chars().count() > MAX_USERNAME_LENGTH {
        return Err(AppError::Invalid("the username needs 1 to 64 characters"));
    }
    Ok(username)
}

/// Passwords are never trimmed: every character counts.
pub fn check_password(password: &str) -> Result<(), AppError> {
    let length = password.chars().count();
    if !(password::MIN_LENGTH..=password::MAX_LENGTH).contains(&length) {
        return Err(AppError::Invalid("the password needs 12 to 256 characters"));
    }
    Ok(())
}

/// The trimmed username of a new account, if both meet the account rules.
pub fn check_new_account<'a>(username: &'a str, password: &str) -> Result<&'a str, AppError> {
    let username = check_username(username)?;
    if username.chars().any(char::is_control) {
        return Err(AppError::Invalid(
            "the username contains control characters",
        ));
    }
    check_password(password)?;
    Ok(username)
}

pub async fn any_exists(db: &SqlitePool) -> Result<bool, AppError> {
    Ok(
        sqlx::query_scalar!(r#"SELECT EXISTS (SELECT 1 FROM users) AS "exists!: bool""#)
            .fetch_one(db)
            .await?,
    )
}

/// Creates the first account as admin, leaving out the airlines of every
/// safety list. `None` when an account already exists: the check and the
/// insert are one statement, so two concurrent setups cannot both succeed.
pub async fn create_first_admin(
    db: &SqlitePool,
    username: &str,
    password_hash: &str,
    locale: Locale,
) -> Result<Option<User>, AppError> {
    let all_lists = safety_lists::joined(&safety_lists::SafetyListId::ALL);
    Ok(sqlx::query_as!(
        User,
        r#"INSERT INTO users (username, password_hash, is_admin, locale, safety_lists)
        SELECT ?1, ?2, TRUE, ?3, ?4 WHERE NOT EXISTS (SELECT 1 FROM users)
        RETURNING id AS "id!", username AS "username!", is_admin AS "is_admin!: bool",
            locale AS "locale!: Locale""#,
        username,
        password_hash,
        locale,
        all_lists,
    )
    .fetch_optional(db)
    .await?)
}

pub async fn find_by_username(
    db: &SqlitePool,
    username: &str,
) -> Result<Option<StoredUser>, AppError> {
    let row = sqlx::query!(
        r#"SELECT id AS "id!", username AS "username!", is_admin AS "is_admin!: bool",
            locale AS "locale!: Locale", password_hash AS "password_hash!"
        FROM users WHERE username = ?1"#,
        username,
    )
    .fetch_optional(db)
    .await?;
    Ok(row.map(|row| StoredUser {
        user: User {
            id: row.id,
            username: row.username,
            is_admin: row.is_admin,
            locale: row.locale,
        },
        password_hash: row.password_hash,
    }))
}

pub async fn set_locale(db: &SqlitePool, user_id: i64, locale: Locale) -> Result<User, AppError> {
    Ok(sqlx::query_as!(
        User,
        r#"UPDATE users SET locale = ?1 WHERE id = ?2
        RETURNING id AS "id!", username AS "username!", is_admin AS "is_admin!: bool",
            locale AS "locale!: Locale""#,
        locale,
        user_id,
    )
    .fetch_one(db)
    .await?)
}

/// Replaces the password and ends the account's sessions; `None` without
/// such an account.
pub async fn set_password(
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
    }
    transaction.commit().await?;
    Ok(user_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames_are_trimmed_and_passwords_need_twelve_characters() {
        assert_eq!(check_new_account("  ada ", "twelve chars").unwrap(), "ada");
        assert!(check_new_account("ada", "eleven char").is_err());
        assert!(check_new_account("   ", "twelve chars").is_err());
        assert!(check_new_account("a\u{7}b", "twelve chars").is_err());
    }
}
