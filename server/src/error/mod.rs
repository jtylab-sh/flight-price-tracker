use std::time::Duration;

use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::{IntoResponses, ToSchema};

mod codes;
mod refusal;
#[cfg(test)]
mod tests;

pub use codes::{Field, Rule, Violation};
pub use refusal::Refusal;

/// Errors that stop the process: startup, CLI commands.
pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// Every error a request handler can return.
// The messages are sent to clients, so they never include a cause.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("no such resource")]
    NotFound,
    #[error("this address does not take this method, `allow` says which it takes")]
    MethodNotAllowed,
    #[error("sign in first")]
    Unauthorized,
    #[error("wrong username or password")]
    BadCredentials,
    /// The same answer for every token that does not open an account:
    /// unknown, used, revoked or expired.
    #[error("the invite is not valid: it was used, revoked or has expired")]
    BadInvite,
    /// The same answer for every passkey sign-in that fails, whatever the
    /// reason.
    #[error("the passkey was not accepted")]
    PasskeyRefused,
    #[error("cross-origin request refused")]
    CrossOrigin,
    /// The same answer for every API key that does not work.
    #[error("no valid API key: it is missing, wrong or was revoked")]
    BadApiKey,
    #[error("API keys cannot do this: sign in to the app")]
    ClosedToKeys,
    #[error("this API key can only read")]
    ReadOnlyKey,
    #[error("only the admin can do this")]
    AdminOnly,
    #[error("the first account already exists")]
    SetupDone,
    #[error("too many failed attempts, try again later")]
    Throttled { retry_after: Duration },
    #[error("the setup code is wrong")]
    WrongSetupCode,
    #[error("the server is busy, try again in a moment")]
    Busy,
    #[error("{}", .0.message())]
    Conflict(Refusal),
    /// A service this request needs (a price source, the model that reads
    /// texts) is missing, failed or is held;
    /// `retry_after` when it is known when to try again.
    #[error("{detail}")]
    Unavailable {
        detail: &'static str,
        retry_after: Option<Duration>,
    },
    #[error("{}", .reason.message())]
    TooSoon {
        reason: Refusal,
        retry_after: Duration,
    },
    #[error("{0}")]
    Invalid(&'static str),
    /// Every rule the request broke.
    #[error("{}", codes::messages(.0))]
    Rules(Vec<Violation>),
    #[error("{detail}")]
    BadBody { status: StatusCode, detail: String },
    #[error("database error")]
    Database(#[from] sqlx::Error),
    #[error("internal error")]
    Internal(#[source] BoxError),
}

/// Error body, as in RFC 9457 (`application/problem+json`).
#[derive(Debug, Serialize, ToSchema)]
pub struct Problem {
    title: &'static str,
    status: u16,
    /// What went wrong, in English.
    detail: String,
    /// Why a valid request was refused, on a `409` or `429` of trips,
    /// their description, notifications and accounts.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Refusal)]
    code: Option<Refusal>,
    /// Every rule a request broke, on a `422` of trips, their
    /// description, settings and account usernames.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    errors: Vec<Violation>,
}

/// The problems every endpoint behind sign-in can answer, for the OpenAPI
/// description.
#[derive(IntoResponses)]
#[expect(dead_code, reason = "describes responses, never built")]
pub enum SessionProblems {
    /// No valid session: sign in.
    #[response(status = 401, content_type = "application/problem+json")]
    Unauthorized(Problem),
    /// Something broke on the server; its log says what.
    #[response(status = 500, content_type = "application/problem+json")]
    Internal(Problem),
}

/// The problems every JSON write endpoint can answer, for the OpenAPI
/// description.
#[derive(IntoResponses)]
#[expect(dead_code, reason = "describes responses, never built")]
pub enum WriteProblems {
    /// The body is not valid JSON.
    #[response(status = 400, content_type = "application/problem+json")]
    BadRequest(Problem),
    /// Sent from another site's page (the cross-origin check).
    #[response(status = 403, content_type = "application/problem+json")]
    CrossOrigin(Problem),
    /// The body took too long to arrive.
    #[response(status = 408, content_type = "application/problem+json")]
    TooSlow(Problem),
    /// The body is larger than the endpoint accepts.
    #[response(status = 413, content_type = "application/problem+json")]
    TooLarge(Problem),
    /// The body is not `application/json`.
    #[response(status = 415, content_type = "application/problem+json")]
    NotJson(Problem),
    /// The body does not match the schema, or values break rules (`errors` says which).
    #[response(status = 422, content_type = "application/problem+json")]
    Invalid(Problem),
    /// Something broke on the server; its log says what.
    #[response(status = 500, content_type = "application/problem+json")]
    Internal(Problem),
}

impl AppError {
    /// For saving a row whose only reference is to the request's account:
    /// without it, the admin removed the account during the request, and its
    /// session with it.
    pub fn of_account(error: sqlx::Error) -> Self {
        match &error {
            sqlx::Error::Database(cause) if cause.is_foreign_key_violation() => Self::Unauthorized,
            _ => Self::Database(error),
        }
    }

    fn status(&self) -> StatusCode {
        match self {
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            Self::Unauthorized
            | Self::BadCredentials
            | Self::BadInvite
            | Self::PasskeyRefused
            | Self::BadApiKey
            | Self::WrongSetupCode => StatusCode::UNAUTHORIZED,
            Self::CrossOrigin | Self::AdminOnly | Self::ClosedToKeys | Self::ReadOnlyKey => {
                StatusCode::FORBIDDEN
            }
            Self::SetupDone | Self::Conflict(_) => StatusCode::CONFLICT,
            Self::Throttled { .. } | Self::TooSoon { .. } => StatusCode::TOO_MANY_REQUESTS,
            Self::Invalid(_) | Self::Rules(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::BadBody { status, .. } => *status,
            Self::Busy | Self::Unavailable { .. } => StatusCode::SERVICE_UNAVAILABLE,
            Self::Database(_) | Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// Logs what is broken on the server; what a client did wrong is only
    /// answered.
    pub fn log(&self) {
        // A service that failed is logged where it failed, as a warning.
        if self.status().is_server_error() && !matches!(self, Self::Unavailable { .. }) {
            tracing::error!(error = ?self, "request failed");
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        self.log();
        let status = self.status();
        let retry_after = match &self {
            Self::Throttled { retry_after } | Self::TooSoon { retry_after, .. } => {
                Some(retry_after.as_millis().div_ceil(1000))
            }
            Self::Busy => Some(5),
            Self::Unavailable { retry_after, .. } => {
                retry_after.map(|wait| wait.as_millis().div_ceil(1000))
            }
            _ => None,
        };
        let challenge =
            matches!(self, Self::BadApiKey).then_some([(header::WWW_AUTHENTICATE, "Bearer")]);
        let detail = self.to_string();
        let (code, errors) = match self {
            Self::Conflict(reason) | Self::TooSoon { reason, .. } => (Some(reason), Vec::new()),
            Self::Rules(violations) => (None, violations),
            _ => (None, Vec::new()),
        };
        let problem = Problem {
            title: status.canonical_reason().unwrap_or_default(),
            status: status.as_u16(),
            detail,
            code,
            errors,
        };
        let content_type = [(header::CONTENT_TYPE, "application/problem+json")];
        let retry_after = retry_after.map(|seconds| [(header::RETRY_AFTER, seconds.to_string())]);
        (status, content_type, retry_after, challenge, Json(problem)).into_response()
    }
}
