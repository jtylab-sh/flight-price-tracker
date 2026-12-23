use std::time::Instant;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, HeaderName, StatusCode},
};
use serde::{Deserialize, Serialize};
use tracing::{info, warn};
use utoipa::ToSchema;

use super::{
    cookie,
    current_user::CurrentUser,
    password, session, throttle,
    user::{self, Locale, User},
};
use crate::{
    error::{AppError, Problem, WriteProblems},
    http::JsonBody,
    state::AppState,
};

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatus {
    /// True on a fresh install, until the first account is created.
    setup_required: bool,
    #[schema(required = true)]
    user: Option<User>,
    /// Whether signing in with a passkey is possible: `PUBLIC_URL` is set
    /// to the server's https address.
    passkeys: bool,
}

/// The first account, an admin.
// Not `Debug`, here and below, so a password cannot end up in a log.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewAccount {
    /// The one-time code the server logs at startup while it has no account.
    setup_code: String,
    username: String,
    password: String,
    locale: Locale,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Credentials {
    username: String,
    password: String,
}

pub type SignedIn = (StatusCode, [(HeaderName, String); 1], Json<User>);

/// Whether the first account still has to be created, who is signed in and
/// whether passkeys are on.
#[utoipa::path(
    get,
    path = "/api/auth/status",
    tag = "auth",
    security((), ("session" = [])),
    responses(
        (status = OK, description = "The status; `user` is null without a valid session", body = AuthStatus),
        (status = INTERNAL_SERVER_ERROR, description = "Something broke on the server; its log says what", body = Problem, content_type = "application/problem+json"),
    ),
)]
pub async fn status(
    State(state): State<AppState>,
    user: Option<CurrentUser>,
) -> Result<Json<AuthStatus>, AppError> {
    let setup_required = user.is_none() && !user::any_exists(&state.db).await?;
    let user = user.map(|CurrentUser(user)| user);
    Ok(Json(AuthStatus {
        setup_required,
        user,
        passkeys: state.auth.passkeys_on(),
    }))
}

/// Creates the first account, an admin, and signs it in. Needs the setup
/// code from the server's log; only works while no account exists.
#[utoipa::path(
    post,
    path = "/api/auth/setup",
    tag = "auth",
    request_body = NewAccount,
    responses(
        (status = CREATED, description = "The account, signed in", body = User, headers(("set-cookie" = String, description = "The session cookie"))),
        (status = UNAUTHORIZED, description = "The setup code is wrong", body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "Too many wrong setup codes", body = Problem, content_type = "application/problem+json",
            headers(("retry-after" = u64, description = "Seconds to wait"))),
        (status = CONFLICT, description = "An account exists already: sign in instead", body = Problem, content_type = "application/problem+json"),
        (status = SERVICE_UNAVAILABLE, description = "Too many passwords are being hashed; retry after `retry-after` seconds", body = Problem, content_type = "application/problem+json"),
        WriteProblems,
    ),
)]
pub async fn setup(
    State(state): State<AppState>,
    headers: HeaderMap,
    JsonBody(account): JsonBody<NewAccount>,
) -> Result<SignedIn, AppError> {
    let username = user::check_new_account(&account.username, &account.password)?;
    if user::any_exists(&state.db).await? {
        return Err(AppError::SetupDone);
    }
    // Wrong codes are throttled like passwords, and not logged one by one.
    let throttle = &state.auth.throttle;
    throttle
        .attempt(throttle::SETUP, true, Instant::now())
        .map_err(|retry_after| AppError::Throttled { retry_after })?;
    if !state.auth.setup_code.matches(&account.setup_code) {
        return Err(AppError::WrongSetupCode);
    }
    throttle.succeeded(throttle::SETUP);
    let password_hash = password::hash(account.password).await?;
    let user = user::create_first_admin(&state.db, username, &password_hash, account.locale)
        .await?
        .ok_or(AppError::SetupDone)?;
    state.auth.setup_code.retire();
    info!(user_id = user.id, "admin account created");
    sign_in(&state, &headers, user, StatusCode::CREATED).await
}

/// Signs in with a username and password.
#[utoipa::path(
    post,
    path = "/api/auth/login",
    tag = "auth",
    request_body = Credentials,
    responses(
        (status = OK, description = "The account, signed in", body = User, headers(("set-cookie" = String, description = "The session cookie"))),
        (status = UNAUTHORIZED, description = "Wrong username or password (the answer does not say which)", body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "Too many failed sign-ins for this username", body = Problem, content_type = "application/problem+json",
            headers(("retry-after" = u64, description = "Seconds to wait"))),
        (status = SERVICE_UNAVAILABLE, description = "Too many passwords are being checked; retry after `retry-after` seconds", body = Problem, content_type = "application/problem+json"),
        WriteProblems,
    ),
)]
pub async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    JsonBody(credentials): JsonBody<Credentials>,
) -> Result<SignedIn, AppError> {
    let username = user::check_username(&credentials.username)?;
    // The attempt counts as failed until the password proves right, so it is
    // made only once the password can be checked: a sign-in answered "busy"
    // costs nothing, and right ones at the same moment do not add up.
    let turn = password::turn().await?;
    let stored = user::find_by_username(&state.db, username).await?;
    let hash = stored.as_ref().map(|stored| stored.password_hash.clone());
    // An account's failures belong to its stored hash: a reset, done by
    // another process, changes the hash and so ends the wait.
    let count = hash.as_deref().unwrap_or(username);
    state
        .auth
        .throttle
        .attempt(count, hash.is_some(), Instant::now())
        .map_err(|retry_after| {
            warn!(
                retry_after_secs = retry_after.as_secs(),
                "sign-in throttled"
            );
            AppError::Throttled { retry_after }
        })?;
    let (valid, turn) = password::verify(turn, credentials.password, hash.clone()).await?;
    // The username is not logged: people sometimes type their password there.
    let Some(stored) = stored.filter(|_| valid) else {
        info!("sign-in failed");
        return Err(AppError::BadCredentials);
    };
    state.auth.throttle.succeeded(count);
    drop(turn);
    info!(user_id = stored.user.id, "signed in");
    sign_in(&state, &headers, stored.user, StatusCode::OK).await
}

/// Ends the session of this browser.
#[utoipa::path(
    post,
    path = "/api/auth/logout",
    tag = "auth",
    security((), ("session" = [])),
    responses(
        (status = NO_CONTENT, description = "Signed out (also when no session was open)", headers(("set-cookie" = String, description = "Clears the session cookie"))),
        (status = FORBIDDEN, description = "Sent from another site's page", body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, description = "Something broke on the server; its log says what", body = Problem, content_type = "application/problem+json"),
    ),
)]
pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<(StatusCode, [(HeaderName, String); 2]), AppError> {
    if let Some(token) = cookie::token(&headers) {
        session::delete(&state.db, token).await?;
    }
    Ok((StatusCode::NO_CONTENT, cookie::clear()))
}

pub async fn sign_in(
    state: &AppState,
    headers: &HeaderMap,
    user: User,
    status: StatusCode,
) -> Result<SignedIn, AppError> {
    let token = session::create(&mut *state.db.acquire().await?, user.id).await?;
    Ok((status, cookie::set(headers, &token), Json(user)))
}
