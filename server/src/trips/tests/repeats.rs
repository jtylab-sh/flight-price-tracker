//! A trip whose answer got lost is asked for again, with the same key.

use std::time::Duration;

use axum::{Router, body::Body, http::StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::{ada, ada_at, madeira};
use crate::testing::{TempDb, body_json, request, send, signed_in};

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

async fn count(app: &Router, cookie: &str) -> usize {
    let trips = body_json(send(app, "GET", "/api/trips", cookie, json!(null)).await).await;
    trips.as_array().unwrap().len()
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
    assert_eq!(count(&app, &ada).await, 2);

    let bob = signed_in(&app, &db, "bob").await;
    assert_ne!(add(&app, &bob, madeira(), "one").await, first, "his own");
}

#[tokio::test]
async fn a_deleted_trip_can_be_made_again() {
    let (app, _, ada) = ada(false).await;
    let first = add(&app, &ada, madeira(), "one").await;
    send(
        &app,
        "DELETE",
        &format!("/api/trips/{first}"),
        &ada,
        json!(null),
    )
    .await;
    assert_ne!(add(&app, &ada, madeira(), "one").await, first);
    assert_eq!(count(&app, &ada).await, 1);
}

#[tokio::test]
async fn one_accounts_many_keys_push_out_only_its_own() {
    let (app, db, ada) = ada(false).await;
    let bob = signed_in(&app, &db, "bob").await;
    let hers = add(&app, &ada, madeira(), "hers").await;
    let oldest = add(&app, &bob, madeira(), "oldest").await;
    for key in 0..100 {
        let trip = add(&app, &bob, madeira(), &key.to_string()).await;
        let path = format!("/api/trips/{trip}");
        send(&app, "DELETE", &path, &bob, json!(null)).await;
    }
    assert_ne!(add(&app, &bob, madeira(), "oldest").await, oldest, "kept");
    assert_eq!(add(&app, &ada, madeira(), "hers").await, hers);
}

#[tokio::test]
async fn a_request_cut_short_anywhere_makes_one_trip() {
    // A file, as on a server: a request cut short may close its connection,
    // and an in-memory database would be gone with it.
    let file = TempDb::new("cut-short");
    let (app, _, ada) = ada_at(&file.url(), false).await;
    for tries in 1..40 {
        let key = tries.to_string();
        let mut request = Box::pin(add(&app, &ada, madeira(), &key));
        // Given up a little later each time.
        let _ = tokio::time::timeout(Duration::from_micros(50 * tries), &mut request).await;
        drop(request);
        add(&app, &ada, madeira(), &key).await;
        assert_eq!(count(&app, &ada).await, usize::try_from(tries).unwrap());
    }
}
