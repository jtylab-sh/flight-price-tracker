//! Passkeys (WebAuthn, through webauthn-rs): a signed-in person adds them,
//! and anyone signs in with one without typing a username. The state of
//! each ceremony stays on the server, single use and short-lived. They need
//! `PUBLIC_URL`: its host name is the relying party id, its origin the only
//! one allowed.

mod ceremonies;
mod manage;
mod register;
mod sign_in;
mod store;

use axum::extract::DefaultBodyLimit;
use tracing::{info, warn};
use url::Url;
use utoipa_axum::{router::OpenApiRouter, routes};
use webauthn_rs::{
    Webauthn, WebauthnBuilder,
    prelude::{DiscoverableAuthentication, PasskeyRegistration},
};

use ceremonies::Ceremonies;

use crate::{
    error::{AppError, Refusal},
    state::AppState,
};

/// An answer from an authenticator is a few kilobytes at most.
const BODY_LIMIT: usize = 16 * 1024;

pub struct Passkeys {
    webauthn: Webauthn,
    registrations: Ceremonies<Registration>,
    sign_ins: Ceremonies<DiscoverableAuthentication>,
}

/// A passkey being added, and by whom.
struct Registration {
    user_id: i64,
    state: PasskeyRegistration,
}

impl Passkeys {
    /// Passkeys for the server at `public_url`; `None`, logged, when they
    /// cannot work there.
    pub fn new(public_url: Option<&Url>) -> Option<Self> {
        let hint = "set PUBLIC_URL to the server's https address";
        let Some(public_url) = public_url else {
            info!(hint, "passkeys are off: no PUBLIC_URL");
            return None;
        };
        let Some(rp_id) = relying_party(public_url) else {
            info!(
                hint,
                "passkeys are off: PUBLIC_URL is not https with a host name"
            );
            return None;
        };
        let origin = Url::parse(&public_url.origin().ascii_serialization()).ok()?;
        let webauthn = WebauthnBuilder::new(rp_id, &origin)
            .and_then(|builder| builder.rp_name("Flight Price Tracker").build());
        match webauthn {
            Ok(webauthn) => {
                info!(rp_id, "passkeys are on");
                Some(Self {
                    webauthn,
                    registrations: Ceremonies::default(),
                    sign_ins: Ceremonies::default(),
                })
            }
            Err(error) => {
                warn!(error = %error, "passkeys are off: PUBLIC_URL was refused");
                None
            }
        }
    }
}

/// The host name passkeys are bound to, if browsers allow passkeys at
/// `url`: https with a host name (not an IP address), or http://localhost
/// for development.
fn relying_party(url: &Url) -> Option<&str> {
    let host = url.domain()?;
    match url.scheme() {
        "https" => Some(host),
        "http" if host == "localhost" => Some(host),
        _ => None,
    }
}

/// The server's passkeys, or `409 passkeys_off`.
fn passkeys(state: &AppState) -> Result<&Passkeys, AppError> {
    state
        .auth
        .passkeys
        .as_ref()
        .ok_or(AppError::Conflict(Refusal::PasskeysOff))
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(manage::list, register::add))
        .routes(routes!(manage::rename, manage::remove))
        .routes(routes!(register::challenge))
        .routes(routes!(sign_in::challenge))
        .routes(routes!(sign_in::finish))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passkeys_need_https_and_a_host_name() {
        let rp = |url: &str| relying_party(&Url::parse(url).unwrap()).map(str::to_owned);
        let flights = Some("flights.example.com".to_owned());
        assert_eq!(rp("https://flights.example.com/app"), flights);
        assert_eq!(rp("http://localhost:8080"), Some("localhost".to_owned()));
        for off in [
            "http://flights.example.com",
            "http://192.168.1.5:8080",
            "https://192.168.1.5",
        ] {
            assert_eq!(rp(off), None, "{off}");
        }
    }
}
