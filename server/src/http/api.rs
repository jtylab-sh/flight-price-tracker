use std::io::Write;

use axum::{
    Json, Router,
    http::{HeaderValue, header},
    middleware::from_fn_with_state,
    routing::{any, get},
};
use tower_http::{compression::CompressionLayer, set_header::SetResponseHeaderLayer};
use utoipa::{
    Modify, OpenApi,
    openapi::security::{ApiKey, ApiKeyValue, SecurityScheme},
};
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{csrf, health};
use crate::{
    alerts, auth,
    error::{AppError, BoxError},
    explore,
    state::AppState,
    trips,
};

#[derive(OpenApi)]
#[openapi(info(title = "Flight Price Tracker"), modifiers(&SessionCookie))]
struct ApiDoc;

/// The `session` security scheme that protected endpoints name.
struct SessionCookie;

impl Modify for SessionCookie {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let cookie = ApiKeyValue::with_description(
            "__Host-fpt_session",
            "Set by sign-in. Named `fpt_session` when the app is served over plain HTTP.",
        );
        let scheme = SecurityScheme::ApiKey(ApiKey::Cookie(cookie));
        openapi
            .components
            .get_or_insert_with(Default::default)
            .add_security_scheme("session", scheme);
    }
}

/// Documented routes and the OpenAPI description built from them.
fn documented() -> (Router<AppState>, utoipa::openapi::OpenApi) {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(health::health))
        .merge(auth::routes())
        .merge(trips::routes())
        .merge(explore::routes())
        .merge(alerts::routes())
        .split_for_parts()
}

/// Everything under `/api`: compressed, never cached by shared caches, and
/// closed to cross-origin writes.
pub fn router(state: AppState) -> Router {
    let (router, spec) = documented();
    let spec = Json(spec);
    let openapi = get(move || std::future::ready(spec.clone()));
    router
        .route("/api/openapi.json", openapi)
        .route("/api", any(not_found))
        .route("/api/", any(not_found))
        .route("/api/{*rest}", any(not_found))
        .layer(from_fn_with_state(state.clone(), csrf::refuse_cross_origin))
        .layer(CompressionLayer::new())
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private"),
        ))
        .with_state(state)
}

async fn not_found() -> AppError {
    AppError::NotFound
}

pub fn write_spec(mut out: impl Write) -> Result<(), BoxError> {
    let json = documented().1.to_pretty_json()?;
    writeln!(out, "{json}")?;
    Ok(())
}
