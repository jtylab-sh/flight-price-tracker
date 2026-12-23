//! "Describe your trip" through the HTTP app, against a fake of the provider:
//! no test ever calls a real model.

mod failures;
mod limits;
mod privacy;
mod reading;
mod settings;

use std::path::Path;

use axum::{Router, response::Response};
use clap::Parser;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::any};

use super::configured;
use crate::{
    airports,
    config::Config,
    db,
    http::app,
    state::AppState,
    testing::{send, signed_in},
};

const KEY: &str = "fake-model-key";
const MADEIRA: &str = "Five to seven days in Madeira from Milan, between January 12 and \
    February 23, leaving on a Tuesday, Thursday or Friday. Two of us, no more than 8 hours \
    each way.";

/// The settings with `KEY`, the provider at `address` and `more`.
fn settings(address: &str, more: &[&str]) -> Config {
    let given = [
        "fpt",
        "--describe-api-key",
        KEY,
        "--describe-base-url",
        address,
    ];
    Config::try_parse_from([&given, more].concat()).unwrap()
}

/// The app of a server with these settings.
fn app_on(db: &SqlitePool, config: &Config) -> Router {
    airports::init().unwrap();
    let describer = configured(&config.describe).unwrap();
    let state = AppState::new(db.clone(), None).with_describer(describer);
    app(state, Path::new("missing"))
}

/// The same with a database of its own and Ada signed in.
async fn ada(provider: &MockServer, more: &[&str]) -> (Router, SqlitePool, String) {
    let db = db::connect("sqlite::memory:").await.unwrap();
    let app = app_on(&db, &settings(&provider.uri(), more));
    let cookie = signed_in(&app, &db, "ada").await;
    (app, db, cookie)
}

async fn describe(app: &Router, cookie: &str, text: &str) -> Response {
    let body = json!({ "text": text });
    send(app, "POST", "/api/describe-trip", cookie, body).await
}

/// A provider that answers every call with `answer`.
async fn provider(answer: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(any()).respond_with(answer).mount(&server).await;
    server
}

async fn calls(provider: &MockServer) -> usize {
    provider.received_requests().await.unwrap().len()
}

/// The provider's answer when the model wrote `text`.
fn wrote(text: &str) -> Value {
    json!({
        "id": "msg_1", "type": "message", "role": "assistant", "model": "claude-haiku-5-5",
        "content": [
            { "type": "thinking", "thinking": "", "signature": "c2lnbmF0dXJl" },
            { "type": "text", "text": text },
        ],
        "stop_reason": "end_turn", "stop_sequence": null,
        "usage": { "input_tokens": 1834, "output_tokens": 412, "service_tier": "standard" },
    })
}

/// The provider's answer when the model read `trip`.
fn read(trip: &Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(wrote(&trip.to_string()))
}

/// What the model answers to a text without a trip.
fn nothing() -> Value {
    json!({
        "tripType": null, "origins": [], "destinations": [],
        "returnOrigins": [], "returnDestinations": [],
        "earliestDeparture": null, "latestReturn": null,
        "minStayDays": null, "maxStayDays": null,
        "departureWeekdays": [], "returnWeekdays": [],
        "maxStops": null, "maxTravelMinutes": null, "passengers": null,
    })
}

/// `nothing` with these values.
fn trip(values: Value) -> Value {
    let mut trip = nothing();
    let Value::Object(values) = values else {
        panic!("not an object: {values}");
    };
    trip.as_object_mut().unwrap().extend(values);
    trip
}

fn place(name: &str, country: Option<&str>) -> Value {
    json!({ "name": name, "country": country })
}

/// What the model answers to `MADEIRA`.
fn madeira() -> Value {
    trip(json!({
        "tripType": "round_trip",
        "origins": [place("Milan", Some("IT"))], "destinations": [place("Madeira", Some("PT"))],
        "earliestDeparture": "2027-01-12", "latestReturn": "2027-02-23",
        "minStayDays": 5, "maxStayDays": 7,
        "departureWeekdays": ["tuesday", "thursday", "friday"],
        "maxTravelMinutes": 480, "passengers": 2,
    }))
}
