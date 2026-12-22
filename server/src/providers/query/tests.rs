use time::macros::date;

use super::*;

/// Milan (three airports) to Madeira, January to March 2027, 5 to 7 days.
pub fn madeira() -> Query {
    Query {
        trip_type: TripType::RoundTrip,
        origins: vec!["MXP".into(), "LIN".into(), "BGY".into()],
        destinations: vec!["FNC".into()],
        return_origins: Vec::new(),
        return_destinations: Vec::new(),
        earliest_departure: date!(2027 - 01 - 01),
        latest_return: date!(2027 - 03 - 28),
        min_stay_days: 5,
        max_stay_days: 7,
        currency: Currency::Eur,
        filters: Filters::default(),
        passengers: 1,
    }
}

/// Milan (Malpensa) to Tokyo in April 2027, back from Osaka, 10 to 14
/// days: the open jaw example.
pub fn tokyo() -> Query {
    Query {
        trip_type: TripType::OpenJaw,
        origins: vec!["MXP".into()],
        destinations: vec!["NRT".into(), "HND".into()],
        return_origins: vec!["KIX".into(), "ITM".into()],
        return_destinations: vec!["MXP".into()],
        earliest_departure: date!(2027 - 04 - 01),
        latest_return: date!(2027 - 05 - 10),
        min_stay_days: 10,
        max_stay_days: 14,
        ..madeira()
    }
}

fn quote(origin: &str, departure_date: Date, return_date: Date) -> Quote {
    Quote {
        origin: origin.into(),
        destination: "FNC".into(),
        departure_date,
        return_date: Some(return_date),
        return_route: None,
        return_ticket: None,
        return_airline: None,
        return_flight_number: None,
        price: 14_500,
        currency: Currency::Eur,
        airline: None,
        other_airlines: Vec::new(),
        flight_number: None,
        stops_out: None,
        stops_back: None,
        duration_out_minutes: None,
        duration_back_minutes: None,
        observed_at: 0,
        expires_at: 0,
        source: Source::Travelpayouts,
        booking_url: None,
    }
}

#[test]
fn departure_months_stop_where_the_shortest_stay_still_fits() {
    let query = madeira();
    let months = [
        date!(2027 - 01 - 01),
        date!(2027 - 02 - 01),
        date!(2027 - 03 - 01),
    ];
    assert_eq!(query.departure_months(), months);
    assert_eq!(query.return_months(), months);

    let march_only = Query {
        earliest_departure: date!(2027 - 03 - 20),
        ..madeira()
    };
    assert_eq!(march_only.departure_months(), [date!(2027 - 03 - 01)]);
    let too_short = Query {
        earliest_departure: date!(2027 - 03 - 24),
        ..madeira()
    };
    assert!(too_short.departure_months().is_empty());
    let into_april = Query {
        earliest_departure: date!(2027 - 03 - 29),
        latest_return: date!(2027 - 04 - 10),
        ..madeira()
    };
    assert_eq!(into_april.return_months(), [date!(2027 - 04 - 01)]);
}

#[test]
fn accepts_only_the_window_the_stay_range_and_the_airports() {
    let query = madeira();
    assert!(query.accepts(&quote("MXP", date!(2027 - 02 - 04), date!(2027 - 02 - 11))));
    assert!(query.accepts(&quote("BGY", date!(2027 - 03 - 23), date!(2027 - 03 - 28))));
    // A stay of 4 and of 8 days.
    assert!(!query.accepts(&quote("MXP", date!(2027 - 02 - 04), date!(2027 - 02 - 08))));
    assert!(!query.accepts(&quote("MXP", date!(2027 - 02 - 04), date!(2027 - 02 - 12))));
    // Back after the window, leaving before it.
    assert!(!query.accepts(&quote("MXP", date!(2027 - 03 - 25), date!(2027 - 03 - 30))));
    assert!(!query.accepts(&quote("MXP", date!(2026 - 12 - 30), date!(2027 - 01 - 05))));
    // Linate is in Milan, but Turin is not part of the trip.
    assert!(query.accepts(&quote("LIN", date!(2027 - 02 - 04), date!(2027 - 02 - 11))));
    assert!(!query.accepts(&quote("TRN", date!(2027 - 02 - 04), date!(2027 - 02 - 11))));
}

#[test]
fn the_order_of_the_airports_is_not_a_new_search() {
    let mut reordered = madeira();
    reordered.origins.reverse();
    assert!(reordered.same_as(&madeira()));
    reordered.passengers = 3;
    assert!(
        reordered.same_as(&madeira()),
        "passengers are not the search"
    );
    reordered.filters.max_stops = Some(0);
    assert!(!reordered.same_as(&madeira()), "filters are");
    reordered.filters.max_stops = None;
    reordered.origins.pop();
    assert!(!reordered.same_as(&madeira()));
}
