//! The admin's view of the accounts: list them, remove one.

use axum::{Json, extract::State, http::StatusCode};
use serde::Serialize;
use sqlx::SqlitePool;
use time::OffsetDateTime;
use tracing::info;
use utoipa::ToSchema;

use super::current_user::Admin;
use crate::{
    dates,
    error::{AppError, Problem, Refusal, SessionProblems},
    http::Id,
};

/// An account, as the admin sees it.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    id: i64,
    username: String,
    is_admin: bool,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

/// Every account on the server, oldest first. Admin only.
#[utoipa::path(
    get,
    path = "/api/users",
    operation_id = "list_users",
    tag = "accounts",
    security(("session" = [])),
    responses(
        (status = OK, description = "The accounts", body = [Account]),
        (status = FORBIDDEN, description = "Not the admin", body = Problem, content_type = "application/problem+json"),
        SessionProblems,
    ),
)]
pub async fn list(State(db): State<SqlitePool>, _: Admin) -> Result<Json<Vec<Account>>, AppError> {
    let rows = sqlx::query!(
        r#"SELECT id AS "id!", username, is_admin AS "is_admin: bool", created_at
        FROM users ORDER BY id"#
    )
    .fetch_all(&db)
    .await?;
    let accounts = rows.into_iter().map(|row| Account {
        id: row.id,
        username: row.username,
        is_admin: row.is_admin,
        created_at: dates::instant(row.created_at),
    });
    Ok(Json(accounts.collect()))
}

/// Removes an account with everything it has: trips, prices, alerts,
/// settings, sessions (it is signed out everywhere at once) and passkeys.
/// Admin only; the last admin cannot be removed.
#[utoipa::path(
    delete,
    path = "/api/users/{id}",
    operation_id = "remove_user",
    tag = "accounts",
    security(("session" = [])),
    params(("id" = i64, Path, description = "The account")),
    responses(
        (status = NO_CONTENT, description = "Removed"),
        (status = FORBIDDEN, description = "Not the admin, or sent from another site's page (the cross-origin check)", body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such account", body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The server's last admin; `code`: `last_admin`", body = Problem, content_type = "application/problem+json"),
        SessionProblems,
    ),
)]
pub async fn remove(
    State(db): State<SqlitePool>,
    _: Admin,
    Id(id): Id,
) -> Result<StatusCode, AppError> {
    if !delete(&db, id).await? {
        let exists = sqlx::query_scalar!(r#"SELECT 1 AS "one!: i64" FROM users WHERE id = ?1"#, id)
            .fetch_optional(&db)
            .await?;
        return Err(match exists {
            Some(_) => AppError::Conflict(Refusal::LastAdmin),
            None => AppError::NotFound,
        });
    }
    info!(removed_user_id = id, "account removed");
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes the account unless it is the last admin. One statement, so two
/// admins removing each other cannot leave none. Every table that belongs
/// to an account references it `ON DELETE CASCADE`.
async fn delete(db: &SqlitePool, id: i64) -> Result<bool, AppError> {
    let deleted = sqlx::query!(
        "DELETE FROM users WHERE id = ?1
        AND NOT (is_admin AND (SELECT COUNT(*) FROM users WHERE is_admin) = 1)",
        id,
    )
    .execute(db)
    .await?;
    Ok(deleted.rows_affected() > 0)
}
