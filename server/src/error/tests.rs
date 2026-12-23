//! A bug in a query is an error of the server, never a person signed out.

use std::path::Path;

use axum::{http::StatusCode, response::IntoResponse};
use serde_json::json;

use super::AppError;
use crate::{
    db,
    http::app,
    state::AppState,
    testing::{Log, send, signed_in},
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
