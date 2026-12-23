use std::path::Path;

use axum::{
    Router,
    body::Body,
    http::{HeaderValue, Response, StatusCode, header},
    middleware::map_response,
};
use tower_http::{
    services::{ServeDir, ServeFile, fs::ServeFileSystemResponseBody},
    set_header::{SetResponseHeader, SetResponseHeaderLayer},
};

/// Serves the built web app. Hashed files under `/assets` are cached for a
/// year; every other path, including the `index.html` fallback for client
/// routes, is revalidated on each load.
/// `Vary` is set by hand: ServeDir picks `.br` or `.gz` by Accept-Encoding but does not say so.
pub fn router(dist: &Path) -> Router {
    let assets = ServeDir::new(dist.join("assets"))
        .precompressed_br()
        .precompressed_gzip();
    let index = ServeFile::new(dist.join("index.html"))
        .precompressed_br()
        .precompressed_gzip();
    let app_shell = ServeDir::new(dist)
        .precompressed_br()
        .precompressed_gzip()
        .fallback(index);
    Router::new()
        .fallback_service(app_shell)
        .layer(map_response(without_date))
        .nest_service(
            "/assets",
            SetResponseHeader::overriding(assets, header::CACHE_CONTROL, cache_forever),
        )
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-cache"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::VARY,
            HeaderValue::from_static("accept-encoding"),
        ))
}

// With its date a browser would ask "newer than this?". After going back to an
// older release the answer is no, and it would keep the page whose files are gone.
async fn without_date(mut page: Response<Body>) -> Response<Body> {
    page.headers_mut().remove(header::LAST_MODIFIED);
    page
}

// A missing asset must not be cached for a year: a later deploy may add it.
fn cache_forever(response: &Response<ServeFileSystemResponseBody>) -> Option<HeaderValue> {
    let status = response.status();
    (status.is_success() || status == StatusCode::NOT_MODIFIED)
        .then(|| HeaderValue::from_static("public, max-age=31536000, immutable"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode, header},
        response::Response,
    };
    use tower::ServiceExt;

    use crate::{db, http::app, state::AppState};

    async fn get(path: &str) -> Response {
        let db = db::connect("sqlite::memory:").await.unwrap();
        let dist = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/web"));
        let request = Request::get(path).body(Body::empty()).unwrap();
        app(AppState::new(db, None), dist)
            .oneshot(request)
            .await
            .unwrap()
    }

    fn cache_control(response: &Response) -> &str {
        response.headers()[header::CACHE_CONTROL].to_str().unwrap()
    }

    #[tokio::test]
    async fn hashed_assets_are_immutable() {
        let response = get("/assets/app-3f2a.js").await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            cache_control(&response),
            "public, max-age=31536000, immutable"
        );
        assert_eq!(
            response.headers()[header::X_CONTENT_TYPE_OPTIONS],
            "nosniff"
        );
        assert_eq!(response.headers()[header::VARY], "accept-encoding");
    }

    #[tokio::test]
    async fn client_routes_get_index_revalidated() {
        let response = get("/trips/42").await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(cache_control(&response), "no-cache");
        assert!(!response.headers().contains_key(header::LAST_MODIFIED));
        let body = to_bytes(response.into_body(), 4096).await.unwrap();
        assert!(body.starts_with(b"<!doctype html>"));
    }

    #[tokio::test]
    async fn missing_asset_is_not_cached_forever() {
        let response = get("/assets/gone-0000.js").await;

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(cache_control(&response), "no-cache");
    }

    #[tokio::test]
    async fn unknown_api_paths_are_problems_not_the_app() {
        for path in ["/api", "/api/", "/api/nope"] {
            let response = get(path).await;

            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
            assert_eq!(cache_control(&response), "private", "{path}");
        }
    }
}
