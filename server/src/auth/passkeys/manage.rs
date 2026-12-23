//! A signed-in person's passkeys: list, rename, remove. These work with
//! passkeys off too, so passkeys made before can still be cleaned up.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use serde::Deserialize;
use sqlx::SqlitePool;
use tracing::info;
use utoipa::ToSchema;

use super::{store, store::PasskeyInfo};
use crate::{
    auth::{check_name, cookie, current_user::CurrentUser},
    error::{AppError, Problem, SessionProblems, WriteProblems},
    http::{Id, JsonBody},
};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PasskeyChanges {
    /// 1 to 64 characters, trimmed, no control characters.
    name: String,
}

/// The signed-in account's passkeys, oldest first.
#[utoipa::path(
    get,
    path = "/api/me/passkeys",
    operation_id = "list_passkeys",
    tag = "passkeys",
    security(("session" = [])),
    responses(
        (status = OK, description = "The passkeys", body = [PasskeyInfo]),
        SessionProblems,
    ),
)]
pub async fn list(
    State(db): State<SqlitePool>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Vec<PasskeyInfo>>, AppError> {
    Ok(Json(store::list(&db, user.id).await?))
}

/// Renames one of the signed-in account's passkeys.
#[utoipa::path(
    patch,
    path = "/api/me/passkeys/{id}",
    operation_id = "rename_passkey",
    tag = "passkeys",
    security(("session" = [])),
    params(("id" = i64, Path, description = "The passkey")),
    request_body = PasskeyChanges,
    responses(
        (status = OK, description = "The passkey as renamed", body = PasskeyInfo),
        (status = UNAUTHORIZED, description = "No valid session: sign in", body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such passkey, or not yours", body = Problem, content_type = "application/problem+json"),
        WriteProblems,
    ),
)]
pub async fn rename(
    State(db): State<SqlitePool>,
    CurrentUser(user): CurrentUser,
    Id(id): Id,
    JsonBody(changes): JsonBody<PasskeyChanges>,
) -> Result<Json<PasskeyInfo>, AppError> {
    let name = check_name(&changes.name)?;
    let passkey = store::rename(&db, user.id, id, name).await?;
    Ok(Json(passkey.ok_or(AppError::NotFound)?))
}

/// Removes one of the signed-in account's passkeys: it signs nobody in any
/// more, and every other session of the account ends, since one may have
/// been opened with it. The passkey stays on the device until removed there
/// too.
#[utoipa::path(
    delete,
    path = "/api/me/passkeys/{id}",
    operation_id = "remove_passkey",
    tag = "passkeys",
    security(("session" = [])),
    params(("id" = i64, Path, description = "The passkey")),
    responses(
        (status = NO_CONTENT, description = "Removed"),
        (status = FORBIDDEN, description = "Sent from another site's page (the cross-origin check)", body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such passkey, or not yours", body = Problem, content_type = "application/problem+json"),
        SessionProblems,
    ),
)]
pub async fn remove(
    State(db): State<SqlitePool>,
    CurrentUser(user): CurrentUser,
    headers: HeaderMap,
    Id(id): Id,
) -> Result<StatusCode, AppError> {
    // Signed in, so the cookie is there.
    let token = cookie::token(&headers).ok_or(AppError::Unauthorized)?;
    if !store::remove(&db, user.id, id, token).await? {
        return Err(AppError::NotFound);
    }
    info!(passkey_id = id, "passkey removed, other sessions ended");
    Ok(StatusCode::NO_CONTENT)
}
