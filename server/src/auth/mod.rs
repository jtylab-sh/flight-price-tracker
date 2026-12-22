//! Accounts, sessions and sign-in. One account in v0.1, created by the
//! first-run setup; every query still goes through a user id.

mod cookie;
pub(crate) mod current_user;
mod handlers;
mod me;
mod password;
mod reset;
mod secret;
mod session;
mod setup_code;
mod throttle;
mod user;

#[cfg(test)]
mod tests;

use axum::extract::DefaultBodyLimit;
use url::Url;
use utoipa_axum::{router::OpenApiRouter, routes};

pub use reset::reset_password;
use setup_code::SetupCode;
use throttle::Throttle;
pub use user::Locale;

use crate::state::AppState;

/// Auth bodies are a few short strings; a small limit keeps big ones from
/// costing memory before they are refused.
const BODY_LIMIT: usize = 4 * 1024;

pub struct Auth {
    pub setup_code: SetupCode,
    throttle: Throttle,
    /// Origin of `PUBLIC_URL`, trusted by the cross-origin check.
    pub public_origin: Option<String>,
}

impl Auth {
    pub fn new(public_url: Option<&Url>) -> Self {
        Self {
            setup_code: SetupCode::default(),
            throttle: Throttle::default(),
            public_origin: public_url.map(|url| url.origin().ascii_serialization()),
        }
    }
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handlers::status))
        .routes(routes!(handlers::setup))
        .routes(routes!(handlers::login))
        .routes(routes!(handlers::logout))
        .routes(routes!(me::update_me))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
}
