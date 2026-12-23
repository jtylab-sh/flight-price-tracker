use serde::{Deserialize, Serialize};
use sqlx::{SqliteConnection, SqlitePool};
use utoipa::ToSchema;

use super::password;
use crate::{
    error::{AppError, Field, Rule, Violation},
    safety_lists,
};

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

/// The username trimmed, if it has 1 to 64 ASCII letters, digits, dots,
/// underscores and hyphens, starting and ending with a letter or digit. So
/// no two look alike (no Cyrillic `а` for a Latin `a`, nothing invisible,
/// no `.` or `ada.`; case never counts, see the schema), and none meets the
/// throttle's keys. Checked first, so no other string reaches a query.
pub fn check_username(username: &str) -> Result<&str, AppError> {
    let username = username.trim();
    let bytes = username.as_bytes();
    let plain = |byte: &u8| byte.is_ascii_alphanumeric() || b"._-".contains(byte);
    let alphanumeric = |byte: Option<&u8>| byte.is_some_and(u8::is_ascii_alphanumeric);
    let code = if username.is_empty() {
        Rule::Required
    } else if username.len() > MAX_USERNAME_LENGTH {
        Rule::TooLong
    } else if !bytes.iter().all(plain) {
        Rule::NotAllowedCharacters
    } else if !alphanumeric(bytes.first()) || !alphanumeric(bytes.last()) {
        Rule::PunctuationAtEnds
    } else {
        return Ok(username);
    };
    let field = Field::Username;
    Err(AppError::Rules(vec![Violation { field, code }]))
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

/// Creates an account that is not an admin, leaving out the airlines of
/// every safety list like the first. `None` when the username is taken.
pub async fn create(
    connection: &mut SqliteConnection,
    username: &str,
    password_hash: &str,
    locale: Locale,
) -> Result<Option<User>, AppError> {
    let all_lists = safety_lists::joined(&safety_lists::SafetyListId::ALL);
    let created = sqlx::query_as!(
        User,
        r#"INSERT INTO users (username, password_hash, locale, safety_lists)
        VALUES (?1, ?2, ?3, ?4)
        RETURNING id AS "id!", username AS "username!", is_admin AS "is_admin!: bool",
            locale AS "locale!: Locale""#,
        username,
        password_hash,
        locale,
        all_lists,
    )
    .fetch_one(connection)
    .await;
    match created {
        Ok(user) => Ok(Some(user)),
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => Ok(None),
        Err(error) => Err(error.into()),
    }
}

pub async fn username_taken(db: &SqlitePool, username: &str) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM users WHERE username = ?1) AS "taken!: bool""#,
        username,
    )
    .fetch_one(db)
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
    let changed = sqlx::query_as!(
        User,
        r#"UPDATE users SET locale = ?1 WHERE id = ?2
        RETURNING id AS "id!", username AS "username!", is_admin AS "is_admin!: bool",
            locale AS "locale!: Locale""#,
        locale,
        user_id,
    )
    .fetch_optional(db);
    changed.await?.ok_or(AppError::Unauthorized)
}

/// Replaces the password, ends the account's sessions and removes its
/// passkeys: whoever took the account may have added one; `None` without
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
        sqlx::query!("DELETE FROM passkeys WHERE user_id = ?1", user_id)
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
    }

    #[test]
    fn usernames_are_plain_ascii() {
        for good in ["ada", "Ada.Lovelace", "ada_1815", "a-b"] {
            assert_eq!(check_username(good).unwrap(), good);
        }
        let broken = |name: &str| match check_username(name) {
            Err(AppError::Rules(violations)) => violations[0].code,
            _ => panic!("{name:?} was accepted"),
        };
        // Cyrillic, invisible, full-width, accented, spaced, control.
        for bad in [
            "\u{410}da",
            "Ada\u{200b}",
            "\u{ff21}da",
            "Jos\u{e9}",
            "a b",
            "\0x",
        ] {
            assert_eq!(broken(bad), Rule::NotAllowedCharacters, "{bad:?}");
        }
        assert_eq!(broken(&"a".repeat(65)), Rule::TooLong);
        for bad in [".", "-", "_", "..", ".ada", "ada.", "_ada-"] {
            assert_eq!(broken(bad), Rule::PunctuationAtEnds, "{bad:?}");
        }
    }
}
