//! The rules that depend on the trip's type: an open jaw's way back, the
//! window and the stay range. A field the type does not take is refused,
//! not ignored, so a client never believes it was saved.

use super::{MAX_STAY_DAYS, MAX_WINDOW_DAYS, add, known_airports};
use crate::{
    error::{Field, Rule, Violation},
    providers::TripType,
    trips::input::NewTrip,
};

/// An open jaw's way back: the airports it leaves from, required, and the
/// ones it lands at, the trip's origins when none are given. It never leaves
/// from an origin or lands at a destination (that would be a second way
/// out), nor leaves and lands at one airport. Empty for the other types,
/// which refuse them.
pub fn way_back(
    trip: &NewTrip,
    (origins, destinations): (&[String], &[String]),
    broken: &mut Vec<Violation>,
) -> (Vec<String>, Vec<String>) {
    let (from, to) = (&trip.return_origins, &trip.return_destinations);
    if trip.trip_type != TripType::OpenJaw {
        if !from.is_empty() {
            add(broken, Field::ReturnOrigins, Rule::NotForTripType);
        }
        if !to.is_empty() {
            add(broken, Field::ReturnDestinations, Rule::NotForTripType);
        }
        return (Vec::new(), Vec::new());
    }
    let from = known_airports(Field::ReturnOrigins, from, broken);
    let to = if to.is_empty() {
        origins.to_vec()
    } else {
        known_airports(Field::ReturnDestinations, to, broken)
    };
    let overlaps =
        |codes: &[String], others: &[String]| codes.iter().any(|code| others.contains(code));
    if overlaps(&from, origins) {
        add(broken, Field::ReturnOrigins, Rule::Overlap);
    }
    if overlaps(&to, &from) || overlaps(&to, destinations) {
        add(broken, Field::ReturnDestinations, Rule::Overlap);
    }
    (from, to)
}

/// Checks the window, `window` days long, and the stay range; returns the
/// stays, 0 for a one-way. A one-way may leave on its window's only day.
pub fn dates(trip: &NewTrip, window: i64, broken: &mut Vec<Violation>) -> (u16, u16) {
    let one_way = trip.trip_type == TripType::OneWay;
    if window < i64::from(!one_way) {
        add(broken, Field::LatestReturn, Rule::ReturnBeforeDeparture);
    } else if window > MAX_WINDOW_DAYS {
        add(broken, Field::LatestReturn, Rule::WindowTooLong);
    }
    let (min, max) = (trip.min_stay_days, trip.max_stay_days);
    if one_way {
        if min.is_some() {
            add(broken, Field::MinStayDays, Rule::NotForTripType);
        }
        if max.is_some() {
            add(broken, Field::MaxStayDays, Rule::NotForTripType);
        }
        return (0, 0);
    }
    let stays = 1..=MAX_STAY_DAYS;
    match min {
        None => add(broken, Field::MinStayDays, Rule::Required),
        Some(min) if !stays.contains(&min) => add(broken, Field::MinStayDays, Rule::OutOfRange),
        Some(min) if window >= 1 && i64::from(min) > window => {
            add(broken, Field::MinStayDays, Rule::StayLongerThanWindow);
        }
        Some(_) => {}
    }
    match max {
        None => add(broken, Field::MaxStayDays, Rule::Required),
        Some(max) if !stays.contains(&max) => add(broken, Field::MaxStayDays, Rule::OutOfRange),
        Some(max) if min.is_some_and(|min| stays.contains(&min) && max < min) => {
            add(broken, Field::MaxStayDays, Rule::ShorterThanMin);
        }
        Some(_) => {}
    }
    (min.unwrap_or(0), max.unwrap_or(0))
}
