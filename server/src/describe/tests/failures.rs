//! A provider that fails or answers badly: one call, one plain answer.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::json;

use super::*;
use crate::testing::{Log, body_json};

/// That the person is told the text could not be read, after one call.
/// Returns the log.
async fn unreadable(answer: ResponseTemplate, why: &str) -> String {
    let log = Log::capture();
    let provider = provider(answer).await;
    let (app, _, cookie) = ada(&provider, &[]).await;
    let answer = describe(&app, &cookie, MADEIRA).await;
    assert_eq!(answer.status(), StatusCode::SERVICE_UNAVAILABLE, "{why}");
    let detail = body_json(answer).await["detail"].clone();
    let expected = "the text could not be read, try again or fill in the trip yourself";
    assert_eq!(detail, expected, "{why}");
    assert_eq!(calls(&provider).await, 1, "{why}");
    log.text()
}

#[tokio::test]
async fn an_answer_that_is_not_as_asked_is_not_used() {
    let cut = &madeira().to_string()[..200];
    let texts = [
        "Sure! Here is your trip.".to_owned(),
        cut.to_owned(),
        String::new(),
        "[]".to_owned(),
        trip(json!({ "airports": ["MXP"] })).to_string(),
        trip(json!({ "origins": ["MXP"] })).to_string(),
        trip(json!({ "origins": [{ "name": "Milan", "country": "IT", "codes": ["MXP"] }] }))
            .to_string(),
        trip(json!({ "earliestDeparture": "2027-02-30" })).to_string(),
        trip(json!({ "latestReturn": "next week" })).to_string(),
        trip(json!({ "minStayDays": -5 })).to_string(),
        trip(json!({ "passengers": 1e12 })).to_string(),
        trip(json!({ "tripType": "cruise" })).to_string(),
        trip(json!({ "departureWeekdays": ["funday"] })).to_string(),
    ];
    for text in texts {
        let answer = ResponseTemplate::new(200).set_body_json(wrote(&text));
        let log = unreadable(answer, &text).await;
        assert!(log.contains("not in the form asked for"), "{text}: {log}");
    }
    for body in ["", "<html>", "{}", r#"{"type":"message","content":[]}"#] {
        let answer = ResponseTemplate::new(200).set_body_string(body);
        unreadable(answer, body).await;
    }
    let mut only_thoughts = wrote("");
    only_thoughts["content"].as_array_mut().unwrap().pop();
    let answer = ResponseTemplate::new(200).set_body_json(only_thoughts);
    unreadable(answer, "only thoughts").await;
}

#[tokio::test]
async fn a_model_that_stopped_early_is_not_believed() {
    // Whole and readable, and still not to be used.
    for reason in ["refusal", "max_tokens", "schema_enforcement_failed"] {
        let mut answer = wrote(&madeira().to_string());
        answer["stop_reason"] = json!(reason);
        let answer = ResponseTemplate::new(200).set_body_json(answer);
        let log = unreadable(answer, reason).await;
        assert!(log.contains(reason), "{log}");
    }
}

#[tokio::test]
async fn a_provider_that_fails_is_asked_once_and_the_log_says_what_to_do() {
    for (status, kind, hint) in [
        (400, "invalid_request_error", ""),
        (401, "authentication_error", "check DESCRIBE_API_KEY"),
        (403, "permission_error", "check DESCRIBE_API_KEY"),
        (404, "not_found_error", "check DESCRIBE_MODEL"),
        (429, "rate_limit_error", ""),
        (500, "api_error", ""),
        (529, "overloaded_error", ""),
    ] {
        let error = json!({
            "type": "error", "error": { "type": kind, "message": MADEIRA }, "request_id": "req_1",
        });
        let answer = ResponseTemplate::new(status).set_body_json(error);
        let log = unreadable(answer.insert_header("retry-after", "0"), kind).await;
        assert!(log.contains("WARN"), "{log}");
        assert!(log.contains(&format!("answered {status} (")), "{log}");
        assert!(log.contains(kind) && log.contains(hint), "{log}");
        assert_eq!(log.contains(": check"), !hint.is_empty(), "{log}");
        assert!(!log.contains("Madeira"), "{log}");
    }
    let log = unreadable(ResponseTemplate::new(502).set_body_string("<html>"), "502").await;
    assert!(log.contains("no reason given"), "{log}");
    let odd = json!({ "error": { "type": "Milan to Madeira" } });
    let log = unreadable(ResponseTemplate::new(500).set_body_json(odd), "odd").await;
    assert!(!log.contains("Madeira"), "{log}");
}

#[tokio::test]
async fn a_slow_provider_is_given_up_on() {
    let slow = read(&madeira()).set_delay(Duration::from_secs(10));
    let log = unreadable(slow, "slow").await;
    assert!(log.contains("did not answer in time"), "{log}");
}

#[tokio::test]
async fn a_provider_that_is_not_there_is_an_outage() {
    let log = Log::capture();
    let db = db::connect("sqlite::memory:").await.unwrap();
    let app = app_on(&db, &settings("http://127.0.0.1:9", &[]));
    let cookie = signed_in(&app, &db, "ada").await;
    let answer = describe(&app, &cookie, MADEIRA).await;
    assert_eq!(answer.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert!(log.text().contains("cannot be reached"), "{}", log.text());
}

#[tokio::test]
async fn a_redirect_is_not_followed() {
    let elsewhere = provider(read(&madeira())).await;
    for status in [302, 307, 308] {
        let answer = ResponseTemplate::new(status).insert_header("location", elsewhere.uri());
        unreadable(answer, "redirect").await;
    }
    assert_eq!(calls(&elsewhere).await, 0, "the key would go with it");
}
