//! A trip's type through the API: changed like any other field, and only
//! with the fields of the new type.

use std::path::Path;

use axum::{Router, http::StatusCode};
use serde_json::{Value, json};
use sqlx::SqlitePool;

use super::{ada, code, create, madeira};
use crate::{
    http::app,
    state::AppState,
    testing::{body_json, send},
    trips::TripSettings,
};

/// The fields and codes of the rules the response says were broken.
async fn refused(response: axum::response::Response) -> Vec<String> {
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let problem = body_json(response).await;
    let broken = problem["errors"].as_array().unwrap().iter();
    let text = |violation: &Value| format!("{}:{}", violation["field"], violation["code"]);
    broken.map(text).map(|text| text.replace('"', "")).collect()
}

#[tokio::test]
async fn a_round_trip_becomes_one_way_once_its_stay_is_cleared() {
    let (app, _, ada) = ada(true).await;
    let path = create(&app, &ada, madeira()).await;
    let trip = body_json(send(&app, "GET", &path, &ada, Value::Null).await).await;
    assert_eq!(trip["trip"]["tripType"], "round_trip");
    assert_eq!(trip["trip"]["returnOrigins"], json!([]));

    let one_way = json!({ "tripType": "one_way" });
    let kept_stay = send(&app, "PATCH", &path, &ada, one_way).await;
    let expected = [
        "minStayDays:not_for_trip_type",
        "maxStayDays:not_for_trip_type",
    ];
    assert_eq!(refused(kept_stay).await, expected);
    let cleared = json!({ "tripType": "one_way", "minStayDays": null, "maxStayDays": null });
    let changed = send(&app, "PATCH", &path, &ada, cleared).await;
    assert_eq!(changed.status(), StatusCode::OK);
    let trip = &body_json(changed).await["trip"];
    assert_eq!(
        (&trip["tripType"], &trip["maxStayDays"]),
        (&json!("one_way"), &Value::Null)
    );

    // Back to two ways: an open jaw needs its stay and its way back.
    let open_jaw = json!({ "tripType": "open_jaw" });
    let refused_jaw = refused(send(&app, "PATCH", &path, &ada, open_jaw).await).await;
    let expected = [
        "returnOrigins:required",
        "minStayDays:required",
        "maxStayDays:required",
    ];
    assert_eq!(refused_jaw, expected);
    let lisbon = json!({
        "tripType": "open_jaw", "destinations": ["LIS"], "returnOrigins": ["OPO"],
        "minStayDays": 5, "maxStayDays": 7,
    });
    let changed = send(&app, "PATCH", &path, &ada, lisbon).await;
    assert_eq!(changed.status(), StatusCode::OK);
    let trip = &body_json(changed).await["trip"];
    assert_eq!(trip["returnDestinations"], json!(["MXP", "LIN", "BGY"]));
    // Coming home follows the origins; a way back chosen stays.
    let bergamo = json!({ "origins": ["BGY"] });
    let changed = send(&app, "PATCH", &path, &ada, bergamo).await;
    let trip = &body_json(changed).await["trip"];
    assert_eq!(trip["returnDestinations"], json!(["BGY"]));
    let linate = json!({ "returnDestinations": ["LIN"] });
    send(&app, "PATCH", &path, &ada, linate).await;
    let malpensa = json!({ "origins": ["MXP"] });
    let changed = send(&app, "PATCH", &path, &ada, malpensa).await;
    let trip = &body_json(changed).await["trip"];
    assert_eq!(trip["returnDestinations"], json!(["LIN"]));
    // One by one, also from the origins it stood for.
    send(
        &app,
        "PATCH",
        &path,
        &ada,
        json!({ "returnDestinations": [] }),
    )
    .await;
    for (change, expected) in [
        (json!({ "add": ["TRN"] }), json!(["MXP", "TRN"])),
        (
            json!({ "add": ["BGY"], "remove": ["MXP"] }),
            json!(["TRN", "BGY"]),
        ),
        (json!({ "remove": ["TRN", "BGY"] }), json!(["MXP"])),
    ] {
        let change = json!({ "returnDestinations": change });
        let changed = send(&app, "PATCH", &path, &ada, change).await;
        let trip = &body_json(changed).await["trip"];
        assert_eq!(trip["returnDestinations"], expected);
    }
}

/// The app on `db` with SerpApi as its only source: no open jaws.
fn serpapi_only(db: &SqlitePool) -> Router {
    let settings = TripSettings {
        price_source: true,
        ..TripSettings::default()
    };
    app(
        AppState::new(db.clone(), None).with_trips(settings),
        Path::new("missing"),
    )
}

#[tokio::test]
async fn an_open_jaw_no_source_prices_is_refused_or_shown_as_such() {
    let (app, db, ada) = ada(true).await;
    let lisbon = json!({
        "tripType": "open_jaw", "destinations": ["LIS"], "returnOrigins": ["OPO"],
    });
    let mut open_jaw = madeira();
    open_jaw
        .as_object_mut()
        .unwrap()
        .extend(lisbon.as_object().unwrap().clone());
    let before = create(&app, &ada, open_jaw.clone()).await;
    let serpapi = serpapi_only(&db);

    // Made so or changed into one: refused.
    let made = send(&serpapi, "POST", "/api/trips", &ada, open_jaw).await;
    assert_eq!(refused(made).await, ["tripType:no_price_source"]);
    let round_trip = create(&serpapi, &ada, madeira()).await;
    let changed = send(&serpapi, "PATCH", &round_trip, &ada, lisbon).await;
    assert_eq!(refused(changed).await, ["tripType:no_price_source"]);
    // Made while a source priced it: kept, not checked, and it says why.
    let renamed = send(
        &serpapi,
        "PATCH",
        &before,
        &ada,
        json!({ "name": "Portugal" }),
    )
    .await;
    assert_eq!(renamed.status(), StatusCode::OK);
    let trip = &body_json(renamed).await["trip"];
    let state = (&trip["status"], &trip["nextCheckAt"]);
    assert_eq!(state, (&json!("no_source"), &Value::Null));
    let check = send(
        &serpapi,
        "POST",
        &format!("{before}/check"),
        &ada,
        Value::Null,
    )
    .await;
    assert_eq!(code(check, StatusCode::CONFLICT).await, "no_price_source");
}
