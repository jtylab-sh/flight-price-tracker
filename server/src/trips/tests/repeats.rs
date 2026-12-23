//! A trip whose answer got lost is asked for again, with the same key.

use axum::{Router, body::Body, http::StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::{ada, madeira};
use crate::testing::{body_json, request, send, signed_in};

/// Adds the trip with a key; its id.
async fn add(app: &Router, cookie: &str, trip: Value, key: &str) -> Value {
    let request = request("POST", "/api/trips", cookie)
        .header("idempotency-key", key)
        .body(Body::from(trip.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    body_json(response).await["trip"]["id"].clone()
}

#[tokio::test]
async fn a_request_that_comes_again_makes_no_second_trip() {
    let (app, db, ada) = ada(false).await;
    let (first, again) = tokio::join!(
        add(&app, &ada, madeira(), "one"),
        add(&app, &ada, madeira(), "one"),
    );
    assert_eq!(first, again, "also while the first still runs");
    assert_ne!(add(&app, &ada, madeira(), "two").await, first);
    let trips = body_json(send(&app, "GET", "/api/trips", &ada, json!(null)).await).await;
    assert_eq!(trips.as_array().unwrap().len(), 2);

    let bob = signed_in(&app, &db, "bob").await;
    assert_ne!(add(&app, &bob, madeira(), "one").await, first, "his own");
}
