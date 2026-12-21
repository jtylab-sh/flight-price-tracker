//! The session cookie. Whether it is `Secure` is decided per sign-in, from
//! the `Origin` header the browser sends with every POST: a page served over
//! HTTPS gets `__Host-fpt_session` (Secure, bound to the exact host), a page
//! on plain HTTP (a LAN address) gets `fpt_session`, which a browser would
//! drop if it were Secure. This works with any reverse proxy and needs no
//! setting; a client that lies about its origin only breaks its own cookie.
//! When a proxy strips `Origin`, `Sec-Fetch-Site` stands in: browsers send it
//! only to secure origins.

use axum::http::{HeaderMap, HeaderName, header};

const SECURE_NAME: &str = "__Host-fpt_session";
const PLAIN_NAME: &str = "fpt_session";
/// The cookie outlives every session (400 days is the most browsers keep);
/// the server alone decides when a session ends.
const MAX_AGE_SECS: i64 = 400 * 24 * 3600;
const ATTRIBUTES: &str = "Path=/; HttpOnly; SameSite=Lax";

/// The cookie for a new session, for the page that signed in.
pub fn set(headers: &HeaderMap, token: &str) -> [(HeaderName, String); 1] {
    let https = match headers.get(header::ORIGIN) {
        Some(origin) => origin.as_bytes().starts_with(b"https://"),
        None => headers.contains_key("sec-fetch-site"),
    };
    let cookie = if https {
        format!("{SECURE_NAME}={token}; Max-Age={MAX_AGE_SECS}; {ATTRIBUTES}; Secure")
    } else {
        format!("{PLAIN_NAME}={token}; Max-Age={MAX_AGE_SECS}; {ATTRIBUTES}")
    };
    [(header::SET_COOKIE, cookie)]
}

/// Expires both names; the browser drops whichever it has.
pub fn clear() -> [(HeaderName, String); 2] {
    [
        (
            header::SET_COOKIE,
            format!("{PLAIN_NAME}=; Max-Age=0; {ATTRIBUTES}"),
        ),
        (
            header::SET_COOKIE,
            format!("{SECURE_NAME}=; Max-Age=0; {ATTRIBUTES}; Secure"),
        ),
    ]
}

/// The session token the browser sent. The `__Host-` cookie wins: only an
/// HTTPS page can have set it, while anyone on the network path of a plain
/// HTTP request could have planted the other.
pub fn token(headers: &HeaderMap) -> Option<&str> {
    value(headers, SECURE_NAME).or_else(|| value(headers, PLAIN_NAME))
}

fn value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(key, value)| *key == name && !value.is_empty())
        .map(|(_, value)| value)
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn headers(name: HeaderName, value: &'static str) -> HeaderMap {
        HeaderMap::from_iter([(name, HeaderValue::from_static(value))])
    }

    #[test]
    fn secure_only_for_https_pages() {
        let https = set(&headers(header::ORIGIN, "https://flights.example.com"), "t");
        assert!(https[0].1.starts_with("__Host-fpt_session=t;"));
        assert!(https[0].1.ends_with("; Secure"));
        let lan = set(&headers(header::ORIGIN, "http://192.168.1.5:8080"), "t");
        assert!(lan[0].1.starts_with("fpt_session=t;"));
        assert!(!lan[0].1.contains("Secure"));
        let fetch_site = HeaderName::from_static("sec-fetch-site");
        let stripped = set(&headers(fetch_site, "same-origin"), "t");
        assert!(stripped[0].1.ends_with("; Secure"));
    }

    #[test]
    fn the_host_cookie_wins() {
        let sent = "theme=dark; fpt_session=lan; __Host-fpt_session=tls";
        assert_eq!(token(&headers(header::COOKIE, sent)), Some("tls"));
        let lan_only = "theme=dark; fpt_session=lan";
        assert_eq!(token(&headers(header::COOKIE, lan_only)), Some("lan"));
    }
}
