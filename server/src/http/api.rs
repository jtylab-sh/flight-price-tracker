use std::io::Write;

use axum::{
    Json, Router,
    http::{HeaderValue, header},
    routing::{any, get},
};
use sqlx::SqlitePool;
use tower_http::{compression::CompressionLayer, set_header::SetResponseHeaderLayer};
use utoipa::OpenApi;
use utoipa_axum::{router::OpenApiRouter, routes};

use super::health;
use crate::error::{AppError, BoxError};

#[derive(OpenApi)]
#[openapi(info(title = "Flight Price Tracker"))]
struct ApiDoc;

/// Documented routes and the OpenAPI description built from them.
fn documented() -> (Router<SqlitePool>, utoipa::openapi::OpenApi) {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(health::health))
        .split_for_parts()
}

/// Everything under `/api`: compressed, never cached by shared caches.
pub fn router(db: SqlitePool) -> Router {
    let (router, spec) = documented();
    let spec = Json(spec);
    let openapi = get(move || std::future::ready(spec.clone()));
    router
        .route("/api/openapi.json", openapi)
        .route("/api", any(not_found))
        .route("/api/", any(not_found))
        .route("/api/{*rest}", any(not_found))
        .layer(CompressionLayer::new())
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private"),
        ))
        .with_state(db)
}

async fn not_found() -> AppError {
    AppError::NotFound
}

pub fn write_spec(mut out: impl Write) -> Result<(), BoxError> {
    let json = documented().1.to_pretty_json()?;
    writeln!(out, "{json}")?;
    Ok(())
}
