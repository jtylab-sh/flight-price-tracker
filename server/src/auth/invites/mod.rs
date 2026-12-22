//! Invites: sign-up is closed, and the admin makes a link for each person
//! who may create an account. Single use, it expires and can be revoked.

mod store;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use time::OffsetDateTime;
use tracing::{debug, info};
use utoipa::ToSchema;

use super::{
    current_user::Admin,
    handlers::{SignedIn, sign_in},
    password,
    user::{self, Locale, User},
};
use crate::{
    error::{AppError, Problem, Refusal, SessionProblems, WriteProblems},
    http::{Id, JsonBody},
    state::AppState,
};

/// An invite that can still be used.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Invite {
    id: i64,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
}

/// A new invite with its token, answered only once.
#[derive(Serialize, ToSchema)]
pub struct NewInvite {
    #[serde(flatten)]
    invite: Invite,
    /// The secret of the link. Put it in the link's fragment (after `#`),
    /// which browsers never send to a server, so it stays out of logs.
    token: String,
}

/// An account made with an invite.
// Not `Debug`, so the password and the token cannot end up in a log.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InvitedAccount {
    /// The invite's token.
    token: String,
    username: String,
    password: String,
    locale: Locale,
}

/// The invites that can still be used, oldest first. Admin only.
#[utoipa::path(
    get,
    path = "/api/invites",
    operation_id = "list_invites",
    tag = "accounts",
    security(("session" = [])),
    responses(
        (status = OK, description = "The pending invites", body = [Invite]),
        (status = FORBIDDEN, description = "Not the admin", body = Problem, content_type = "application/problem+json"),
        SessionProblems,
    ),
)]
pub async fn list(State(db): State<SqlitePool>, _: Admin) -> Result<Json<Vec<Invite>>, AppError> {
    Ok(Json(store::pending(&db).await?))
}

/// Makes an invite for one person, valid for 7 days. Admin only.
#[utoipa::path(
    post,
    path = "/api/invites",
    operation_id = "create_invite",
    tag = "accounts",
    security(("session" = [])),
    responses(
        (status = CREATED, description = "The invite and its token, shown only now", body = NewInvite),
        (status = FORBIDDEN, description = "Not the admin, or sent from another site's page (the cross-origin check)", body = Problem, content_type = "application/problem+json"),
        SessionProblems,
    ),
)]
pub async fn create(
    State(db): State<SqlitePool>,
    _: Admin,
) -> Result<(StatusCode, Json<NewInvite>), AppError> {
    let (invite, token) = store::create(&db).await?;
    info!(invite_id = invite.id, "invite created");
    Ok((StatusCode::CREATED, Json(NewInvite { invite, token })))
}

/// Revokes an invite: its link stops working. Admin only.
#[utoipa::path(
    delete,
    path = "/api/invites/{id}",
    operation_id = "revoke_invite",
    tag = "accounts",
    security(("session" = [])),
    params(("id" = i64, Path, description = "The invite")),
    responses(
        (status = NO_CONTENT, description = "Revoked"),
        (status = FORBIDDEN, description = "Not the admin, or sent from another site's page (the cross-origin check)", body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such invite: used, revoked or swept after it expired", body = Problem, content_type = "application/problem+json"),
        SessionProblems,
    ),
)]
pub async fn revoke(
    State(db): State<SqlitePool>,
    _: Admin,
    Id(id): Id,
) -> Result<StatusCode, AppError> {
    if !store::revoke(&db, id).await? {
        return Err(AppError::NotFound);
    }
    info!(invite_id = id, "invite revoked");
    Ok(StatusCode::NO_CONTENT)
}

/// Creates an account with an invite, with the same rules as the admin's,
/// and signs it in. The invite is used up.
#[utoipa::path(
    post,
    path = "/api/auth/accept-invite",
    operation_id = "accept_invite",
    tag = "auth",
    request_body = InvitedAccount,
    responses(
        (status = CREATED, description = "The account, signed in", body = User, headers(("set-cookie" = String, description = "The session cookie"))),
        (status = UNAUTHORIZED, description = "The invite does not work: unknown, used, revoked or expired (the answer does not say which)", body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Another account has this username; `code`: `username_taken`", body = Problem, content_type = "application/problem+json"),
        (status = SERVICE_UNAVAILABLE, description = "Too many passwords are being hashed; retry after `retry-after` seconds", body = Problem, content_type = "application/problem+json"),
        WriteProblems,
    ),
)]
pub async fn accept(
    State(state): State<AppState>,
    headers: HeaderMap,
    JsonBody(account): JsonBody<InvitedAccount>,
) -> Result<SignedIn, AppError> {
    let username = user::check_new_account(&account.username, &account.password)?;
    // Not throttled: a token has 256 random bits, so guessing gets nowhere,
    // and a shared count would let anyone hold back a real invitee. Debug
    // only, so made-up tokens cannot fill the log.
    if !store::is_open(&state.db, &account.token).await? {
        debug!("invite refused");
        return Err(AppError::BadInvite);
    }
    // Only someone holding a valid invite learns that a username is taken.
    if user::username_taken(&state.db, username).await? {
        return Err(AppError::Conflict(Refusal::UsernameTaken));
    }
    let password_hash = password::hash(account.password).await?;
    let user = store::open_account(
        &state.db,
        &account.token,
        username,
        &password_hash,
        account.locale,
    )
    .await?
    .ok_or(AppError::Conflict(Refusal::UsernameTaken))?;
    info!(user_id = user.id, "account created from an invite");
    sign_in(&state, &headers, user, StatusCode::CREATED).await
}
