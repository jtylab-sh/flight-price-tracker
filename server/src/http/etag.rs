use axum::{
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::error::AppError;

/// `value` as JSON with an ETag, or 304 Not Modified when the request's
/// `If-None-Match` already names that ETag. The tag is weak: compression
/// changes the bytes, not the content.
pub fn json<T: Serialize>(request: &HeaderMap, value: &T) -> Result<Response, AppError> {
    let body = serde_json::to_vec(value).map_err(|error| AppError::Internal(error.into()))?;
    let digest: [u8; 32] = Sha256::digest(&body).into();
    let hex: String = digest[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let etag = HeaderValue::from_str(&format!("W/\"{hex}\""))
        .map_err(|error| AppError::Internal(error.into()))?;
    if matches(request, &etag) {
        return Ok((StatusCode::NOT_MODIFIED, [(header::ETAG, etag)]).into_response());
    }
    let content_type = HeaderValue::from_static("application/json");
    Ok((
        [(header::CONTENT_TYPE, content_type), (header::ETAG, etag)],
        body,
    )
        .into_response())
}

/// The weak comparison of RFC 9110: `W/` prefixes do not count.
fn matches(request: &HeaderMap, etag: &HeaderValue) -> bool {
    let ours = etag
        .as_bytes()
        .strip_prefix(b"W/")
        .unwrap_or(etag.as_bytes());
    request
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .any(|tag| tag == "*" || tag.trim_start_matches("W/").as_bytes() == ours)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_304_only_for_a_matching_tag() {
        let fresh = json(&HeaderMap::new(), &[1, 2]).unwrap();
        assert_eq!(fresh.status(), StatusCode::OK);
        let etag = fresh.headers()[header::ETAG].clone();
        assert!(etag.to_str().unwrap().starts_with("W/\""));

        let mut request = HeaderMap::new();
        let strong = etag.to_str().unwrap().trim_start_matches("W/");
        let list = format!("\"other\", {strong}");
        request.insert(header::IF_NONE_MATCH, HeaderValue::from_str(&list).unwrap());
        assert_eq!(
            json(&request, &[1, 2]).unwrap().status(),
            StatusCode::NOT_MODIFIED
        );
        assert_eq!(json(&request, &[1, 3]).unwrap().status(), StatusCode::OK);
    }
}
