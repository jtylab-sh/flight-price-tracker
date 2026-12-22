//! Helpers for tests that go through the HTTP app or send alerts.

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, header},
    response::Response,
};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tower::ServiceExt;
use url::Url;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers};

use crate::alerts::Notifier;

pub const PASSWORD: &str = "correct horse battery";

pub fn request(method: &str, path: &str, cookie: &str) -> axum::http::request::Builder {
    Request::builder()
        .method(method)
        .uri(path)
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, "application/json")
}

pub async fn send(app: &Router, method: &str, path: &str, cookie: &str, body: Value) -> Response {
    let request = request(method, path, cookie)
        .body(Body::from(body.to_string()))
        .unwrap();
    app.clone().oneshot(request).await.unwrap()
}

pub async fn body_json(response: Response) -> Value {
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    serde_json::from_slice(&body).unwrap()
}

pub fn session_cookie(response: &Response) -> String {
    let set_cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    set_cookie.split(';').next().unwrap().to_owned()
}

/// A new account, made straight in the database, signed in: its cookie.
pub async fn signed_in(app: &Router, db: &SqlitePool, username: &str) -> String {
    sqlx::query("INSERT INTO users (username, password_hash, locale) VALUES (?1, ?2, 'en')")
        .bind(username)
        .bind(password_auth::generate_hash(PASSWORD))
        .execute(db)
        .await
        .unwrap();
    let credentials = json!({ "username": username, "password": PASSWORD });
    let response = send(app, "POST", "/api/auth/login", "", credentials).await;
    session_cookie(&response)
}

/// A notification URL that must never show up in an answer or a log.
pub const SECRET_URL: &str = "ntfy://ntfy.sh/fpt-secret-topic";

/// An Apprise API answering every notify call with `status`.
pub async fn apprise(status: u16) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(matchers::method("POST"))
        .and(matchers::path("/notify"))
        .respond_with(ResponseTemplate::new(status))
        .mount(&server)
        .await;
    server
}

/// Alerts through the Apprise at `apprise`, with links to the web app.
pub fn notifier(apprise: &MockServer) -> Notifier {
    let apprise_url = Url::parse(&apprise.uri()).unwrap();
    let public_url = Url::parse("https://flights.example.com").unwrap();
    Notifier::new(&apprise_url, Some(&public_url)).unwrap()
}
