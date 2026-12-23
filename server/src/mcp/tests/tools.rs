use serde_json::{Value, json};

use super::{ada, ask, call, refused};
use crate::{
    dates,
    testing::{body_json, madeira, new_key, send, signed_in},
};

#[tokio::test]
async fn an_agent_adds_the_madeira_trip() {
    let (app, db, ada) = ada().await;
    let key = new_key(&app, &ada, "change").await;

    let found = call(&app, &key, "find_airports", json!({ "query": "Madeira" })).await;
    assert_eq!(found["airports"][0]["code"], "FNC");
    let added = call(&app, &key, "create_trip", madeira()).await;
    assert_eq!(added["trip"]["name"], "Madeira");
    let id = added["trip"]["id"].clone();
    let one = json!({ "tripId": id });

    // What a check would have found.
    let departure = dates::add_days(dates::today(), 31).unwrap().to_string();
    sqlx::query(
        "INSERT INTO trip_options (trip_id, user_id, origin, destination, departure_date,
            return_date, return_origin, return_destination, price_minor, currency, source,
            observed_at, expires_at)
        SELECT id, user_id, 'MXP', 'FNC', ?1, ?1, 'FNC', 'MXP', 9850, 'EUR', 'ryanair',
            unixepoch(), 4102444800 FROM trips",
    )
    .bind(&departure)
    .execute(&db)
    .await
    .unwrap();
    let read = call(&app, &key, "get_trip", one.clone()).await;
    assert_eq!(read["trip"]["best"]["price"]["amount"], 9850);
    assert_eq!(read["cheapest"][0]["departureDate"], departure);
    assert!(read.get("history").is_none());
    let listed = call(&app, &key, "list_trips", json!({})).await;
    assert_eq!(listed["trips"][0]["id"], id);

    let queued = call(&app, &key, "check_trip", one).await;
    assert_eq!(queued["trip"]["id"], id);
    let pause = json!({ "tripId": id, "changes": { "paused": true } });
    let paused = call(&app, &key, "change_trip", pause).await;
    assert_eq!(paused["trip"]["status"], "paused");
    // The same trip, for the person.
    let trips = body_json(send(&app, "GET", "/api/trips", &ada, Value::Null).await).await;
    assert_eq!(trips[0]["paused"], true);
}

#[tokio::test]
async fn refusals_say_what_to_do() {
    let (app, db, ada) = ada().await;
    let key = new_key(&app, &ada, "change").await;
    let with = |field: &str, value: Value| {
        let mut trip = madeira();
        trip[field] = value;
        trip
    };
    for (trip, words) in [
        (
            with("origins", json!(["XXX"])),
            "origins: unknown airport code (find_airports",
        ),
        (
            with("earliestDeparture", json!("next week")),
            "earliestDeparture: ",
        ),
        (with("latestReturn", json!("2020-01-01")), "latestReturn: "),
        (
            with("checkIntervalMinutes", json!(7)),
            "[60, 180, 360, 720, 1440]",
        ),
        (with("class", json!("business")), "unknown field `class`"),
        (json!({}), "missing field `origins`"),
    ] {
        let said = refused(&app, &key, "create_trip", trip).await;
        assert!(said.contains(words), "{said}");
    }
    let abroad = json!({ "query": "Milan, Italy" });
    let abroad = refused(&app, &key, "find_airports", abroad).await;
    assert!(abroad.contains("without its country"), "{abroad}");
    let long = |length| json!({ "query": "z".repeat(length) });
    let longest = refused(&app, &key, "find_airports", long(100)).await;
    assert!(longest.contains("no airport found"), "{longest}");
    let too_long = refused(&app, &key, "find_airports", long(101)).await;
    assert!(too_long.contains("at most 100 characters"), "{too_long}");
    let nowhere = refused(&app, &key, "get_trip", json!({ "tripId": 99 })).await;
    assert!(nowhere.contains("list_trips"), "{nowhere}");

    let added = call(&app, &key, "create_trip", madeira()).await;
    let one = json!({ "tripId": added["trip"]["id"] });
    sqlx::query("UPDATE trips SET last_checked_at = unixepoch() - 600")
        .execute(&db)
        .await
        .unwrap();
    let early = refused(&app, &key, "check_trip", one.clone()).await;
    assert!(early.contains("possible in 50 min"), "{early}");

    // What broke stays in the log.
    sqlx::query("ALTER TABLE trips RENAME TO gone")
        .execute(&db)
        .await
        .unwrap();
    let broken = refused(&app, &key, "list_trips", json!({})).await;
    assert_eq!(broken, "database error");

    let unknown = json!({ "name": "delete_trip", "arguments": one });
    let unknown = ask(&app, &key, "tools/call", unknown).await;
    assert_eq!(unknown["error"]["code"], -32602, "{unknown}");
}

#[tokio::test]
async fn a_read_key_changes_nothing_and_nobody_reaches_anothers_trip() {
    let (app, db, ada) = ada().await;
    let bob = signed_in(&app, &db, "bob").await;
    let change = new_key(&app, &ada, "change").await;
    let added = call(&app, &change, "create_trip", madeira()).await;
    let one = json!({ "tripId": added["trip"]["id"] });
    let pause = json!({ "tripId": added["trip"]["id"], "changes": { "paused": true } });
    let writes = [
        ("create_trip", madeira()),
        ("change_trip", pause),
        ("check_trip", one.clone()),
    ];

    let read = new_key(&app, &ada, "read").await;
    for (tool, arguments) in writes.clone() {
        let said = refused(&app, &read, tool, arguments).await;
        assert!(said.contains("can only read"), "{said}");
    }
    let bobs = new_key(&app, &bob, "change").await;
    for (tool, arguments) in writes.into_iter().skip(1).chain([("get_trip", one)]) {
        let said = refused(&app, &bobs, tool, arguments).await;
        assert!(said.contains("no such trip"), "{said}");
    }
    let his = call(&app, &bobs, "list_trips", json!({})).await;
    assert_eq!(his["trips"], json!([]));
    let hers = call(&app, &read, "list_trips", json!({})).await;
    assert_eq!(hers["trips"].as_array().unwrap().len(), 1);
    assert_eq!(hers["trips"][0]["paused"], false);
}
