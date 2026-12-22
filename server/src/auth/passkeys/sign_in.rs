//! Signing in with a passkey, without a username: the WebAuthn
//! authentication ceremony for discoverable credentials.

use std::time::Instant;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use serde::{Deserialize, Serialize};
use tracing::{debug, info, warn};
use utoipa::ToSchema;
use webauthn_rs::prelude::PublicKeyCredential;
use webauthn_rs_proto::PublicKeyCredentialRequestOptions;

use super::{passkeys, store};
use crate::{
    auth::{cookie, handlers::SignedIn, session, throttle, user::User},
    error::{AppError, Problem, WriteProblems},
    http::JsonBody,
    state::AppState,
};

/// What the browser needs to ask for a passkey.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SignInChallenge {
    /// Sent back with the answer. It works once, for 5 minutes.
    ceremony_id: String,
    /// The WebAuthn `PublicKeyCredentialRequestOptionsJSON`, for
    /// `PublicKeyCredential.parseRequestOptionsFromJSON()`: any passkey of
    /// this server, with user verification.
    #[schema(value_type = Object)]
    options: PublicKeyCredentialRequestOptions,
}

// Not `Debug`: the credential is never logged.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PasskeySignIn {
    ceremony_id: String,
    /// What `navigator.credentials.get()` gave, as its `toJSON()`.
    #[schema(value_type = Object)]
    credential: PublicKeyCredential,
}

/// Starts a sign-in with a passkey.
#[utoipa::path(
    post,
    path = "/api/auth/passkey/challenge",
    operation_id = "passkey_sign_in_challenge",
    tag = "auth",
    responses(
        (status = OK, description = "The options for the browser", body = SignInChallenge),
        (status = FORBIDDEN, description = "Sent from another site's page (the cross-origin check)", body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Passkeys are off on this server; `code`: `passkeys_off`", body = Problem, content_type = "application/problem+json"),
        (status = INTERNAL_SERVER_ERROR, description = "Something broke on the server; its log says what", body = Problem, content_type = "application/problem+json"),
    ),
)]
pub async fn challenge(State(state): State<AppState>) -> Result<Json<SignInChallenge>, AppError> {
    let passkeys = passkeys(&state)?;
    let (challenge, authentication) = passkeys
        .webauthn
        .start_discoverable_authentication()
        .map_err(|error| AppError::Internal(error.into()))?;
    let ceremony_id = passkeys.sign_ins.start(authentication, Instant::now())?;
    Ok(Json(SignInChallenge {
        ceremony_id,
        options: challenge.public_key,
    }))
}

/// Signs in with the passkey the browser chose. Every failure gets the same
/// answer, so it does not tell whether an account or a passkey exists.
#[utoipa::path(
    post,
    path = "/api/auth/passkey",
    operation_id = "passkey_sign_in",
    tag = "auth",
    request_body = PasskeySignIn,
    responses(
        (status = OK, description = "The account, signed in", body = User, headers(("set-cookie" = String, description = "The session cookie"))),
        (status = UNAUTHORIZED, description = "The passkey was not accepted (the answer does not say why)", body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Passkeys are off on this server; `code`: `passkeys_off`", body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "Too many failed passkey sign-ins for this account", body = Problem, content_type = "application/problem+json",
            headers(("retry-after" = u64, description = "Seconds to wait"))),
        WriteProblems,
    ),
)]
pub async fn finish(
    State(state): State<AppState>,
    headers: HeaderMap,
    JsonBody(answer): JsonBody<PasskeySignIn>,
) -> Result<SignedIn, AppError> {
    let passkeys = passkeys(&state)?;
    let now = Instant::now();
    // A ceremony that is unknown, expired or pushed out by others, or a
    // passkey this server does not have, proves nothing about an account,
    // so it counts against none. Debug only: anyone can send these.
    let Some(ceremony) = passkeys.sign_ins.take(&answer.ceremony_id, now) else {
        debug!(reason = "unknown ceremony", "passkey sign-in failed");
        return Err(AppError::PasskeyRefused);
    };
    let key = match passkeys
        .webauthn
        .identify_discoverable_authentication(&answer.credential)
    {
        Ok((handle, credential_id)) => store::for_sign_in(&state.db, handle, credential_id).await?,
        Err(_) => None,
    };
    let Some(key) = key else {
        debug!(reason = "unknown passkey", "passkey sign-in failed");
        return Err(AppError::PasskeyRefused);
    };
    // Only a signature checked against one of the account's passkeys counts.
    let count = throttle::passkey(key.user.id);
    let throttle = &state.auth.throttle;
    throttle.attempt(&count, true, now).map_err(|retry_after| {
        warn!(
            user_id = key.user.id,
            retry_after_secs = retry_after.as_secs(),
            "passkey sign-in throttled"
        );
        AppError::Throttled { retry_after }
    })?;
    let result = passkeys
        .webauthn
        .finish_discoverable_authentication_v2(&answer.credential, ceremony, &key.passkey)
        .map_err(|error| {
            info!(user_id = key.user.id, error = %error, "passkey sign-in failed");
            AppError::PasskeyRefused
        })?;
    throttle.succeeded(&count);
    let mut passkey = key.passkey;
    let changed = passkey.update_credential(&result) == Some(true);
    // The use and the new session in one transaction: a passkey removed
    // before it signs nobody in, and its removal after it ends this session
    // with the account's others.
    let mut transaction = state.db.begin().await?;
    let changed = changed.then_some(&passkey);
    if !store::used(&mut transaction, key.passkey_id, changed).await? {
        debug!(reason = "passkey removed", "passkey sign-in failed");
        return Err(AppError::PasskeyRefused);
    }
    let token = session::create(&mut transaction, key.user.id).await?;
    transaction.commit().await?;
    info!(
        user_id = key.user.id,
        passkey_id = key.passkey_id,
        "signed in with a passkey"
    );
    Ok((
        StatusCode::OK,
        cookie::set(&headers, &token),
        Json(key.user),
    ))
}
