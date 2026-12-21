use std::path::Path;

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
    response::Response,
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::{db, http::app, state::AppState};

const PASSWORD: &str = "correct horse battery";

/// A fresh install and its setup code.
async fn new_app() -> (Router, String) {
    let db = db::connect("sqlite::memory:").await.unwrap();
    let state = AppState::new(db.clone(), None);
    let code = state.auth.setup_code.offer(&db).await.unwrap().unwrap();
    (app(state, Path::new("missing")), code)
}

fn request(method: &str, path: &str, cookie: &str) -> axum::http::request::Builder {
    Request::builder()
        .method(method)
        .uri(path)
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, "application/json")
}

async fn send(app: &Router, method: &str, path: &str, cookie: &str, body: Value) -> Response {
    let request = request(method, path, cookie)
        .body(Body::from(body.to_string()))
        .unwrap();
    app.clone().oneshot(request).await.unwrap()
}

async fn body_json(response: Response) -> Value {
    let body = to_bytes(response.into_body(), 4096).await.unwrap();
    serde_json::from_slice(&body).unwrap()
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

fn session_cookie(response: &Response) -> String {
    let set_cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    set_cookie.split(';').next().unwrap().to_owned()
}

#[tokio::test]
async fn setup_needs_the_code_and_works_exactly_once() {
    let (app, code) = new_app().await;
    let fresh = json!({ "setupRequired": true, "user": null });
    assert_eq!(status(&app, "").await, fresh);
    let wrong = set_up(&app, "0000-0000-0000-0000").await;
    assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);

    let first = set_up(&app, &code.to_uppercase().replace('-', " ")).await;
    assert_eq!(first.status(), StatusCode::CREATED);
    let signed_in = status(&app, &session_cookie(&first)).await;
    let admin = json!({ "id": 1, "username": "Ada", "isAdmin": true, "locale": "it" });
    assert_eq!(signed_in, json!({ "setupRequired": false, "user": admin }));

    assert_eq!(set_up(&app, &code).await.status(), StatusCode::CONFLICT);
    let signed_out = json!({ "setupRequired": false, "user": null });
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
async fn usernames_over_64_characters_are_refused_first() {
    let (app, _) = new_app().await;
    let response = log_in(&app, &"a".repeat(65), PASSWORD).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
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
