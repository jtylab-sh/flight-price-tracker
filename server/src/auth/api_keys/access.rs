//! What a request with an API key may call. Endpoints are closed to keys
//! until they are listed here; the OpenAPI description says the same.

use std::time::Instant;

use axum::{
    extract::{FromRequestParts, MatchedPath, Request, State},
    http::{HeaderMap, Method, header, request::Parts},
    middleware::Next,
    response::Response,
};
use tracing::{Span, debug, info};
use utoipa::openapi::{OpenApi, SecurityRequirement};

use super::{
    KeyKind,
    store::{self, PREFIX},
};
use crate::{
    auth::{throttle, user::User},
    error::AppError,
    state::AppState,
};

/// The trips and what it takes to read and fill them in. The account, its
/// settings, where its alerts go and deleting stay with a sign-in, and so
/// does Explore: nothing limits how often one person makes it call its
/// source, and a script in a loop would.
const OPEN_TO_KEYS: [(Method, &str, KeyKind); 10] = [
    (Method::GET, "/api/health", KeyKind::Read),
    (Method::GET, "/api/openapi.json", KeyKind::Read),
    (Method::GET, "/api/server", KeyKind::Read),
    (Method::GET, "/api/airlines", KeyKind::Read),
    (Method::GET, "/api/me/blocked-airlines", KeyKind::Read),
    (Method::GET, "/api/trips", KeyKind::Read),
    (Method::GET, "/api/trips/{id}", KeyKind::Read),
    (Method::POST, "/api/trips", KeyKind::Change),
    (Method::PATCH, "/api/trips/{id}", KeyKind::Change),
    (Method::POST, "/api/trips/{id}/check", KeyKind::Change),
];

/// Who a request with a key acts for, and what the key may do.
/// `CurrentUser` finds it in the request's extensions.
#[derive(Clone)]
pub struct KeyHolder {
    pub user: User,
    pub kind: KeyKind,
}

/// Lets a request with a key through to what the key may call, as the key's
/// person; its cookies no longer count. Requests without a key pass as they
/// are.
pub async fn admit(
    State(state): State<AppState>,
    path: MatchedPath,
    mut request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let Some(key) = sent_key(request.headers()) else {
        return Ok(next.run(request).await);
    };
    let holder = holder(&state, key).await?;
    let needed = OPEN_TO_KEYS
        .iter()
        .find(|(method, open, _)| method == request.method() && *open == path.as_str())
        .map(|(.., kind)| *kind)
        .ok_or(AppError::ClosedToKeys)?;
    if holder.kind < needed {
        return Err(AppError::ReadOnlyKey);
    }
    request.extensions_mut().insert(holder);
    Ok(next.run(request).await)
}

/// The holder of the request's key, for the MCP endpoint, which takes
/// nothing else: 401 without a key that works.
impl FromRequestParts<AppState> for KeyHolder {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let key = sent_key(&parts.headers).ok_or(AppError::BadApiKey)?;
        holder(state, key).await
    }
}

async fn holder(state: &AppState, key: &str) -> Result<KeyHolder, AppError> {
    let Some(holder) = store::holder(&state.db, key).await? else {
        return Err(refuse_unknown(state));
    };
    Span::current().record("user_id", holder.user.id);
    Ok(holder)
}

/// The API key of the request. Other bearer tokens are none of ours: a
/// proxy in front may add its own to a browser's requests.
fn sent_key(headers: &HeaderMap) -> Option<&str> {
    let (scheme, token) = headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .split_once(' ')?;
    let token = token.trim();
    (scheme.eq_ignore_ascii_case("bearer") && token.starts_with(PREFIX)).then_some(token)
}

/// Wrong and revoked keys share one count, looked at only after the key was
/// not found: with 256 random bits a key cannot be guessed, so the wait is
/// there to slow a flood, and must not hold back anyone's working key. The
/// flood itself is logged at debug, so it cannot fill the log.
fn refuse_unknown(state: &AppState) -> AppError {
    let throttle = &state.auth.throttle;
    match throttle.attempt(throttle::API_KEYS, true, Instant::now()) {
        Ok(()) => {
            info!("api key refused");
            AppError::BadApiKey
        }
        Err(retry_after) => {
            let retry_after_secs = retry_after.as_secs();
            debug!(retry_after_secs, "wrong api keys throttled");
            AppError::Throttled { retry_after }
        }
    }
}

/// Names the `apiKey` scheme, with the kind it takes, on every operation
/// that is open to keys.
pub fn describe(spec: &mut OpenApi) {
    for (method, path, kind) in &OPEN_TO_KEYS {
        let operation = spec.paths.paths.get_mut(*path).and_then(|item| {
            match *method {
                Method::GET => &mut item.get,
                Method::POST => &mut item.post,
                _ => &mut item.patch,
            }
            .as_mut()
        });
        let role = match kind {
            KeyKind::Read => "read",
            KeyKind::Change => "change",
        };
        // Without `security` it is public: no key needed.
        if let Some(security) = operation.and_then(|operation| operation.security.as_mut()) {
            security.push(SecurityRequirement::new("apiKey", [role]));
        }
    }
}
