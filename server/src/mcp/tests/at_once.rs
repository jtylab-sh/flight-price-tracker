//! Agents, scripts and people at one trip at the same moment, and an
//! account removed while its agent works.

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::{ada, ada_at, call, refused};
use crate::testing::{
    TempDb, assert_about, body_json, holds_to_the_second, madeira, make_due, new_key,
    next_check_in, run, scalar, send, send_with_key,
};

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
async fn an_agent_and_a_script_that_keep_checking_take_one_check() {
    let file = TempDb::new("checks");
    let (app, db, ada) = ada_at(&file.url()).await;
    let key = new_key(&app, &ada, "change").await;
    let trip = call(&app, &key, "create_trip", madeira()).await["trip"]["id"].take();
    // Of the ten of this hour the new trip took one, and is due.
    assert_about(next_check_in(&db).await, 0);
    make_due(&db).await;
    let check = || call(&app, &key, "check_trip", json!({ "tripId": trip }));
    let path = format!("/api/trips/{trip}/check");
    for _ in 0..6 {
        let script = send_with_key(&app, "POST", &path, &key, Value::Null);
        let (_, _, script) = tokio::join!(check(), check(), script);
        assert_eq!(script.status(), StatusCode::ACCEPTED);
    }
    let taken = "SELECT COUNT(*) FROM immediate_checks";
    assert_eq!(scalar(&db, taken).await, 1);
    for _ in 0..2 {
        let free = holds_to_the_second(async || {
            run(&db, "DELETE FROM immediate_checks").await;
            run(&db, "UPDATE trips SET next_check_at = unixepoch()").await;
            check().await;
            scalar(&db, taken).await == 0
        });
        assert!(free.await, "due this very second");
    }
}

#[tokio::test]
async fn a_search_an_agent_or_a_script_changes_costs_a_check_or_waits() {
    let (app, db, ada) = ada().await;
    let key = new_key(&app, &ada, "change").await;
    let trip = call(&app, &key, "create_trip", madeira()).await["trip"]["id"].take();
    let path = format!("/api/trips/{trip}");
    let taken = "SELECT COUNT(*) FROM immediate_checks";
    let wait = "SELECT next_check_at - unixepoch() FROM trips";
    // The new trip took one of the ten of this hour. It stays due, as while
    // it is being checked.
    for (round, stay) in [6, 5].into_iter().cycle().take(11).enumerate() {
        let due = "UPDATE trips SET next_check_at = 0";
        run(&db, due).await;
        let changes = json!({ "maxStayDays": stay });
        if round % 2 == 0 {
            let changes = json!({ "tripId": trip, "changes": changes });
            call(&app, &key, "change_trip", changes).await;
        } else {
            send_with_key(&app, "PATCH", &path, &key, changes).await;
        }
        let left = scalar(&db, wait).await;
        assert_eq!(left > 21_500, round >= 9, "round {round}: {left}");
    }
    assert_eq!(scalar(&db, taken).await, 10);
}

#[tokio::test]
async fn a_key_whose_account_is_removed_meanwhile_is_refused() {
    let (app, db, ada) = ada().await;
    let key = new_key(&app, &ada, "change").await;
    // Gone once the trip was saved, before its immediate check is counted.
    let gone = "CREATE TRIGGER gone BEFORE INSERT ON immediate_checks
        BEGIN DELETE FROM users WHERE id = NEW.user_id; END";
    run(&db, gone).await;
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
    let said = "changes.origins.added: unknown field `added`, expected `add` or `remove`";
    assert!(typo.contains(said), "{typo}");
    let number = json!({ "tripId": trip, "changes": { "origins": ["MXP", 5] } });
    let number = refused(&app, &key, "change_trip", number).await;
    let said = "changes.origins[1]: invalid type: integer `5`, expected a string";
    assert!(number.contains(said), "{number}");
}
