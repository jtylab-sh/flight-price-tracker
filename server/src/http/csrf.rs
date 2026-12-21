use axum::{
    extract::{Request, State},
    http::{HeaderMap, Method, header},
    middleware::Next,
    response::Response,
};
use tracing::warn;

use crate::{error::AppError, state::AppState};

/// Refuses state-changing requests that a browser sent on behalf of another
/// site. The same check as Go's `http.CrossOriginProtection`: fetch metadata
/// first, then `Origin` against `Host` (fetch metadata is not sent over plain
/// HTTP). Requests without either header do not come from a browser, so
/// they cannot be forged by one.
pub async fn refuse_cross_origin(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let host = request
        .uri()
        .authority()
        .map(|authority| authority.as_str());
    let public_origin = state.auth.public_origin.as_deref();
    if is_allowed(request.method(), request.headers(), host, public_origin) {
        Ok(next.run(request).await)
    } else {
        warn!("cross-origin request refused");
        Err(AppError::CrossOrigin)
    }
}

/// `authority` is the request target's, for HTTP/2 where there is no `Host`.
fn is_allowed(
    method: &Method,
    headers: &HeaderMap,
    authority: Option<&str>,
    public_origin: Option<&str>,
) -> bool {
    if method.is_safe() {
        return true;
    }
    match header_str(headers, "sec-fetch-site") {
        Some("same-origin" | "none") => return true,
        Some(_) => return false,
        None => {}
    }
    let Some(origin) = header_str(headers, header::ORIGIN.as_str()) else {
        return true;
    };
    let host = header_str(headers, header::HOST.as_str()).or(authority);
    public_origin == Some(origin)
        || origin.split_once("://").map(|(_, origin_host)| origin_host) == host
}

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn allowed(method: Method, headers: &[(&'static str, &'static str)]) -> bool {
        let mut map = HeaderMap::new();
        for (name, value) in headers {
            map.insert(*name, HeaderValue::from_static(value));
        }
        is_allowed(&method, &map, None, Some("https://flights.example.com"))
    }

    #[test]
    fn reads_are_always_allowed() {
        assert!(allowed(Method::GET, &[("sec-fetch-site", "cross-site")]));
    }

    #[test]
    fn fetch_metadata_decides_when_present() {
        assert!(allowed(Method::POST, &[("sec-fetch-site", "same-origin")]));
        assert!(!allowed(Method::POST, &[("sec-fetch-site", "same-site")]));
        assert!(!allowed(Method::PATCH, &[("sec-fetch-site", "cross-site")]));
    }

    #[test]
    fn origin_must_match_host_or_public_url() {
        let lan = [
            ("origin", "http://192.168.1.5:8080"),
            ("host", "192.168.1.5:8080"),
        ];
        assert!(allowed(Method::POST, &lan));
        let proxied = [
            ("origin", "https://flights.example.com"),
            ("host", "fpt:8080"),
        ];
        assert!(allowed(Method::POST, &proxied));
        let forged = [
            ("origin", "http://evil.example"),
            ("host", "192.168.1.5:8080"),
        ];
        assert!(!allowed(Method::POST, &forged));
    }

    #[test]
    fn requests_without_browser_headers_pass() {
        assert!(allowed(Method::POST, &[]));
    }
}
