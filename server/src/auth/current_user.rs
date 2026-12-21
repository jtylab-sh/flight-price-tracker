use axum::{
    extract::{FromRequestParts, OptionalFromRequestParts},
    http::request::Parts,
};
use tracing::Span;

use super::{cookie, session, user::User};
use crate::{error::AppError, state::AppState};

/// The signed-in account. As an extractor it answers 401 without a valid
/// session; `Option<CurrentUser>` is for routes that work either way.
pub struct CurrentUser(pub User);

impl OptionalFromRequestParts<AppState> for CurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Option<Self>, AppError> {
        let Some(token) = cookie::token(&parts.headers) else {
            return Ok(None);
        };
        let user = session::user(&state.db, token).await?;
        if let Some(user) = &user {
            Span::current().record("user_id", user.id);
        }
        Ok(user.map(Self))
    }
}

impl FromRequestParts<AppState> for CurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        <Self as OptionalFromRequestParts<AppState>>::from_request_parts(parts, state)
            .await?
            .ok_or(AppError::Unauthorized)
    }
}
