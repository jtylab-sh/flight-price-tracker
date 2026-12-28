mod api_keys;
mod invites;
mod isolation;
mod passkeys;
mod secrets;
mod sign_in;
mod users;

use std::path::Path;

use axum::{
    Router,
    body::Body,
    http::{StatusCode, header},
    response::Response,
};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tower::ServiceExt;
use url::Url;

use super::check_name;
use crate::{
    db,
    http::app,
    state::AppState,
    testing::{PASSWORD, body_json, request, send, session_cookie},
};

/// A fresh install and its setup code.
async fn new_app() -> (Router, String) {
    let (app, _, code) = fresh(None).await;
    (app, code)
}

/// A fresh install at `public_url`, its database and its setup code.
async fn fresh(public_url: Option<&str>) -> (Router, SqlitePool, String) {
    let db = db::connect("sqlite::memory:").await.unwrap();
    let public_url = public_url.map(|url| Url::parse(url).unwrap());
    let state = AppState::new(db.clone(), public_url.as_ref());
    let code = state.auth.setup_code.offer(&db).await.unwrap().unwrap();
    (app(state, Path::new("missing")), db, code)
}

/// A server at `public_url` set up by Ada, its admin, signed in: her cookie.
async fn with_admin(public_url: Option<&str>) -> (Router, SqlitePool, String) {
    let (app, db, code) = fresh(public_url).await;
    let response = set_up(&app, &code).await;
    assert_eq!(response.status(), StatusCode::CREATED);
    let cookie = session_cookie(&response);
    (app, db, cookie)
}

async fn status(app: &Router, cookie: &str) -> Value {
    body_json(send(app, "GET", "/api/auth/status", cookie, Value::Null).await).await
}

fn account(code: &str) -> Value {
    json!({ "setupCode": code, "username": "Ada", "password": PASSWORD, "locale": "it" })
}

async fn set_up(app: &Router, code: &str) -> Response {
    send(app, "POST", "/api/auth/setup", "", account(code)).await
}

async fn log_in(app: &Router, username: &str, password: &str) -> Response {
    let credentials = json!({ "username": username, "password": password });
    send(app, "POST", "/api/auth/login", "", credentials).await
}

#[tokio::test]
async fn setup_needs_the_code_and_works_exactly_once() {
    let (app, code) = new_app().await;
    let fresh = json!({ "setupRequired": true, "user": null, "passkeys": false });
    assert_eq!(status(&app, "").await, fresh);
    let wrong = set_up(&app, "0000-0000-0000-0000").await;
    assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);

    let first = set_up(&app, &code.to_uppercase().replace('-', " ")).await;
    assert_eq!(first.status(), StatusCode::CREATED);
    let signed_in = status(&app, &session_cookie(&first)).await;
    let admin = json!({ "id": 1, "username": "Ada", "isAdmin": true, "locale": "it" });
    let expected = json!({ "setupRequired": false, "user": admin, "passkeys": false });
    assert_eq!(signed_in, expected);
    // A new account leaves out the airlines of every safety list.
    let path = "/api/me/blocked-airlines";
    let blocked = send(&app, "GET", path, &session_cookie(&first), Value::Null).await;
    let lists = &body_json(blocked).await["safetyLists"];
    assert_eq!(lists[0]["id"], "eu");
    assert_eq!(lists[0]["on"], true);

    assert_eq!(set_up(&app, &code).await.status(), StatusCode::CONFLICT);
    let signed_out = json!({ "setupRequired": false, "user": null, "passkeys": false });
    assert_eq!(status(&app, "").await, signed_out);
}

#[tokio::test]
async fn login_needs_the_right_password_and_logout_ends_the_session() {
    let (app, code) = new_app().await;
    set_up(&app, &code).await;
    let wrong = log_in(&app, "ada", "not the password").await;
    assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
    assert!(!wrong.headers().contains_key(header::SET_COOKIE));

    let right = log_in(&app, " ada", PASSWORD).await;
    assert_eq!(right.status(), StatusCode::OK);
    let cookie = session_cookie(&right);
    let english = json!({ "locale": "en" });
    let changed = send(&app, "PATCH", "/api/me", &cookie, english.clone()).await;
    assert_eq!(changed.status(), StatusCode::OK);
    assert_eq!(status(&app, &cookie).await["user"]["locale"], "en");

    let logout = send(&app, "POST", "/api/auth/logout", &cookie, Value::Null).await;
    assert_eq!(logout.status(), StatusCode::NO_CONTENT);
    let after = send(&app, "PATCH", "/api/me", &cookie, english).await;
    assert_eq!(after.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn unknown_user_and_wrong_password_answer_alike() {
    let (app, code) = new_app().await;
    set_up(&app, &code).await;
    let unknown = log_in(&app, "nobody", PASSWORD).await;
    let wrong = log_in(&app, "ada", "not the password").await;

    assert_eq!(unknown.status(), wrong.status());
    assert_eq!(body_json(unknown).await, body_json(wrong).await);
}

#[tokio::test]
async fn protected_routes_need_a_session() {
    let (app, code) = new_app().await;
    set_up(&app, &code).await;
    for cookie in ["", "fpt_session=forged", "__Host-fpt_session=forged"] {
        let response = send(&app, "PATCH", "/api/me", cookie, json!({ "locale": "en" })).await;

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{cookie}");
        let content_type = &response.headers()[header::CONTENT_TYPE];
        assert_eq!(content_type, "application/problem+json");
    }
}

#[tokio::test]
async fn a_page_that_shows_another_account_is_refused() {
    let (app, code) = new_app().await;
    let cookie = session_cookie(&set_up(&app, &code).await);
    let id = status(&app, &cookie).await["user"]["id"].to_string();
    for (shown, answer) in [
        (id.as_str(), StatusCode::OK),
        ("999", StatusCode::UNAUTHORIZED),
        ("", StatusCode::UNAUTHORIZED),
    ] {
        for (method, path, body) in [
            ("GET", "/api/trips", ""),
            ("GET", "/api/users", ""),
            ("PATCH", "/api/me", r#"{"locale":"en"}"#),
        ] {
            let request = request(method, path, &cookie)
                .header("x-account-id", shown)
                .body(Body::from(body))
                .unwrap();
            let response = app.clone().oneshot(request).await.unwrap();
            assert_eq!(response.status(), answer, "{method} {path} as {shown:?}");
        }
    }
}

#[tokio::test]
async fn cross_site_sign_in_and_setup_are_refused() {
    let (app, code) = new_app().await;
    let credentials = json!({ "username": "ada", "password": PASSWORD });
    for (path, body) in [
        ("/api/auth/setup", account(&code)),
        ("/api/auth/login", credentials),
    ] {
        let request = request("POST", path, "")
            .header("sec-fetch-site", "cross-site")
            .header(header::ORIGIN, "https://evil.example")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = app.clone().oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{path}");
    }
    assert_eq!(status(&app, "").await["setupRequired"], true);
}

#[tokio::test]
async fn usernames_over_64_characters_or_with_control_characters_are_refused_first() {
    let (app, _) = new_app().await;
    // A control character could name one of the throttle's own counts.
    for username in ["a".repeat(65), "\0invite".to_owned()] {
        let response = log_in(&app, &username, PASSWORD).await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}

#[tokio::test]
async fn repeated_wrong_passwords_are_throttled() {
    let (app, code) = new_app().await;
    set_up(&app, &code).await;
    for _ in 0..5 {
        let response = log_in(&app, "ada", "not the password").await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    let throttled = log_in(&app, "ada", PASSWORD).await;
    assert_eq!(throttled.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(throttled.headers()[header::RETRY_AFTER], "30");
}

#[tokio::test]
async fn passkeys_are_off_without_an_https_public_url() {
    for public_url in [None, Some("http://192.168.1.5:8080")] {
        let (app, _, ada) = with_admin(public_url).await;
        assert_eq!(status(&app, "").await["passkeys"], false);
        let server = body_json(send(&app, "GET", "/api/server", &ada, Value::Null).await).await;
        assert_eq!(server["passkeys"], false);
        for (path, cookie) in [
            ("/api/auth/passkey/challenge", ""),
            ("/api/me/passkeys/challenge", ada.as_str()),
        ] {
            let response = send(&app, "POST", path, cookie, Value::Null).await;
            assert_eq!(response.status(), StatusCode::CONFLICT, "{path}");
            assert_eq!(body_json(response).await["code"], "passkeys_off");
        }
        let listed = send(&app, "GET", "/api/me/passkeys", &ada, Value::Null).await;
        assert_eq!(
            body_json(listed).await,
            json!([]),
            "they can still be listed"
        );
    }
    let (app, _, ada) = with_admin(Some("https://flights.example.com")).await;
    let server = body_json(send(&app, "GET", "/api/server", &ada, Value::Null).await).await;
    assert_eq!(server["passkeys"], true);
}

#[test]
fn names_are_trimmed_and_short() {
    assert_eq!(check_name("  Phone ").unwrap(), "Phone");
    assert!(check_name(" ").is_err());
    assert!(check_name(&"a".repeat(65)).is_err());
    assert!(check_name("a\u{7}b").is_err());
}
