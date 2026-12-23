//! Adding a passkey: the WebAuthn registration ceremony, for the signed-in
//! account only.

use std::time::Instant;

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use tracing::info;
use utoipa::ToSchema;
use webauthn_rs::prelude::RegisterPublicKeyCredential;
use webauthn_rs_proto::{PublicKeyCredentialCreationOptions, ResidentKeyRequirement};

use super::{Registration, passkeys, store, store::PasskeyInfo};
use crate::{
    auth::{check_name, current_user::CurrentUser},
    error::{AppError, Problem, SessionProblems, WriteProblems},
    http::JsonBody,
    state::AppState,
};

/// What the browser needs to make a passkey.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreationChallenge {
    /// Sent back with the new passkey. It works once, for 5 minutes.
    ceremony_id: String,
    /// The WebAuthn `PublicKeyCredentialCreationOptionsJSON`, for
    /// `PublicKeyCredential.parseCreationOptionsFromJSON()`: a discoverable
    /// credential with user verification, none of the account's passkeys
    /// again.
    #[schema(value_type = Object)]
    options: PublicKeyCredentialCreationOptions,
}

// Not `Debug`: the credential is never logged.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewPasskey {
    ceremony_id: String,
    /// 1 to 64 characters, trimmed, no control characters.
    name: String,
    /// What `navigator.credentials.create()` gave, as its `toJSON()`.
    #[schema(value_type = Object)]
    credential: RegisterPublicKeyCredential,
}

/// Starts adding a passkey to the signed-in account.
#[utoipa::path(
    post,
    path = "/api/me/passkeys/challenge",
    operation_id = "passkey_creation_challenge",
    tag = "passkeys",
    security(("session" = [])),
    responses(
        (status = OK, description = "The options for the browser", body = CreationChallenge),
        (status = FORBIDDEN, description = "Sent from another site's page (the cross-origin check)", body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Passkeys are off on this server; `code`: `passkeys_off`", body = Problem, content_type = "application/problem+json"),
        SessionProblems,
    ),
)]
pub async fn challenge(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<CreationChallenge>, AppError> {
    let passkeys = passkeys(&state)?;
    let handle = store::handle(&state.db, user.id).await?;
    let known = store::credential_ids(&state.db, user.id).await?;
    let (challenge, registration) = passkeys
        .webauthn
        .start_passkey_registration(handle, &user.username, &user.username, Some(known))
        .map_err(|error| AppError::Internal(error.into()))?;
    let mut options = challenge.public_key;
    require_discoverable(&mut options);
    let registration = Registration {
        user_id: user.id,
        state: registration,
    };
    let ceremony_id = passkeys.registrations.start(registration, Instant::now())?;
    Ok(Json(CreationChallenge {
        ceremony_id,
        options,
    }))
}

/// Saves the passkey the browser made, once the library has verified it
/// against the ceremony this account started.
#[utoipa::path(
    post,
    path = "/api/me/passkeys",
    operation_id = "add_passkey",
    tag = "passkeys",
    security(("session" = [])),
    request_body = NewPasskey,
    responses(
        (status = CREATED, description = "The passkey, saved", body = PasskeyInfo),
        (status = UNAUTHORIZED, description = "No valid session: sign in", body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Passkeys are off on this server; `code`: `passkeys_off`", body = Problem, content_type = "application/problem+json"),
        WriteProblems,
    ),
)]
pub async fn add(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    JsonBody(new): JsonBody<NewPasskey>,
) -> Result<(StatusCode, Json<PasskeyInfo>), AppError> {
    let passkeys = passkeys(&state)?;
    let name = check_name(&new.name)?;
    let registration = passkeys
        .registrations
        .take(&new.ceremony_id, Instant::now())
        .filter(|registration| registration.user_id == user.id)
        .ok_or(AppError::Invalid(
            "the passkey request expired or was used: start again",
        ))?;
    let passkey = passkeys
        .webauthn
        .finish_passkey_registration(&new.credential, &registration.state)
        .map_err(|error| {
            info!(error = %error, "passkey not added");
            AppError::Invalid("the passkey could not be verified")
        })?;
    let saved = store::add(&state.db, user.id, name, &passkey).await?;
    let saved = saved.ok_or(AppError::Invalid("this passkey was added already"))?;
    info!(passkey_id = saved.id, "passkey added");
    Ok((StatusCode::CREATED, Json(saved)))
}

/// webauthn-rs asks for a resident key only as "discouraged", but signing
/// in without a username needs a discoverable credential, so the browser is
/// asked for one. Only the request changes: what the answer must prove is
/// still decided and checked by the library.
fn require_discoverable(options: &mut PublicKeyCredentialCreationOptions) {
    if let Some(selection) = &mut options.authenticator_selection {
        selection.resident_key = Some(ResidentKeyRequirement::Required);
        selection.require_resident_key = true;
    }
}
