use time::macros::date;

use super::*;
use crate::providers::Weekday;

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
        trip.max_stay_days = Some(31);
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
        broken(|trip| trip.min_stay_days = Some(8)),
        ["maxStayDays:shorter_than_min"]
    );
    let tight = |trip: &mut NewTrip| trip.latest_return = date!(2027 - 01 - 04);
    assert_eq!(broken(tight), ["minStayDays:stay_longer_than_window"]);
}

#[test]
fn a_new_search_needs_dates_that_fit_its_weekdays() {
    airports::init().unwrap();
    let friday_to = |back: Weekday| {
        move |trip: &mut NewTrip| {
            trip.departure_weekdays = vec![Weekday::Friday];
            trip.return_weekdays = vec![back];
        }
    };
    // 5 to 7 days after a Friday is a Wednesday, a Thursday or a Friday.
    let never = broken(friday_to(Weekday::Sunday));
    assert_eq!(never, ["departureWeekdays:no_dates"]);
    let mut thursday = madeira();
    friday_to(Weekday::Thursday)(&mut thursday);
    let current = check(thursday, Currency::Eur, None, TODAY).unwrap();
    // The last Friday out is 19 March: on the 20th none is left, but the
    // trip can still be renamed.
    let late = date!(2027 - 03 - 20);
    let mut trip = madeira();
    friday_to(Weekday::Thursday)(&mut trip);
    let again = check(trip, Currency::Eur, None, late).unwrap_err();
    assert!(again.to_string().contains("weekdays"), "{again}");
    let mut renamed = madeira();
    friday_to(Weekday::Thursday)(&mut renamed);
    assert!(check(renamed, Currency::Eur, Some(&current.search), late).is_ok());

    let one_way = as_type(TripType::OneWay, |trip| {
        (trip.min_stay_days, trip.max_stay_days) = (None, None);
        trip.latest_return = date!(2027 - 01 - 02);
        trip.departure_weekdays = vec![Weekday::Monday];
    });
    assert_eq!(one_way, ["departureWeekdays:no_dates"]);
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

/// Madeira as another type, with these fields changed.
fn as_type(trip_type: TripType, change: impl FnOnce(&mut NewTrip)) -> Vec<String> {
    broken(|trip| {
        trip.trip_type = trip_type;
        change(trip);
    })
}

#[test]
fn each_type_takes_only_its_own_fields() {
    airports::init().unwrap();
    // A one-way may leave on the window's only day, and has no stay.
    let mut one_way = madeira();
    one_way.trip_type = TripType::OneWay;
    (one_way.min_stay_days, one_way.max_stay_days) = (None, None);
    one_way.latest_return = one_way.earliest_departure;
    let valid = check(one_way, Currency::Eur, None, TODAY).unwrap();
    assert_eq!(
        (valid.search.min_stay_days, valid.search.max_stay_days),
        (0, 0)
    );
    let refused = as_type(TripType::OneWay, |trip| {
        trip.return_weekdays = vec![Weekday::Sunday];
        trip.return_origins = vec!["FNC".to_owned()];
    });
    let expected = [
        "returnOrigins:not_for_trip_type",
        "returnWeekdays:not_for_trip_type",
        "minStayDays:not_for_trip_type",
        "maxStayDays:not_for_trip_type",
    ];
    assert_eq!(refused, expected);
    let no_stay = broken(|trip| trip.max_stay_days = None);
    assert_eq!(no_stay, ["maxStayDays:required"]);
    let back = broken(|trip| trip.return_destinations = vec!["MXP".to_owned()]);
    assert_eq!(back, ["returnDestinations:not_for_trip_type"]);
}

#[test]
fn an_open_jaw_needs_its_way_back_and_comes_home_by_default() {
    airports::init().unwrap();
    assert_eq!(
        as_type(TripType::OpenJaw, |_| ()),
        ["returnOrigins:required"]
    );
    let mut lisbon = madeira();
    lisbon.trip_type = TripType::OpenJaw;
    lisbon.destinations = vec!["LIS".to_owned()];
    lisbon.return_origins = vec![" opo".to_owned()];
    let valid = check(lisbon, Currency::Eur, None, TODAY).unwrap().search;
    assert_eq!(valid.return_origins, ["OPO"]);
    assert_eq!(valid.return_destinations, valid.origins);
    let refused = as_type(TripType::OpenJaw, |trip| {
        trip.return_origins = vec!["LIS".to_owned(), "XXX".to_owned()];
        trip.return_destinations = vec!["LIS".to_owned()];
    });
    let expected = [
        "returnOrigins:unknown_airport",
        "returnDestinations:overlap",
    ];
    assert_eq!(refused, expected);
    // The way out again: from Malpensa to Madeira.
    let again = as_type(TripType::OpenJaw, |trip| {
        trip.return_origins = vec!["MXP".to_owned()];
        trip.return_destinations = vec!["FNC".to_owned()];
    });
    assert_eq!(
        again,
        ["returnOrigins:overlap", "returnDestinations:overlap"]
    );
    // 3 pairs out and 10 back: one over the limit.
    let many = [
        "LIS", "OPO", "FAO", "PDL", "TER", "PXO", "SVQ", "AGP", "MAD", "BCN",
    ];
    let too_many = as_type(TripType::OpenJaw, |trip| {
        trip.return_origins = many.map(String::from).to_vec();
        trip.return_destinations = vec!["MXP".to_owned()];
    });
    assert_eq!(too_many, ["returnOrigins:too_many"]);
}

#[test]
fn the_messages_state_the_filter_limits() {
    let message = |field, code| Violation { field, code }.message();
    let [none, one, most] = STOP_CHOICES;
    let stops = format!(" {none}, {one} or {most}");
    assert!(message(Field::MaxStops, Rule::NotAChoice).ends_with(&stops));
    let (least, most) = TRAVEL_MINUTES.into_inner();
    let minutes = format!(" {least} to {most} minutes");
    assert!(message(Field::MaxTravelMinutes, Rule::OutOfRange).ends_with(&minutes));
    let (least, most) = PASSENGERS.into_inner();
    let passengers = format!(" {least} to {most} passengers");
    assert!(message(Field::Passengers, Rule::OutOfRange).ends_with(&passengers));
}
