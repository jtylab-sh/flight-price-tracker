//! API keys: a person makes them for scripts and agents, which then act as
//! that person, within what `access` opens to keys.

mod access;
mod store;

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use time::OffsetDateTime;
use tracing::info;
use utoipa::ToSchema;

pub use access::{KeyHolder, admit, describe};

use super::{check_name, current_user::CurrentUser};
use crate::{
    error::{AppError, Problem, Refusal, SessionProblems, WriteProblems},
    http::{Id, JsonBody},
};

/// What a key may do. The later kind may do all the earlier one may.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema, sqlx::Type,
)]
#[serde(rename_all = "lowercase")]
#[sqlx(rename_all = "lowercase")]
pub enum KeyKind {
    /// Reads trips and prices, changes nothing.
    Read,
    /// Also adds, changes and checks trips.
    Change,
}

/// An API key, without its secret.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApiKey {
    id: i64,
    name: String,
    kind: KeyKind,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    /// To the hour; null until the key is first used.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    last_used_at: Option<OffsetDateTime>,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct NewApiKey {
    /// 1 to 64 characters, trimmed, no control characters.
    name: String,
    kind: KeyKind,
}

/// A new API key with its secret, answered only once.
#[derive(Serialize, ToSchema)]
pub struct CreatedApiKey {
    #[serde(flatten)]
    details: ApiKey,
    /// The key itself, to send as `Authorization: Bearer <key>`.
    key: String,
}

/// The signed-in account's API keys, oldest first.
#[utoipa::path(
    get,
    path = "/api/me/api-keys",
    operation_id = "list_api_keys",
    tag = "api keys",
    security(("session" = [])),
    responses(
        (status = OK, description = "The keys, without their secrets", body = [ApiKey]),
        SessionProblems,
    ),
)]
pub async fn list(
    State(db): State<SqlitePool>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Vec<ApiKey>>, AppError> {
    Ok(Json(store::list(&db, user.id).await?))
}

/// Makes an API key for the signed-in account.
#[utoipa::path(
    post,
    path = "/api/me/api-keys",
    operation_id = "create_api_key",
    tag = "api keys",
    security(("session" = [])),
    request_body = NewApiKey,
    responses(
        (status = CREATED, description = "The key, shown only now", body = CreatedApiKey),
        (status = UNAUTHORIZED, description = "No valid session: sign in", body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The account has as many keys as the server allows (`code`: `too_many_api_keys`)", body = Problem, content_type = "application/problem+json"),
        WriteProblems,
    ),
)]
pub async fn create(
    State(db): State<SqlitePool>,
    CurrentUser(user): CurrentUser,
    JsonBody(new): JsonBody<NewApiKey>,
) -> Result<(StatusCode, Json<CreatedApiKey>), AppError> {
    let name = check_name(&new.name)?;
    let created = store::create(&db, user.id, name, new.kind)
        .await?
        .ok_or(AppError::Conflict(Refusal::TooManyApiKeys))?;
    info!(api_key_id = created.details.id, kind = ?new.kind, "api key created");
    Ok((StatusCode::CREATED, Json(created)))
}

/// Revokes one of the signed-in account's API keys: it stops working at once.
#[utoipa::path(
    delete,
    path = "/api/me/api-keys/{id}",
    operation_id = "revoke_api_key",
    tag = "api keys",
    security(("session" = [])),
    params(("id" = i64, Path, description = "The key")),
    responses(
        (status = NO_CONTENT, description = "Revoked"),
        (status = FORBIDDEN, description = "Sent from another site's page (the cross-origin check)", body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such key, or not yours", body = Problem, content_type = "application/problem+json"),
        SessionProblems,
    ),
)]
pub async fn revoke(
    State(db): State<SqlitePool>,
    CurrentUser(user): CurrentUser,
    Id(id): Id,
) -> Result<StatusCode, AppError> {
    if !store::delete(&db, user.id, id).await? {
        return Err(AppError::NotFound);
    }
    info!(api_key_id = id, "api key revoked");
    Ok(StatusCode::NO_CONTENT)
}
