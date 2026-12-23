//! One-way fares, for one-way trips and open jaws.

use serde_json::json;
use time::macros::date;

use super::provider;
use crate::{
    money::Currency,
    providers::{CheckFailure, Provider, testing::tokyo, travelpayouts::answer},
};

/// Three fares Travelpayouts gave for Malpensa to Madeira in February 2027,
/// links shortened.
const ONE_WAY: &str = include_str!("../../../../tests/fixtures/travelpayouts/one_way.json");

#[test]
fn each_way_is_asked_per_route_and_month() {
    let requests = provider("https://api.travelpayouts.com/").plan(&tokyo(), &[]);

    // Two ways out in April; two ways back, in April and in May.
    assert_eq!(requests.len(), 6);
    let first = &requests[0];
    assert_eq!(first.url.path(), "/aviasales/v3/prices_for_dates");
    let query: Vec<(String, String)> = first.url.query_pairs().into_owned().collect();
    let pairs: Vec<(&str, &str)> = query
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect();
    let expected = [
        ("origin", "MXP"),
        ("destination", "NRT"),
        ("departure_at", "2027-04"),
        ("one_way", "true"),
        ("sorting", "price"),
        ("limit", "1000"),
        ("currency", "eur"),
    ];
    assert_eq!(pairs, expected);
    assert_eq!(first.cache_key, "travelpayouts:one_way:MXP:NRT:2027-04:eur");
    let last = "travelpayouts:one_way:ITM:MXP:2027-05:eur";
    assert_eq!(requests[5].cache_key, last);
}

#[test]
fn a_one_way_answer_is_fares_not_round_trips() {
    let answer = answer::read(ONE_WAY.as_bytes(), Currency::Eur, 9, true).unwrap();

    assert!(answer.quotes.is_empty());
    let found: Vec<_> = answer
        .legs
        .iter()
        .map(|leg| (leg.date, leg.price, leg.stops, leg.duration_minutes))
        .collect();
    // The travel time counts the wait between flights: two days in Porto.
    let expected = [
        (date!(2027 - 02 - 17), 4_800, Some(1), Some(645)),
        (date!(2027 - 02 - 25), 5_100, Some(1), Some(3_485)),
        (date!(2027 - 02 - 16), 5_900, Some(1), Some(860)),
    ];
    assert_eq!(found, expected);
    let leg = &answer.legs[2];
    assert_eq!(
        (leg.origin.as_str(), leg.destination.as_str()),
        ("MXP", "FNC")
    );
    assert_eq!(leg.flight_number.as_deref(), Some("FR2756"));
    // Sold as Ryanair, flown first by easyJet (`t=U2...`).
    assert_eq!(leg.other_airlines, ["U2"]);
    let link = "https://www.aviasales.com/search/MXP1602FNC1?t=U218028140001802862000000860\
        MXPSTNLGWFNC_7e36b6032acc4b69557dd83a877096e9_5238";
    assert_eq!(leg.booking_url.as_deref(), Some(link));
    // Each kind is read only where it was asked: else the format changed.
    let as_round_trips = answer::read(ONE_WAY.as_bytes(), Currency::Eur, 9, false);
    assert_eq!(as_round_trips.unwrap_err().failure, CheckFailure::BadAnswer);
    let as_one_way = answer::read(super::SAMPLE.as_bytes(), Currency::Eur, 9, true);
    assert_eq!(as_one_way.unwrap_err().failure, CheckFailure::BadAnswer);
}

#[test]
fn text_that_is_no_code_or_link_is_not_kept() {
    let fare = |airline: String, number: String, link: String| {
        let entry = json!({
            "origin_airport": "MXP", "destination_airport": "FNC", "price": 40,
            "departure_at": "2027-02-16T08:00:00+01:00",
            "airline": airline, "flight_number": number, "link": link,
        });
        let body = json!({ "success": true, "currency": "eur", "data": [entry] }).to_string();
        let answer = answer::read(body.as_bytes(), Currency::Eur, 9, true).unwrap();
        let leg = answer.legs.into_iter().next().unwrap();
        (leg.airline, leg.flight_number, leg.booking_url)
    };
    let long = |text: &str| text.repeat(1500);
    let nothing = (None, None, None);
    let link = format!("/{}", long("ab"));
    assert_eq!(fare(long("A"), long("1234"), link), nothing);
    assert_eq!(
        fare("<i>".into(), "<b>".into(), "//evil".repeat(400)),
        nothing
    );
    let (airline, number, link) = fare("fr".into(), "2756".into(), "/search/x".into());
    assert_eq!(airline.as_deref(), Some("FR"));
    assert_eq!(number.as_deref(), Some("FR2756"));
    assert!(link.unwrap().ends_with("aviasales.com/search/x"));
}
