mod failures;
mod http;
mod limit;
mod retry;

use axum::{extract::Query, http::Uri};
use serde_json::{Value, json};
use time::{Date, macros::date};

use super::search::{ExploreParams, Search};
use crate::{
    airports,
    money::Currency,
    providers::{
        Quote,
        testing::{checked_quote, travelpayouts_quotes},
    },
};

/// Real `prices_for_dates` entries from Malpensa, February 2027: PMO 29 (6
/// days), BCN 30 (U2, 7), TIA 30 (6, back 1 March), AGP 35 (U2, 7), BTS 37
/// (7), ARN 66 (one stop each way, 6), and TIA 28 (8 days) and BCN 34 (13
/// days) outside a 5 to 7 day stay.
const SAMPLE: &str = include_str!("../../../tests/fixtures/travelpayouts/prices_for_dates.json");

fn search(query: &str, today: Date) -> Result<Search, crate::error::AppError> {
    let uri: Uri = format!("/api/explore?{query}").parse().unwrap();
    let Query(params) = Query::<ExploreParams>::try_from_uri(&uri).unwrap();
    Search::check(params, today)
}

fn sample() -> Vec<Quote> {
    travelpayouts_quotes(SAMPLE, Currency::Eur)
}

/// "PMO 29": destination and whole euros, in the order answered.
fn found(search: &Search, left_out: &[&str]) -> Vec<String> {
    let left_out = left_out.iter().map(|code| (*code).to_owned()).collect();
    let quotes = search.cheapest(sample(), left_out).into_iter();
    quotes
        .map(|q| format!("{} {}", q.destination, q.price / 100))
        .collect()
}

#[test]
fn one_round_trip_per_destination_cheapest_first_within_the_stay() {
    airports::init().unwrap();
    let today = date!(2027 - 01 - 15);
    let feb = "month=2027-02&minStayDays=5&maxStayDays=7";
    let milan = search(&format!("origins=mxp,LIN&{feb}"), today).unwrap();
    let all = ["PMO 29", "BCN 30", "TIA 30", "AGP 35", "BTS 37", "ARN 66"];
    assert_eq!(found(&milan, &[]), all);
    // Blocked airlines and safety lists leave out easyJet's BCN and AGP.
    let without_u2 = ["PMO 29", "TIA 30", "BTS 37", "ARN 66"];
    assert_eq!(found(&milan, &["U2"]), without_u2);
    // Stockholm's ticket is RR, but its first flight is Wizz Air's (W4).
    let without_w4 = ["PMO 29", "BCN 30", "AGP 35", "BTS 37"];
    assert_eq!(found(&milan, &["W4"]), without_w4);
    let direct = search(&format!("origins=MXP&{feb}&direct=true"), today);
    assert_eq!(found(&direct.unwrap(), &[]), all[..5]);
    let cheap = search(&format!("origins=MXP&{feb}&maxPrice=3000"), today);
    assert_eq!(found(&cheap.unwrap(), &[]), all[..3]);
    // Bari only: Malpensa's fares are not Bari's.
    let bari = search(&format!("origins=BRI&{feb}"), today).unwrap();
    assert!(found(&bari, &[]).is_empty());
    // On 5 February the 1st has left; 8 days takes the cheaper Tirana.
    let later = "origins=MXP&month=2027-02&minStayDays=6&maxStayDays=8";
    let later = search(later, date!(2027 - 02 - 05)).unwrap();
    let left = ["TIA 28", "PMO 29", "BCN 30", "AGP 35", "ARN 66"];
    assert_eq!(found(&later, &[]), left);
}

#[test]
fn every_broken_rule_is_reported() {
    airports::init().unwrap();
    let today = date!(2027 - 01 - 15);
    let fields = |query: &str| {
        let refused = search(query, today).unwrap_err();
        let crate::error::AppError::Rules(broken) = refused else {
            panic!("{refused:?}");
        };
        let named = broken.iter().map(|v| serde_json::to_value(v).unwrap());
        named.collect::<Vec<Value>>()
    };
    let broken = fields("origins=XXX&month=2026-12&minStayDays=0&maxStayDays=31&maxPrice=0");
    let expected = [
        json!({"field": "origins", "code": "unknown_airport"}),
        json!({"field": "minStayDays", "code": "out_of_range"}),
        json!({"field": "maxStayDays", "code": "out_of_range"}),
        json!({"field": "month", "code": "in_the_past"}),
        json!({"field": "maxPrice", "code": "out_of_range"}),
    ];
    assert_eq!(broken, expected);
    let broken = fields("origins=,&month=2028-02&minStayDays=7&maxStayDays=5");
    let expected = [
        json!({"field": "origins", "code": "required"}),
        json!({"field": "maxStayDays", "code": "shorter_than_min"}),
        json!({"field": "month", "code": "too_far_ahead"}),
    ];
    assert_eq!(broken, expected);
    let thirteen = "MXP,LIN,BGY,FCO,CIA,NAP,VCE,BLQ,PSA,FLR,TRN,GOA,CAG";
    let query = format!("origins={thirteen}&month=2027-02&minStayDays=5&maxStayDays=7");
    assert_eq!(
        fields(&query),
        [json!({"field": "origins", "code": "too_many"})]
    );
    // The month still running is open.
    assert!(
        search(
            "origins=MXP&month=2027-01&minStayDays=5&maxStayDays=7",
            today
        )
        .is_ok()
    );
}

/// February 2027 round trips from Malpensa, 6 days: `(to, price, day out,
/// airline)`.
fn made_up(entries: &[(&str, u32, u8, &str)]) -> Vec<Quote> {
    let data: Vec<Value> = entries
        .iter()
        .map(|(to, price, day, airline)| {
            json!({"origin_airport": "MXP", "destination_airport": to, "price": price,
                "airline": airline, "flight_number": "<i>", "transfers": 0, "return_transfers": 0,
                "departure_at": format!("2027-02-{day:02}T08:00:00+01:00"),
                "return_at": format!("2027-02-{:02}T20:00:00+01:00", day + 6)})
        })
        .collect();
    let body = json!({"success": true, "currency": "eur", "data": data});
    travelpayouts_quotes(&body.to_string(), Currency::Eur)
}

#[test]
fn only_known_airports_and_well_formed_fields_are_kept() {
    airports::init().unwrap();
    let query = "origins=MXP,LIN&month=2027-02&minStayDays=5&maxStayDays=7";
    let milan = search(query, date!(2027 - 01 - 15)).unwrap();
    let quotes = made_up(&[
        ("lin", 10, 1, "FR"),
        ("ZZZ", 11, 1, "FR"),
        ("", 12, 1, "FR"),
        ("<b>x</b>", 13, 1, "FR"),
        ("pmo", 20, 2, "fr"),
        ("BCN", 21, 2, "<script>"),
    ]);
    let quotes: Vec<Quote> = quotes.into_iter().filter_map(checked_quote).collect();
    let found = milan.cheapest(quotes.clone(), Vec::new());
    let names: Vec<(&str, Option<&str>)> = found
        .iter()
        .map(|quote| (quote.destination.as_str(), quote.airline.as_deref()))
        .collect();
    assert_eq!(names, [("PMO", Some("FR")), ("BCN", None)]);
    assert!(found.iter().all(|quote| quote.flight_number.is_none()));
    // An airline that is not a code is unknown: left out once any is blocked.
    let blocking = milan.cheapest(quotes, vec!["U2".into()]);
    assert_eq!(blocking.len(), 1);
}

#[test]
fn ties_go_to_the_earlier_departure_then_the_code() {
    airports::init().unwrap();
    let query = "origins=MXP&month=2027-02&minStayDays=5&maxStayDays=7";
    let malpensa = search(query, date!(2027 - 01 - 15)).unwrap();
    let quotes = made_up(&[
        ("PMO", 30, 9, "FR"),
        ("CAG", 30, 9, "FR"),
        ("BCN", 30, 3, "FR"),
        ("BCN", 30, 1, "FR"),
    ]);
    let found = malpensa.cheapest(quotes, Vec::new());
    let order: Vec<(&str, u8)> = found
        .iter()
        .map(|quote| (quote.destination.as_str(), quote.departure_date.day()))
        .collect();
    assert_eq!(order, [("BCN", 1), ("CAG", 9), ("PMO", 9)]);
}
