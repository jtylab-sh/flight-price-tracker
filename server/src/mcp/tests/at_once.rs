//! Agents, scripts and people at one trip at the same moment, and an
//! account removed while its agent works.

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::{ada, ada_at, call, refused};
use crate::testing::{TempDb, body_json, madeira, new_key, send, send_with_key};

#[tokio::test]
async fn changes_by_two_tools_a_script_and_the_person_are_all_kept() {
    let file = TempDb::new("agents");
    let (app, _, ada) = ada_at(&file.url()).await;
    let key = new_key(&app, &ada, "change").await;
    let trip = call(&app, &key, "create_trip", madeira()).await["trip"]["id"].take();
    let path = format!("/api/trips/{trip}");
    for (round, origin) in ["MXP", "LIN"].iter().cycle().take(20).enumerate() {
        let (name, origins) = (json!(format!("Madeira {round}")), json!([origin]));
        let (passengers, paused) = (json!(1 + round % 3), json!(round % 2 == 0));
        let tool = |changes| {
            let arguments = json!({ "tripId": trip, "changes": changes });
            call(&app, &key, "change_trip", arguments)
        };
        let by_script = json!({ "passengers": passengers });
        let by_person = json!({ "paused": paused });
        let (_, _, script, person) = tokio::join!(
            tool(json!({ "name": name })),
            tool(json!({ "origins": origins })),
            send_with_key(&app, "PATCH", &path, &key, by_script),
            send(&app, "PATCH", &path, &ada, by_person),
        );
        assert_eq!(script.status(), StatusCode::OK);
        assert_eq!(person.status(), StatusCode::OK);
        let read = call(&app, &key, "get_trip", json!({ "tripId": trip })).await;
        let read = &read["trip"];
        assert_eq!(read["name"], name, "round {round}");
        assert_eq!(read["origins"], origins, "round {round}");
        assert_eq!(read["passengers"], passengers, "round {round}");
        assert_eq!(read["paused"], paused, "round {round}");
    }
}

#[tokio::test]
async fn an_agent_that_keeps_checking_takes_one_check() {
    let file = TempDb::new("checks");
    let (app, db, ada) = ada_at(&file.url()).await;
    let key = new_key(&app, &ada, "change").await;
    let trip = call(&app, &key, "create_trip", madeira()).await["trip"]["id"].take();
    // Of the ten of this hour the new trip took one, and is due.
    let check = || call(&app, &key, "check_trip", json!({ "tripId": trip }));
    for _ in 0..6 {
        tokio::join!(check(), check());
    }
    let taken = "SELECT COUNT(*) FROM immediate_checks";
    let taken: i64 = sqlx::query_scalar(taken).fetch_one(&db).await.unwrap();
    assert_eq!(taken, 1);
}

#[tokio::test]
async fn a_key_whose_account_is_removed_meanwhile_is_refused() {
    let (app, db, ada) = ada().await;
    let key = new_key(&app, &ada, "change").await;
    // Gone once the trip was saved, before its immediate check is counted.
    let gone = "CREATE TRIGGER gone BEFORE INSERT ON immediate_checks
        BEGIN DELETE FROM users WHERE id = NEW.user_id; END";
    sqlx::query(gone).execute(&db).await.unwrap();
    let said = refused(&app, &key, "create_trip", madeira()).await;
    assert!(said.contains("no valid API key"), "{said}");
    let script = send_with_key(&app, "POST", "/api/trips", &key, madeira()).await;
    assert_eq!(script.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn airports_added_and_removed_from_everywhere_are_all_kept() {
    let file = TempDb::new("airports");
    let (app, _, ada) = ada_at(&file.url()).await;
    let key = new_key(&app, &ada, "change").await;
    let trip = call(&app, &key, "create_trip", madeira()).await["trip"]["id"].take();
    let path = format!("/api/trips/{trip}");
    let by_tool = json!({ "origins": { "add": ["bgy"] } });
    let by_tool = json!({ "tripId": trip, "changes": by_tool });
    let by_script = json!({ "origins": { "remove": ["LIN"] } });
    let by_person =
        json!({ "origins": { "add": ["TRN", "MXP"] }, "destinations": { "add": ["PXO"] } });
    let (_, script, person) = tokio::join!(
        call(&app, &key, "change_trip", by_tool),
        send_with_key(&app, "PATCH", &path, &key, by_script),
        send(&app, "PATCH", &path, &ada, by_person),
    );
    assert_eq!(script.status(), StatusCode::OK);
    assert_eq!(person.status(), StatusCode::OK);
    let read = call(&app, &key, "get_trip", json!({ "tripId": trip })).await;
    let mut origins: Vec<_> = read["trip"]["origins"].as_array().unwrap().clone();
    origins.sort_by_key(Value::to_string);
    assert_eq!(origins, ["BGY", "MXP", "TRN"]);
    assert_eq!(read["trip"]["destinations"], json!(["FNC", "PXO"]));

    // The last ones cannot go, and a typo changes nothing.
    let none = json!({ "destinations": { "remove": ["FNC", "PXO"] } });
    let none = send_with_key(&app, "PATCH", &path, &key, none).await;
    let errors = json!([{ "field": "destinations", "code": "required" }]);
    assert_eq!(body_json(none).await["errors"], errors);
    let typo = json!({ "tripId": trip, "changes": { "origins": { "added": ["VCE"] } } });
    let typo = refused(&app, &key, "change_trip", typo).await;
    assert!(typo.contains("changes.origins: expected a list"), "{typo}");
}
