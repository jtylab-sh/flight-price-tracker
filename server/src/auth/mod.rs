//! Accounts, sessions and sign-in. The first account, made by the first-run
//! setup, is the admin; the admin invites everyone else. Every query goes
//! through a user id.

mod cookie;
pub(crate) mod current_user;
mod handlers;
mod invites;
mod me;
mod passkeys;
mod password;
mod reset;
mod secret;
mod session;
mod setup_code;
mod throttle;
mod user;
mod users;

#[cfg(test)]
mod tests;

use axum::extract::DefaultBodyLimit;
use url::Url;
use utoipa_axum::{router::OpenApiRouter, routes};

use passkeys::Passkeys;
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
    /// None when passkeys are off (no `PUBLIC_URL`, or not https).
    passkeys: Option<Passkeys>,
}

impl Auth {
    pub fn new(public_url: Option<&Url>) -> Self {
        Self {
            setup_code: SetupCode::default(),
            throttle: Throttle::default(),
            public_origin: public_url.map(|url| url.origin().ascii_serialization()),
            passkeys: Passkeys::new(public_url),
        }
    }

    /// Whether people can add passkeys and sign in with them.
    pub fn passkeys_on(&self) -> bool {
        self.passkeys.is_some()
    }
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handlers::status))
        .routes(routes!(handlers::setup))
        .routes(routes!(handlers::login))
        .routes(routes!(handlers::logout))
        .routes(routes!(me::update_me))
        .routes(routes!(invites::accept))
        .routes(routes!(invites::list, invites::create))
        .routes(routes!(invites::revoke))
        .routes(routes!(users::list))
        .routes(routes!(users::remove))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .merge(passkeys::routes())
}
