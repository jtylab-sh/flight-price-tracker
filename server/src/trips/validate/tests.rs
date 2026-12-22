use time::macros::date;

use super::*;

const TODAY: Date = date!(2026 - 12 - 22);

fn madeira() -> NewTrip {
    serde_json::from_value(serde_json::json!({
        "name": "  Madeira ",
        "origins": ["mxp", "LIN", " BGY", "MXP"],
        "destinations": ["FNC"],
        "earliestDeparture": "2027-01-01",
        "latestReturn": "2027-03-28",
        "minStayDays": 5,
        "maxStayDays": 7,
    }))
    .unwrap()
}

/// The rules the changed trip breaks, as `field:code`.
fn broken(change: impl FnOnce(&mut NewTrip)) -> Vec<String> {
    let mut trip = madeira();
    change(&mut trip);
    match check(trip, Currency::Eur, None, TODAY) {
        Err(AppError::Rules(broken)) => broken
            .iter()
            .map(|violation| {
                let violation = serde_json::to_value(violation).unwrap();
                let text = |key: &str| violation[key].as_str().unwrap().to_owned();
                format!("{}:{}", text("field"), text("code"))
            })
            .collect(),
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn a_good_trip_is_cleaned_up() {
    airports::init().unwrap();
    let trip = check(madeira(), Currency::Eur, None, TODAY).unwrap();
    assert_eq!(trip.name.as_deref(), Some("Madeira"));
    assert_eq!(trip.search, crate::providers::testing::madeira());
    assert_eq!(trip.check_interval_minutes, None);
    assert_eq!(trip.sources, None);
    assert!(trip.new_search);
}

#[test]
fn sources_keep_their_order_once_each_and_empty_is_the_default() {
    airports::init().unwrap();
    let mut trip = madeira();
    trip.sources = Some(vec![Source::Ryanair, Source::Serpapi, Source::Ryanair]);
    let valid = check(trip, Currency::Eur, None, TODAY).unwrap();
    assert_eq!(valid.sources, Some(vec![Source::Ryanair, Source::Serpapi]));
    let mut empty = madeira();
    empty.sources = Some(Vec::new());
    assert_eq!(
        check(empty, Currency::Eur, None, TODAY).unwrap().sources,
        None
    );
}

#[test]
fn every_broken_rule_is_reported() {
    airports::init().unwrap();
    let many = [
        "FCO", "CIA", "NAP", "TRN", "VCE", "BLQ", "PSA", "FLR", "CTA", "PMO",
    ];
    let all = broken(|trip| {
        trip.origins.extend(["XXX", "FNC"].map(String::from));
        trip.destinations.extend(many.map(String::from));
        trip.latest_return = date!(2027 - 07 - 31);
        trip.max_stay_days = 31;
        trip.check_interval_minutes = Some(5);
        trip.name = Some(format!("a\u{7}{}", "b".repeat(100)));
    });
    let expected = [
        "origins:unknown_airport",
        "destinations:overlap",
        "destinations:too_many",
        "checkIntervalMinutes:not_a_choice",
        "name:too_long",
        "name:control_characters",
        "latestReturn:window_too_long",
        "maxStayDays:out_of_range",
    ];
    assert_eq!(all, expected);

    let empty = broken(|trip| trip.destinations.clear());
    assert_eq!(empty, ["destinations:required"]);
    let reversed = broken(|trip| trip.latest_return = date!(2027 - 01 - 01));
    assert_eq!(reversed, ["latestReturn:return_before_departure"]);
    assert_eq!(
        broken(|trip| trip.min_stay_days = 8),
        ["maxStayDays:shorter_than_min"]
    );
    let tight = |trip: &mut NewTrip| trip.latest_return = date!(2027 - 01 - 04);
    assert_eq!(broken(tight), ["minStayDays:stay_longer_than_window"]);
}

#[test]
fn only_a_new_search_must_be_timely() {
    airports::init().unwrap();
    let late = |trip: &mut NewTrip| {
        trip.earliest_departure = date!(2028 - 01 - 01);
        trip.latest_return = date!(2028 - 01 - 20);
    };
    assert_eq!(broken(late), ["earliestDeparture:too_far_ahead"]);

    // On 24 March the last 5-day stay, back on the 28th, has left.
    let current = check(madeira(), Currency::Eur, None, TODAY).unwrap();
    let over = date!(2027 - 03 - 24);
    let recheck = |trip| check(trip, Currency::Eur, Some(&current.search), over);
    assert!(!recheck(madeira()).unwrap().new_search);
    let mut moved = madeira();
    moved.earliest_departure = date!(2027 - 01 - 02);
    let refused = recheck(moved).unwrap_err();
    assert!(refused.to_string().contains("window is over"), "{refused}");
}

#[test]
fn the_filter_limits_are_the_ones_the_messages_state() {
    // `Violation::message` in `error/codes.rs` words them: change both.
    assert_eq!(STOP_CHOICES, [0, 1, 2]);
    assert_eq!(TRAVEL_MINUTES, 60..=2880);
    assert_eq!(PASSENGERS, 1..=9);
}
