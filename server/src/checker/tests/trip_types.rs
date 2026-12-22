//! A one-way trip and an open jaw, from Travelpayouts' one-way fares to the
//! trip's options, its lowest price and its alert.

use std::{path::Path, time::Duration};

use axum::{Router, http::StatusCode};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::query_param};

use super::{day, new_lows::recorded, scalar};
use crate::{
    airports,
    checker::Checker,
    db,
    http::app,
    providers::{Engine, testing::travelpayouts},
    state::AppState,
    testing::{SECRET_URL, body_json, notifier, send, signed_in},
    trips::TripSettings,
};

/// A Travelpayouts one-way answer from `from` to `to`: a fare per day,
/// counted from today.
fn fares(from: &str, to: &str, days: &[(i64, u32)]) -> ResponseTemplate {
    let entry = |(days, price): &(i64, u32)| {
        json!({
            "origin_airport": from, "destination_airport": to, "price": price,
            "airline": "FR", "flight_number": "1234", "transfers": 0, "duration": 240,
            "departure_at": format!("{}T08:00:00+01:00", day(*days)),
            "link": format!("/search/{from}{to}{days}"),
        })
    };
    let data: Vec<Value> = days.iter().map(entry).collect();
    let body = json!({ "success": true, "currency": "eur", "data": data });
    ResponseTemplate::new(200).set_body_json(body)
}

/// Ada with a notification URL and `trip`, made through the API, then one
/// check of it on Travelpayouts at `server`. Returns the trip as the API
/// shows it after the check.
async fn checked(trip: Value, server: &MockServer) -> (SqlitePool, Value) {
    airports::init().unwrap();
    let db = db::connect("sqlite::memory:").await.unwrap();
    let state = AppState::new(db.clone(), None).with_trips(TripSettings::default());
    let app: Router = app(state.clone(), Path::new("missing"));
    let ada = signed_in(&app, &db, "ada").await;
    let created = send(&app, "POST", "/api/trips", &ada, trip).await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let urls = json!({ "urls": [SECRET_URL] });
    send(&app, "PUT", "/api/me/notifications", &ada, urls).await;

    // Alerts are recorded only when the server can send them.
    let state = state.with_notifier(notifier(server));
    let engine = Engine::new(vec![travelpayouts(&server.uri())], db.clone());
    assert_eq!(Checker::new(engine, &state).step().await, Duration::ZERO);
    let shown = send(&app, "GET", "/api/trips/1", &ada, Value::Null).await;
    (db, body_json(shown).await)
}

#[tokio::test]
async fn a_one_way_trip_keeps_each_fare_as_it_is() {
    let server = MockServer::start().await;
    // The fare 50 days out leaves after the window.
    let answer = fares("MXP", "FNC", &[(31, 60), (33, 45), (50, 10)]);
    let one_way = Mock::given(query_param("one_way", "true")).and(query_param("origin", "MXP"));
    one_way.respond_with(answer).mount(&server).await;
    let trip = json!({
        "tripType": "one_way", "origins": ["MXP"], "destinations": ["FNC"],
        "earliestDeparture": day(30), "latestReturn": day(45),
    });

    let (db, shown) = checked(trip, &server).await;
    assert_eq!(shown["trip"]["tripType"], "one_way");
    assert_eq!(shown["trip"]["minStayDays"], Value::Null);
    let best = &shown["cheapest"][0];
    assert_eq!(best["price"]["amount"], 4_500);
    assert_eq!(best["departureDate"], day(33).to_string());
    assert_eq!(best["returnDate"], Value::Null);
    assert_eq!(best["returnOrigin"], Value::Null);
    assert_eq!(best["returnTicket"], Value::Null);
    assert_eq!(
        best["bookingUrl"],
        "https://www.aviasales.com/search/MXPFNC33"
    );
    assert_eq!(shown["cheapest"].as_array().unwrap().len(), 2);
    assert_eq!(scalar(&db, "SELECT lowest_price FROM trips").await, 4_500);
    let alerts = [("first_price".to_owned(), 4_500, None)];
    assert_eq!(recorded(&db).await, alerts);
    let no_return = "SELECT COUNT(*) FROM alerts WHERE return_date IS NULL";
    assert_eq!(scalar(&db, no_return).await, 1);
}

#[tokio::test]
async fn an_open_jaw_is_two_tickets_each_with_its_link() {
    let server = MockServer::start().await;
    let out = fares("MXP", "OPO", &[(31, 60), (33, 45)]);
    Mock::given(query_param("origin", "MXP"))
        .respond_with(out)
        .mount(&server)
        .await;
    // 44 days out is a longer stay than the trip takes after either.
    let back = fares("LIS", "MXP", &[(37, 30), (38, 20), (44, 5)]);
    Mock::given(query_param("origin", "LIS"))
        .respond_with(back)
        .mount(&server)
        .await;
    // Out to Porto, back from Lisbon to where it left: the default.
    let trip = json!({
        "tripType": "open_jaw", "origins": ["MXP"], "destinations": ["OPO"],
        "returnOrigins": ["LIS"],
        "earliestDeparture": day(30), "latestReturn": day(45),
        "minStayDays": 5, "maxStayDays": 7,
    });

    let (db, shown) = checked(trip, &server).await;
    assert_eq!(shown["trip"]["returnDestinations"], json!(["MXP"]));
    let best = &shown["cheapest"][0];
    assert_eq!(best["price"]["amount"], 6_500);
    let way_back = (&best["returnOrigin"], &best["returnDestination"]);
    assert_eq!(way_back, (&json!("LIS"), &json!("MXP")));
    assert_eq!(best["returnDate"], day(38).to_string());
    assert_eq!(
        best["bookingUrl"],
        "https://www.aviasales.com/search/MXPOPO33"
    );
    let ticket = json!({
        "price": { "amount": 2_000, "currency": "EUR" },
        "bookingUrl": "https://www.aviasales.com/search/LISMXP38",
    });
    assert_eq!(best["returnTicket"], ticket);
    let flight = (&best["returnAirline"], &best["returnFlightNumber"]);
    assert_eq!(flight, (&json!("FR"), &json!("FR1234")));
    let history = "SELECT COUNT(*) FROM price_history WHERE return_airline = 'FR'";
    assert_eq!(scalar(&db, history).await, 1);
    assert_eq!(scalar(&db, "SELECT lowest_price FROM trips").await, 6_500);
    let alert = "SELECT return_price_minor FROM alerts WHERE return_origin = 'LIS'";
    assert_eq!(scalar(&db, alert).await, 2_000);
}

/// An open jaw out to Porto and back from Lisbon, checked with the fares
/// `out` and `back`; returns the source's report.
async fn half(out: &[(i64, u32)], back: &[(i64, u32)], filters: Value) -> Value {
    let server = MockServer::start().await;
    for (from, to, days) in [("MXP", "OPO", out), ("LIS", "MXP", back)] {
        let answer = fares(from, to, days);
        let asked = Mock::given(query_param("origin", from));
        asked.respond_with(answer).mount(&server).await;
    }
    let mut trip = json!({
        "tripType": "open_jaw", "origins": ["MXP"], "destinations": ["OPO"],
        "returnOrigins": ["LIS"],
        "earliestDeparture": day(30), "latestReturn": day(45),
        "minStayDays": 5, "maxStayDays": 7,
    });
    trip.as_object_mut()
        .unwrap()
        .extend(filters.as_object().unwrap().clone());
    let (_, shown) = checked(trip, &server).await;
    assert_eq!(shown["cheapest"], json!([]));
    shown["sources"][0].clone()
}

#[tokio::test]
async fn half_a_trip_is_reported_with_the_half_that_was_found() {
    let found = |report: Value| {
        (
            report["prices"].clone(),
            report["faresOut"].clone(),
            report["faresBack"].clone(),
        )
    };
    let out = [(31, 60), (33, 45)];
    // Out, nothing back; back, nothing out (34 is too early for any stay).
    let only_out = found(half(&out, &[], json!({})).await);
    assert_eq!(only_out, (json!(0), json!(2), json!(0)));
    let only_back = found(half(&[], &[(34, 30), (38, 20)], json!({})).await);
    assert_eq!(only_back, (json!(0), json!(0), json!(1)));
    // Counted after the filters: fares out that cannot leave do not count.
    let never = day(30).weekday().to_string().to_lowercase();
    let never = json!({ "departureWeekdays": [never] });
    let filtered = found(half(&out, &[], never).await);
    assert_eq!(filtered, (json!(0), json!(0), json!(0)));
}
