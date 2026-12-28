use std::io::Write;

use axum::{
    Json, Router,
    extract::Request,
    http::{HeaderValue, header},
    middleware::{Next, from_fn, from_fn_with_state},
    response::Response,
    routing::{any, get},
};
use tower_http::compression::CompressionLayer;
use utoipa::{
    Modify, OpenApi,
    openapi::security::{ApiKey, ApiKeyValue, HttpAuthScheme, HttpBuilder, SecurityScheme},
};
use utoipa_axum::{router::OpenApiRouter, routes};

use super::{content_security, csrf, health};
use crate::{
    alerts, auth, describe,
    error::{AppError, BoxError},
    explore, mcp,
    state::AppState,
    trips,
};

#[derive(OpenApi)]
#[openapi(info(title = "Flight Price Tracker"), modifiers(&SignIns))]
struct ApiDoc;

/// The security schemes that protected endpoints name.
struct SignIns;

impl Modify for SignIns {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let cookie = ApiKeyValue::with_description(
            "__Host-fpt_session",
            "Set by sign-in. Named `fpt_session` when the app is served over plain HTTP.",
        );
        let key = HttpBuilder::new()
            .scheme(HttpAuthScheme::Bearer)
            .description(Some(
                "An API key of `/api/me/api-keys`, starting with `fpt_`. An operation names the \
            kind it takes: `read` (either kind) or `change`; the other operations answer any \
            key 403. A wrong or revoked key gets 401, and 429 after several.",
            ));
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme("session", SecurityScheme::ApiKey(ApiKey::Cookie(cookie)));
        components.add_security_scheme("apiKey", SecurityScheme::Http(key.build()));
    }
}

/// Documented routes and the OpenAPI description built from them.
fn documented() -> (Router<AppState>, utoipa::openapi::OpenApi) {
    let (router, mut spec) = OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(health::health))
        .merge(auth::routes())
        .merge(trips::routes())
        .merge(explore::routes())
        .merge(describe::routes())
        .merge(alerts::routes())
        .split_for_parts();
    auth::describe_keys(&mut spec);
    (router, spec)
}

/// Everything under `/api`: compressed, never cached by shared caches, closed
/// to cross-origin writes, and with nothing a browser may load.
pub fn router(state: AppState) -> Router {
    let (router, spec) = documented();
    let spec = Json(spec);
    let openapi = get(move || std::future::ready(spec.clone()));
    router
        .route("/api/openapi.json", openapi)
        .route("/api", any(not_found))
        .route("/api/", any(not_found))
        .route("/api/{*rest}", any(not_found))
        .method_not_allowed_fallback(async || AppError::MethodNotAllowed)
        .layer(from_fn_with_state(state.clone(), auth::admit_keys))
        // After the layer above: it takes keys only, and looks at them itself.
        .route(mcp::PATH, mcp::endpoint())
        .layer(from_fn_with_state(state.clone(), csrf::refuse_cross_origin))
        .layer(CompressionLayer::new())
        .layer(from_fn(cache_control))
        .layer(content_security::api())
        .with_state(state)
}

/// Shared caches keep no answer, and the browser none but those to reads: the
/// others can carry a secret that is shown once (a new API key, an invite's
/// token, a session cookie, a passkey's challenge).
async fn cache_control(request: Request, next: Next) -> Response {
    let read = request.method().is_safe();
    let mut response = next.run(request).await;
    let value = HeaderValue::from_static(if read { "private" } else { "no-store" });
    let headers = response.headers_mut();
    headers.entry(header::CACHE_CONTROL).or_insert(value);
    response
}

async fn not_found() -> AppError {
    AppError::NotFound
}

pub fn write_spec(mut out: impl Write) -> Result<(), BoxError> {
    let json = documented().1.to_pretty_json()?;
    writeln!(out, "{json}")?;
    Ok(())
}
