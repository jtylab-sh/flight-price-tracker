//! Helpers for tests that go through the HTTP app or send alerts.

use std::{
    cell::RefCell,
    io,
    sync::{Arc, Mutex, Once},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, header},
    response::Response,
};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tower::ServiceExt;
use tracing_subscriber::EnvFilter;
use url::Url;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers};

use crate::{alerts::Notifier, dates};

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

/// A request as a script or an agent sends it: an API key, no cookie.
pub async fn send_with_key(
    app: &Router,
    method: &str,
    path: &str,
    key: &str,
    body: Value,
) -> Response {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::AUTHORIZATION, format!("Bearer {key}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    app.clone().oneshot(request).await.unwrap()
}

/// A new API key of the account signed in with `cookie`.
pub async fn new_key(app: &Router, cookie: &str, kind: &str) -> String {
    let body = json!({ "name": "Claude", "kind": kind });
    let response = send(app, "POST", "/api/me/api-keys", cookie, body).await;
    body_json(response).await["key"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// A trip as a client sends it.
pub fn madeira() -> Value {
    let day = |days| dates::add_days(dates::today(), days).unwrap().to_string();
    json!({
        "name": "Madeira", "origins": ["MXP", "LIN"], "destinations": ["FNC"],
        "earliestDeparture": day(30), "latestReturn": day(45),
        "minStayDays": 5, "maxStayDays": 7,
    })
}

pub async fn body_json(response: Response) -> Value {
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    serde_json::from_slice(&body).unwrap()
}

/// Checks that the answer asks to wait `seconds`, or a little less: what is
/// left is counted from the request before.
pub fn assert_wait(response: &Response, seconds: u64) {
    let left = response.headers()[header::RETRY_AFTER].to_str().unwrap();
    let left: u64 = left.parse().unwrap();
    assert!((seconds - 5..=seconds).contains(&left), "{left}");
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

/// A database file, for tests that need what an in-memory one does not have
/// (a reopen, connections that lock each other as on a server). Removed with
/// its -wal, -shm and .lock when the test ends, passed or failed.
pub struct TempDb(pub String);

impl TempDb {
    /// `name` keeps the files of tests that run together apart.
    pub fn new(name: &str) -> Self {
        let file = format!("fpt-{name}-{}.db", std::process::id());
        Self(std::env::temp_dir().join(file).display().to_string())
    }

    pub fn url(&self) -> String {
        format!("sqlite://{}", self.0)
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        for suffix in ["", "-wal", "-shm", ".lock"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", self.0));
        }
    }
}

/// Everything the server logs on the capturing test's thread.
#[derive(Clone, Default)]
pub struct Log(Arc<Mutex<Vec<u8>>>);

thread_local! {
    static CAPTURE: RefCell<Option<Log>> = const { RefCell::new(None) };
}

/// Writes into this thread's `Log`, if it captures; elsewhere nowhere.
struct ThreadLog;

impl io::Write for ThreadLog {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        CAPTURE.with_borrow(|log| {
            if let Some(log) = log {
                log.0.lock().unwrap().extend_from_slice(bytes);
            }
        });
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Log {
    /// Captures this thread's log lines. A global subscriber, because a
    /// scoped one misses lines that tests on other threads met first.
    pub fn capture() -> Self {
        static GLOBAL: Once = Once::new();
        GLOBAL.call_once(|| {
            let subscriber = tracing_subscriber::fmt()
                .with_env_filter(EnvFilter::new("fpt=trace"))
                .with_ansi(false)
                .with_writer(|| ThreadLog)
                .finish();
            tracing::subscriber::set_global_default(subscriber).unwrap();
        });
        let log = Self::default();
        CAPTURE.set(Some(log.clone()));
        log
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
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
