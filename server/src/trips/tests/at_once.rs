//! Requests for one trip at the same moment, or one right after the other.

use std::{cell::Cell, time::Duration};

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::SqlitePool;

use super::{ada, ada_at, create, madeira};
use crate::{
    db,
    testing::{
        TempDb, assert_about, body_json, holds_to_the_second, make_due, next_check_in, plan_check,
        run, scalar, send,
    },
};

#[tokio::test]
async fn changes_at_the_same_moment_are_both_kept() {
    let file = TempDb::new("changes");
    let (app, _, ada) = ada_at(&file.url(), true).await;
    let trip = create(&app, &ada, madeira()).await;
    for (round, origin) in ["MXP", "LIN", "BGY"].iter().cycle().take(20).enumerate() {
        let name = json!({ "name": format!("Madeira {round}") });
        let origins = json!({ "origins": [origin] });
        let (renamed, moved) = tokio::join!(
            send(&app, "PATCH", &trip, &ada, name.clone()),
            send(&app, "PATCH", &trip, &ada, origins.clone()),
        );
        assert_eq!(renamed.status(), StatusCode::OK);
        assert_eq!(moved.status(), StatusCode::OK);
        let read = body_json(send(&app, "GET", &trip, &ada, Value::Null).await).await;
        assert_eq!(read["trip"]["name"], name["name"], "round {round}");
        assert_eq!(read["trip"]["origins"], origins["origins"], "round {round}");
    }
}

#[tokio::test]
async fn blocked_airlines_and_safety_lists_changed_at_the_same_moment_are_both_kept() {
    let file = TempDb::new("blocked");
    let (app, _, ada) = ada_at(&file.url(), true).await;
    let path = "/api/me/blocked-airlines";
    for (round, code) in ["FR", "W4"].iter().cycle().take(20).enumerate() {
        let on = round % 2 == 0;
        let airlines = json!({ "airlines": [code] });
        let lists = json!({ "safetyLists": if on { vec!["eu"] } else { vec![] } });
        let (blocked, listed) = tokio::join!(
            send(&app, "PUT", path, &ada, airlines),
            send(&app, "PUT", path, &ada, lists),
        );
        assert_eq!(blocked.status(), StatusCode::OK);
        assert_eq!(listed.status(), StatusCode::OK);
        let read = body_json(send(&app, "GET", path, &ada, Value::Null).await).await;
        assert_eq!(read["airlines"][0]["code"], *code, "round {round}");
        assert_eq!(read["safetyLists"][0]["on"], on, "round {round}");
    }
}

#[tokio::test]
async fn airlines_blocked_and_allowed_on_two_devices_are_all_kept() {
    let file = TempDb::new("devices");
    let (app, _, ada) = ada_at(&file.url(), true).await;
    let path = "/api/me/blocked-airlines";
    let change = |body| send(&app, "PUT", path, &ada, body);
    change(json!({ "airlines": ["FR"] })).await;
    let (one, two) = tokio::join!(
        change(json!({ "airlines": { "add": ["w4"] } })),
        change(json!({ "airlines": { "remove": ["FR"] }, "safetyLists": { "add": ["eu"] } })),
    );
    assert_eq!(one.status(), StatusCode::OK);
    assert_eq!(two.status(), StatusCode::OK);
    // Removed there already: no error.
    let last = change(json!({ "airlines": { "remove": ["FR"] } })).await;
    let read = body_json(last).await;
    assert_eq!(read["airlines"][0]["code"], "W4");
    assert_eq!(read["airlines"].as_array().unwrap().len(), 1);
    assert_eq!(read["safetyLists"][0]["on"], true);
}

/// The immediate checks the account took.
async fn taken(db: &SqlitePool) -> i64 {
    scalar(db, "SELECT COUNT(*) FROM immediate_checks").await
}

async fn next_check_at(db: &SqlitePool) -> i64 {
    scalar(db, "SELECT next_check_at FROM trips").await
}

#[tokio::test]
async fn check_now_tells_a_due_trip_from_a_planned_one_to_the_second() {
    let (app, db, ada) = ada(true).await;
    let check = format!("{}/check", create(&app, &ada, madeira()).await);
    // How many checks a press costs with the next one planned at `at`.
    let press = async |at| {
        run(&db, "DELETE FROM immediate_checks").await;
        plan_check(&db, at).await;
        let pressed = send(&app, "POST", &check, &ada, Value::Null).await;
        assert_eq!(pressed.status(), StatusCode::ACCEPTED);
        taken(&db).await
    };
    let free = holds_to_the_second(async |now| press(now).await == 0);
    assert!(free.await, "due this very second");
    let made_due = holds_to_the_second(async |now| {
        press(now + 1).await == 1 && next_check_at(&db).await == now
    });
    assert!(made_due.await, "due the next second");
}

#[tokio::test]
async fn check_now_costs_nothing_on_a_trip_that_is_due() {
    let file = TempDb::new("presses");
    let (app, db, ada) = ada_at(&file.url(), true).await;
    // Adding the trip takes one check and makes it due; it stays due until
    // its check is saved.
    let trip = create(&app, &ada, madeira()).await;
    assert_about(next_check_in(&db).await, 0);
    make_due(&db).await;
    let check = format!("{trip}/check");
    let press = || send(&app, "POST", &check, &ada, Value::Null);
    for _ in 0..12 {
        assert_eq!(press().await.status(), StatusCode::ACCEPTED);
    }
    assert_eq!(taken(&db).await, 1);

    let planned = "UPDATE trips SET next_check_at = unixepoch() + 21600";
    run(&db, planned).await;
    // Due 30 seconds before the first press says: the clock may step back
    // between the two.
    let sooner = "CREATE TRIGGER sooner AFTER UPDATE OF next_check_at ON trips
        BEGIN UPDATE trips SET next_check_at = NEW.next_check_at - 30; END";
    run(&db, sooner).await;
    let (one, two) = tokio::join!(press(), press());
    assert_eq!(one.status(), StatusCode::ACCEPTED);
    assert_eq!(two.status(), StatusCode::ACCEPTED);
    assert_eq!(taken(&db).await, 2, "two presses at once, one check");
}

#[tokio::test]
async fn a_search_changed_while_it_is_checked_costs_a_check_or_waits() {
    let file = TempDb::new("changed");
    let (app, db, ada) = ada_at(&file.url(), true).await;
    // Due, as it stays until its check is saved.
    let trip = create(&app, &ada, madeira()).await;
    for stay in [6, 5, 6, 5, 6, 5, 6, 5, 6] {
        make_due(&db).await;
        send(&app, "PATCH", &trip, &ada, json!({ "maxStayDays": stay })).await;
        assert_about(next_check_in(&db).await, 0);
    }
    assert_eq!(taken(&db).await, 10);
    // Another name costs nothing and leaves the check due; so do airports
    // added that are there and removed that are not.
    let same = json!({ "add": ["lin"], "remove": ["TRN"] });
    make_due(&db).await;
    for change in [json!({ "name": "Funchal" }), json!({ "origins": same })] {
        send(&app, "PATCH", &trip, &ada, change).await;
        assert!(next_check_in(&db).await <= 0);
    }

    send(&app, "PATCH", &trip, &ada, json!({ "maxStayDays": 5 })).await;
    assert_about(next_check_in(&db).await, 21_600);
    // The same for a trip due this very second.
    let stay = Cell::new(5);
    let waits = holds_to_the_second(async |now| {
        plan_check(&db, now).await;
        stay.set(11 - stay.get());
        let search = json!({ "maxStayDays": stay.get() });
        send(&app, "PATCH", &trip, &ada, search).await;
        next_check_at(&db).await == now + 21_600
    });
    assert!(waits.await);
}

#[tokio::test]
async fn check_now_while_the_check_is_being_saved_costs_nothing() {
    let file = TempDb::new("save");
    let (app, db, ada) = ada_at(&file.url(), true).await;
    let trip = create(&app, &ada, madeira()).await;
    let check = format!("{trip}/check");
    let mut save = db::begin_write(&db).await.unwrap();
    let saved = "UPDATE trips SET last_checked_at = unixepoch(),
        next_check_at = unixepoch() + 21600";
    sqlx::query(saved).execute(&mut *save).await.unwrap();
    let finish = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        save.commit().await.unwrap();
    };
    let (pressed, ()) = tokio::join!(send(&app, "POST", &check, &ada, Value::Null), finish);
    assert_eq!(pressed.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body_json(pressed).await["code"], "checked_recently");
    assert_eq!(taken(&db).await, 1, "only the new trip's");
}

#[tokio::test]
async fn a_new_trip_of_an_account_removed_meanwhile_answers_401() {
    let (app, db, ada) = ada(true).await;
    // Gone once the trip was saved, before its immediate check is counted.
    let gone = "CREATE TRIGGER gone BEFORE INSERT ON immediate_checks
        BEGIN DELETE FROM users WHERE id = NEW.user_id; END";
    run(&db, gone).await;
    let created = send(&app, "POST", "/api/trips", &ada, madeira()).await;
    assert_eq!(created.status(), StatusCode::UNAUTHORIZED);
}
