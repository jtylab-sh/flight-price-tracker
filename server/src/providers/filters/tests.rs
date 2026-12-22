use time::macros::date;

use super::*;
use crate::{money::Currency, providers::Source};

/// Thursday 4 February to Thursday 11 February 2027.
fn quote() -> Quote {
    Quote {
        origin: "MXP".into(),
        destination: "FNC".into(),
        departure_date: date!(2027 - 02 - 04),
        return_date: Some(date!(2027 - 02 - 11)),
        return_route: None,
        return_ticket: None,
        return_airline: None,
        return_flight_number: None,
        price: 13_100,
        currency: Currency::Eur,
        airline: Some("TP".into()),
        other_airlines: Vec::new(),
        flight_number: None,
        stops_out: Some(1),
        stops_back: None,
        duration_out_minutes: Some(330),
        duration_back_minutes: None,
        observed_at: 0,
        expires_at: 0,
        source: Source::Serpapi,
        booking_url: None,
    }
}

#[test]
fn no_filter_lets_everything_through() {
    assert!(Filters::default().passes(&quote(), false));
}

#[test]
fn known_values_are_compared_and_unknown_ones_pass_only_when_vouched() {
    let direct = Filters {
        max_stops: Some(0),
        ..Filters::default()
    };
    assert!(!direct.passes(&quote(), true), "one stop out");
    let one_stop = Filters {
        max_stops: Some(1),
        ..Filters::default()
    };
    assert!(!one_stop.passes(&quote(), false), "stops back unknown");
    assert!(one_stop.passes(&quote(), true));
    let short = Filters {
        max_travel_minutes: Some(300),
        ..Filters::default()
    };
    assert!(!short.passes(&quote(), true), "330 minutes out");
}

#[test]
fn weekdays_are_the_local_dates_of_each_way() {
    let thursdays = Weekdays::of(&[Weekday::Thursday]);
    let filters = Filters {
        departure_weekdays: thursdays,
        return_weekdays: thursdays,
        ..Filters::default()
    };
    assert!(filters.passes(&quote(), false));
    let friday_back = Filters {
        return_weekdays: Weekdays::of(&[Weekday::Friday, Weekday::Saturday]),
        ..filters
    };
    assert!(!friday_back.passes(&quote(), false));
    assert_eq!(
        Weekdays::of(&[Weekday::Sunday, Weekday::Monday]).list(),
        [Weekday::Monday, Weekday::Sunday]
    );
}

#[test]
fn a_one_way_has_no_way_back_to_filter() {
    let filters = Filters {
        max_stops: Some(1),
        return_weekdays: Weekdays::of(&[Weekday::Friday]),
        ..Filters::default()
    };
    assert!(!filters.passes(&quote(), false), "stops back unknown");
    let one_way = Quote {
        return_date: None,
        ..quote()
    };
    assert!(filters.passes(&one_way, false));
}

#[test]
fn a_blocked_airline_or_an_unknown_one_is_left_out() {
    let blocked = |codes: &[&str]| Filters {
        blocked_airlines: codes.iter().map(|code| (*code).to_owned()).collect(),
        ..Filters::default()
    };
    assert!(!blocked(&["TP"]).passes(&quote(), true));
    assert!(blocked(&["FR"]).passes(&quote(), false));
    let unknown = Quote {
        airline: None,
        ..quote()
    };
    assert!(!blocked(&["FR"]).passes(&unknown, false));
    assert!(blocked(&["FR"]).passes(&unknown, true));
    let mixed = Quote {
        other_airlines: vec!["u2".into()],
        ..quote()
    };
    assert!(
        !blocked(&["U2"]).passes(&mixed, true),
        "any airline, any case"
    );
    let back = Quote {
        return_airline: Some("W4".into()),
        ..quote()
    };
    assert!(!blocked(&["W4"]).passes(&back, true), "either ticket");
    assert_eq!(Weekdays::of(&Weekday::ALL), Weekdays::default());
}
