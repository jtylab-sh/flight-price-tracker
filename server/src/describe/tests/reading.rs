//! From a text to a draft of a trip.

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::*;
use crate::{
    describe::{answer::Answer, prompt},
    testing::body_json,
};

/// The draft when the model reads `trip`.
async fn draft(trip: &Value) -> Value {
    let provider = provider(read(trip)).await;
    let (app, _, cookie) = ada(&provider, &[]).await;
    let answer = describe(&app, &cookie, MADEIRA).await;
    assert_eq!(answer.status(), StatusCode::OK, "{trip}");
    body_json(answer).await
}

/// The codes in a list of the draft, in order of the alphabet.
fn sorted(codes: &Value) -> String {
    let codes = codes.as_array().unwrap().iter();
    let mut codes: Vec<&str> = codes.map(|code| code.as_str().unwrap()).collect();
    codes.sort_unstable();
    codes.join(" ")
}

#[tokio::test]
async fn the_example_sentence_becomes_a_draft_with_our_airports() {
    let mut draft = draft(&madeira()).await;
    assert_eq!(sorted(&draft["origins"]), "BGY LIN MXP");
    draft["origins"] = json!([]);
    let expected = json!({
        "tripType": "round_trip", "origins": [], "destinations": ["FNC"],
        "returnOrigins": [], "returnDestinations": [],
        "earliestDeparture": "2027-01-12", "latestReturn": "2027-02-23",
        "minStayDays": 5, "maxStayDays": 7,
        "departureWeekdays": ["tuesday", "thursday", "friday"], "returnWeekdays": [],
        "maxStops": null, "maxTravelMinutes": 480, "passengers": 2, "notFound": [],
    });
    assert_eq!(draft, expected);
}

/// `nothing` and `place` are what `Answer` reads. With another name in the
/// schema, or a limit on a number, every text would be billed or refused.
#[test]
fn the_schema_asks_for_what_the_server_reads() {
    let schema = prompt::schema();
    let answers = [
        (&schema, nothing()),
        (&schema["$defs"]["place"], place("Milan", None)),
    ];
    for (asked, read) in answers {
        let names: Vec<&String> = read.as_object().unwrap().keys().collect();
        let properties: Vec<&String> = asked["properties"].as_object().unwrap().keys().collect();
        assert_eq!(properties, names);
        let mut required = asked["required"].as_array().unwrap().clone();
        required.sort_by_key(ToString::to_string);
        assert_eq!(json!(required), json!(names));
        assert_eq!(asked["additionalProperties"], false);
    }
    let schema = schema.to_string();
    for refused in ["minimum", "maximum", "minLength", "maxLength", "maxItems"] {
        assert!(!schema.contains(&format!("\"{refused}\"")), "{refused}");
    }
}

#[test]
fn the_server_reads_every_value_the_schema_allows() {
    let schema = prompt::schema();
    let types = &schema["properties"]["tripType"]["anyOf"][0]["enum"];
    let weekdays = &schema["$defs"]["weekday"]["enum"];
    let types = types.as_array().unwrap().iter();
    let weekdays = weekdays.as_array().unwrap().iter();
    let answers: Vec<Value> = types
        .map(|value| json!({ "tripType": value }))
        .chain(weekdays.map(|day| json!({ "departureWeekdays": [day], "returnWeekdays": [day] })))
        .collect();
    assert_eq!(answers.len(), 3 + 7);
    for values in answers {
        let answer = serde_json::from_value::<Answer>(trip(values.clone()));
        assert!(answer.is_ok(), "{values}");
    }
}

#[tokio::test]
async fn the_last_thing_the_model_wrote_is_its_answer() {
    let mut answer = wrote(&nothing().to_string());
    let first = json!({ "type": "text", "text": madeira().to_string() });
    answer["content"].as_array_mut().unwrap().insert(0, first);
    let provider = provider(ResponseTemplate::new(200).set_body_json(answer)).await;
    let (app, _, cookie) = ada(&provider, &[]).await;
    let draft = body_json(describe(&app, &cookie, MADEIRA).await).await;
    assert_eq!(
        (&draft["tripType"], &draft["origins"]),
        (&json!(null), &json!([]))
    );
}

#[tokio::test]
async fn a_text_without_a_trip_is_an_empty_draft() {
    let mut expected = nothing();
    expected["notFound"] = json!([]);
    assert_eq!(draft(&nothing()).await, expected);
}

#[tokio::test]
async fn places_without_clear_airports_are_named() {
    let draft = draft(&trip(json!({
        "tripType": "open_jaw",
        "origins": [place("Milan", None), place("lin", None), place("Atlantis", None)],
        "destinations": [place("San José", None), place("Atlantis", None), place(" ", None)],
        "returnOrigins": [place("London", Some("GB"))],
        "returnDestinations": [place("Santiago", Some("ES"))],
    })))
    .await;
    assert_eq!(sorted(&draft["origins"]), "BGY LIN MXP", "each once");
    assert_eq!(draft["destinations"], json!([]));
    assert_eq!(sorted(&draft["returnOrigins"]), "LGW LHR LTN STN");
    assert_eq!(draft["returnDestinations"], json!(["SCQ"]));
    assert_eq!(draft["notFound"], json!(["Atlantis", "San José"]));
}

#[tokio::test]
async fn odd_answers_are_tamed() {
    let long = "Atlantis ".repeat(1200);
    let mut many = vec![place("Milan", None); 12];
    many.push(place("Past the cap", None));
    let draft = draft(&trip(json!({
        "tripType": "One_Way",
        "origins": [place(&long, None), place("Rome\u{0}\n\u{1b}[2J<b>", None)],
        "destinations": many,
        "departureWeekdays": ["Friday", "monday", "FRIDAY"],
        "returnWeekdays": ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"],
        "maxStops": 9, "passengers": 200,
    })))
    .await;
    assert_eq!(draft["tripType"], "one_way");
    assert_eq!(draft["origins"], json!([]));
    assert_eq!(sorted(&draft["destinations"]), "BGY LIN MXP");
    let cut = long[..60].trim();
    assert_eq!(draft["notFound"], json!([cut, "Rome[2J<b>"]));
    assert_eq!(draft["departureWeekdays"], json!(["monday", "friday"]));
    assert_eq!(draft["returnWeekdays"], json!([]), "every day is any day");
    // Not a trip's: the form marks them and saving refuses them.
    assert_eq!(
        (&draft["maxStops"], &draft["passengers"]),
        (&json!(9), &json!(200))
    );
}

#[tokio::test]
async fn an_empty_or_too_long_text_is_refused_without_a_call() {
    let provider = provider(read(&nothing())).await;
    let (app, _, cookie) = ada(&provider, &[]).await;
    let too_long = "é".repeat(501);
    for (text, code) in [
        ("", "required"),
        (" \n\r\n\t ", "required"),
        (&too_long, "too_long"),
    ] {
        let answer = describe(&app, &cookie, text).await;
        assert_eq!(answer.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let problem = body_json(answer).await;
        assert_eq!(
            problem["errors"],
            json!([{ "field": "text", "code": code }])
        );
        assert!(!problem["detail"].as_str().unwrap().contains("name"));
    }
    let signed_out = describe(&app, "", MADEIRA).await;
    assert_eq!(signed_out.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(calls(&provider).await, 0);
    let longest = format!("\n{}  ", "é".repeat(500));
    let answer = describe(&app, &cookie, &longest).await;
    assert_eq!(answer.status(), StatusCode::OK);
}
