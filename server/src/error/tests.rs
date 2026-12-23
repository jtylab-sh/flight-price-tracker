//! What broken requests and broken queries answer.

use std::path::Path;

use axum::{
    http::{StatusCode, header},
    response::IntoResponse,
};
use serde_json::{Value, json};

use super::AppError;
use crate::{
    db,
    http::app,
    state::AppState,
    testing::{Log, body_json, send, signed_in},
};

#[tokio::test]
async fn a_missing_row_or_a_broken_reference_answers_500_and_is_logged() {
    let missing = Log::capture();
    let answer = AppError::from(sqlx::Error::RowNotFound).into_response();
    assert_eq!(answer.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(missing.text().contains("ERROR"), "{}", missing.text());

    let db = db::connect("sqlite::memory:").await.unwrap();
    let app = app(AppState::new(db.clone(), None), Path::new("missing"));
    let ada = signed_in(&app, &db, "ada").await;
    // The bug: her change also writes a row of an account that never was.
    let bug = "CREATE TRIGGER bug AFTER UPDATE ON users BEGIN
        INSERT INTO immediate_checks (user_id, requested_at) VALUES (999, 0); END";
    sqlx::query(bug).execute(&db).await.unwrap();
    let broken = Log::capture();
    let answer = send(&app, "PATCH", "/api/me", &ada, json!({ "locale": "it" })).await;
    assert_eq!(answer.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(broken.text().contains("ERROR"), "{}", broken.text());
}

#[tokio::test]
async fn a_wrong_method_answers_a_problem_that_names_the_right_ones() {
    let db = db::connect("sqlite::memory:").await.unwrap();
    let app = app(AppState::new(db.clone(), None), Path::new("missing"));
    let ada = signed_in(&app, &db, "ada").await;
    for (method, path, allowed) in [
        ("GET", "/api/auth/login", "POST"),
        ("DELETE", "/api/trips", "GET,HEAD,POST"),
        ("POST", "/api/openapi.json", "GET,HEAD"),
        ("GET", "/api/mcp", "POST"),
    ] {
        let answer = send(&app, method, path, &ada, Value::Null).await;
        assert_eq!(answer.status(), StatusCode::METHOD_NOT_ALLOWED, "{path}");
        assert_eq!(answer.headers()[header::ALLOW], allowed, "{path}");
        let content_type = &answer.headers()[header::CONTENT_TYPE];
        assert_eq!(content_type, "application/problem+json", "{path}");
        assert_eq!(body_json(answer).await["status"], 405, "{path}");
    }
}
