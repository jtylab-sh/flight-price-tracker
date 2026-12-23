use axum::{Json, extract::State};
use serde::Deserialize;
use sqlx::SqlitePool;
use utoipa::ToSchema;

use super::{
    current_user::CurrentUser,
    user::{self, Locale, User},
};
use crate::{
    error::{AppError, Problem, WriteProblems},
    http::JsonBody,
};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AccountChanges {
    locale: Locale,
}

/// Changes the signed-in account's settings.
#[utoipa::path(
    patch,
    path = "/api/me",
    tag = "auth",
    security(("session" = [])),
    request_body = AccountChanges,
    responses(
        (status = OK, description = "The account as changed", body = User),
        (status = UNAUTHORIZED, description = "No valid session: sign in", body = Problem, content_type = "application/problem+json"),
        WriteProblems,
    ),
)]
pub async fn update_me(
    State(db): State<SqlitePool>,
    CurrentUser(user): CurrentUser,
    JsonBody(changes): JsonBody<AccountChanges>,
) -> Result<Json<User>, AppError> {
    Ok(Json(user::set_locale(&db, user.id, changes.locale).await?))
}
