//! What a browser may load and run for the app's pages, and for an API answer
//! opened as a page.
//! `web/build/contentSecurity.test.ts` holds the hashes and the map's host
//! against the web app, and the browser check fails on anything refused.

use axum::http::{HeaderValue, header};
use tower_http::set_header::SetResponseHeaderLayer;

/// Sent with the web app's files too: the map's worker follows the policy
/// that came with its own file. A browser keeps that file for a year, so a new
/// host in `connect-src` needs a new name for the file as well.
const APP: &str = concat!(
    "default-src 'none'; ",
    // The hash is the inline script of `index.html`, which sets the theme.
    "script-src 'self' 'sha256-SSGmblh8lr96gjDKKLWS83kiQ1+3UVl1F7ggb+EjxPQ='; ",
    "worker-src 'self'; ",
    // The hashes are the two styles React Aria adds to the page: how a button
    // takes a touch, and no scrolling behind a dialog (Safari on iOS only).
    "style-src 'self' 'sha256-38RhXrc7EdReTKsOm23ZPOCUgniTUUcjky8QOOrQx6o=' ",
    "'sha256-gYiS/BvZvRcK27JIXTuwhZ3hs2+VJ1X+2gUlE+farlg='; ",
    "font-src 'self'; ",
    // The app has no pictures: this is the browser asking for `/favicon.ico`.
    "img-src 'self'; ",
    // The map's style, tiles, sprites and fonts (`web/src/ui/Globe/map.ts`).
    "connect-src 'self' https://tiles.openfreemap.org; ",
    "object-src 'none'; ",
    "base-uri 'none'; ",
    "form-action 'self'; ",
    "frame-ancestors 'none'",
);

/// JSON loads nothing.
const API: &str = "default-src 'none'; frame-ancestors 'none'";

pub fn app() -> SetResponseHeaderLayer<HeaderValue> {
    policy(APP)
}

pub fn api() -> SetResponseHeaderLayer<HeaderValue> {
    policy(API)
}

/// The first policy an answer gets stays: the API sets its own before the app's.
fn policy(value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::if_not_present(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(value),
    )
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use axum::{
        body::Body,
        http::{Request, header},
    };
    use tower::ServiceExt;

    use super::{API, APP};
    use crate::{db, http, state::AppState};

    async fn policies(path: &str) -> Vec<String> {
        let db = db::connect("sqlite::memory:").await.unwrap();
        let dist = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/web"));
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = http::app(AppState::new(db, None), dist)
            .oneshot(request)
            .await
            .unwrap();
        response
            .headers()
            .get_all(header::CONTENT_SECURITY_POLICY)
            .iter()
            .map(|value| value.to_str().unwrap().to_owned())
            .collect()
    }

    #[tokio::test]
    async fn pages_and_their_files_get_the_apps_policy() {
        for path in ["/", "/trips/42", "/assets/app-3f2a.js", "/assets/gone.js"] {
            assert_eq!(policies(path).await, [APP], "{path}");
        }
    }

    #[tokio::test]
    async fn api_answers_may_load_nothing() {
        for path in ["/api/health", "/api/trips", "/api/nope", "/api/mcp"] {
            assert_eq!(policies(path).await, [API], "{path}");
        }
    }

    /// What the app's policy may hold, and nothing else. The web app's test has
    /// the values of the hashes.
    #[test]
    fn the_apps_policy_is_no_wider_than_this() {
        let directives: Vec<Vec<&str>> = APP
            .split(';')
            .map(|directive| {
                let words = directive.split_whitespace();
                words
                    .map(|word| match word.strip_prefix("'sha256-") {
                        Some(_) => "a hash",
                        None => word,
                    })
                    .collect()
            })
            .collect();
        let expected: [&[&str]; 11] = [
            &["default-src", "'none'"],
            &["script-src", "'self'", "a hash"],
            &["worker-src", "'self'"],
            &["style-src", "'self'", "a hash", "a hash"],
            &["font-src", "'self'"],
            &["img-src", "'self'"],
            &["connect-src", "'self'", "https://tiles.openfreemap.org"],
            &["object-src", "'none'"],
            &["base-uri", "'none'"],
            &["form-action", "'self'"],
            &["frame-ancestors", "'none'"],
        ];
        assert_eq!(directives, expected);
    }

    #[test]
    fn the_apis_policy_allows_nothing() {
        assert_eq!(API, "default-src 'none'; frame-ancestors 'none'");
    }
}
