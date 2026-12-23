use axum::{
    extract::{FromRequestParts, OptionalFromRequestParts},
    http::request::Parts,
};
use tracing::Span;

use super::{api_keys::KeyHolder, cookie, session, user::User};
use crate::{error::AppError, state::AppState};

/// The account a page of the web app shows, by its id. Tabs share the session
/// cookie: when another tab has signed someone else in, this page is refused
/// like one without a session, and neither reads nor changes their things.
const SHOWN_ACCOUNT: &str = "x-account-id";

/// The signed-in account, or the one an API key acts for (`api_keys` lets
/// keys through only where they may go). As an extractor it answers 401
/// without a valid session; `Option<CurrentUser>` is for routes that work
/// either way.
pub struct CurrentUser(pub User);

impl OptionalFromRequestParts<AppState> for CurrentUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Option<Self>, AppError> {
        if let Some(holder) = parts.extensions.get::<KeyHolder>() {
            return Ok(Some(Self(holder.user.clone())));
        }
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
        let current =
            <Self as OptionalFromRequestParts<AppState>>::from_request_parts(parts, state)
                .await?
                .ok_or(AppError::Unauthorized)?;
        match parts.headers.get(SHOWN_ACCOUNT) {
            Some(shown) if *shown != current.0.id.to_string() => Err(AppError::Unauthorized),
            _ => Ok(current),
        }
    }
}

/// A signed-in admin: 401 without a session, 403 for any other account.
pub struct Admin;

impl FromRequestParts<AppState> for Admin {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let CurrentUser(user) =
            <CurrentUser as FromRequestParts<AppState>>::from_request_parts(parts, state).await?;
        if user.is_admin {
            Ok(Self)
        } else {
            Err(AppError::AdminOnly)
        }
    }
}
