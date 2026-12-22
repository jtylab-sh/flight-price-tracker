//! The rules a trip must meet. Every broken rule is reported, not only the
//! first, each with the field it is about.

use std::ops::RangeInclusive;

use time::Date;

use super::{INTERVAL_CHOICES, input::NewTrip, model::TripType};
use crate::{
    airports, dates,
    error::{AppError, Field, Rule, Violation},
    money::Currency,
    providers::{Filters, Query, Source, Weekdays},
};

/// Each pair is a call per month of the window: this keeps a check short.
pub const MAX_AIRPORT_PAIRS: usize = 12;
/// About six months; sources do not see much further anyway.
pub const MAX_WINDOW_DAYS: i64 = 186;
pub const MAX_STAY_DAYS: u16 = 30;
pub const MAX_NAME_LENGTH: usize = 100;
/// How far ahead a new search may start. Further out sources have no
/// prices, and every check would ask for empty months.
pub const MAX_DAYS_AHEAD: i64 = 365;
/// What `maxStops` may be: direct only, one stop, two stops.
pub const STOP_CHOICES: [u8; 3] = [0, 1, 2];
/// What `maxTravelMinutes` may be: an hour to two days.
pub const TRAVEL_MINUTES: RangeInclusive<u32> = 60..=2880;
/// What `passengers` may be, as most booking sites allow in one booking.
pub const PASSENGERS: RangeInclusive<u8> = 1..=9;

/// A trip that meets the rules.
#[derive(Debug)]
pub struct ValidTrip {
    pub name: Option<String>,
    pub trip_type: TripType,
    /// What the trip searches.
    pub search: Query,
    pub check_interval_minutes: Option<u32>,
    /// The trip's sources in its order, each once; None for the default.
    pub sources: Option<Vec<Source>>,
    pub paused: bool,
    /// None for a new trip that leaves them to the account's defaults.
    pub new_low_alerts: Option<bool>,
    pub weekly_digest: Option<bool>,
    /// Whether the search differs from the trip's current one; always for a
    /// new trip.
    pub new_search: bool,
}

/// Checks a new trip (`current` is None) or a changed one. Only a new
/// search must be timely, so an old trip can still be renamed or paused.
pub fn check(
    trip: NewTrip,
    default_currency: Currency,
    current: Option<&Query>,
    today: Date,
) -> Result<ValidTrip, AppError> {
    let mut broken = Vec::new();
    let origins = known_airports(Field::Origins, &trip.origins, &mut broken);
    let destinations = known_airports(Field::Destinations, &trip.destinations, &mut broken);
    if origins.iter().any(|code| destinations.contains(code)) {
        add(&mut broken, Field::Destinations, Rule::Overlap);
    }
    if origins.len() * destinations.len() > MAX_AIRPORT_PAIRS {
        add(&mut broken, Field::Destinations, Rule::TooMany);
    }
    if let Some(interval) = trip.check_interval_minutes
        && !INTERVAL_CHOICES.contains(&interval)
    {
        add(&mut broken, Field::CheckIntervalMinutes, Rule::NotAChoice);
    }
    let (filters, passengers) = check_filters(&trip, &mut broken);
    let name = check_name(trip.name, &mut broken);
    let search = Query {
        origins,
        destinations,
        earliest_departure: trip.earliest_departure,
        latest_return: trip.latest_return,
        min_stay_days: trip.min_stay_days,
        max_stay_days: trip.max_stay_days,
        currency: trip.currency.unwrap_or(default_currency),
        filters,
        passengers,
    };
    check_dates(&search, &mut broken);
    let new_search = current.is_none_or(|current| !search.same_as(current));
    if new_search {
        check_timing(&search, today, &mut broken);
    }
    if !broken.is_empty() {
        return Err(AppError::Rules(broken));
    }
    Ok(ValidTrip {
        name,
        trip_type: trip.trip_type,
        search,
        check_interval_minutes: trip.check_interval_minutes,
        sources: trip
            .sources
            .map(once_each)
            .filter(|sources| !sources.is_empty()),
        paused: trip.paused,
        new_low_alerts: trip.new_low_alerts,
        weekly_digest: trip.weekly_digest,
        new_search,
    })
}

/// The sources in their order, without repeats.
fn once_each(sources: Vec<Source>) -> Vec<Source> {
    let mut kept = Vec::new();
    for source in sources {
        if !kept.contains(&source) {
            kept.push(source);
        }
    }
    kept
}

pub fn add(broken: &mut Vec<Violation>, field: Field, code: Rule) {
    let violation = Violation { field, code };
    if !broken.contains(&violation) {
        broken.push(violation);
    }
}

/// Upper case, without repeats; every code must be a known airport.
pub fn known_airports(field: Field, codes: &[String], broken: &mut Vec<Violation>) -> Vec<String> {
    if codes.is_empty() {
        add(broken, field, Rule::Required);
    }
    let mut found: Vec<String> = Vec::new();
    for code in codes {
        let code = code.trim().to_ascii_uppercase();
        if !airports::is_known(&code) {
            add(broken, field, Rule::UnknownAirport);
        } else if !found.contains(&code) {
            found.push(code);
        }
    }
    found
}

fn check_dates(search: &Query, broken: &mut Vec<Violation>) {
    let window = dates::days_between(search.earliest_departure, search.latest_return);
    if window < 1 {
        add(broken, Field::LatestReturn, Rule::ReturnBeforeDeparture);
    } else if window > MAX_WINDOW_DAYS {
        add(broken, Field::LatestReturn, Rule::WindowTooLong);
    }
    let stays = 1..=MAX_STAY_DAYS;
    let (min, max) = (search.min_stay_days, search.max_stay_days);
    if !stays.contains(&min) {
        add(broken, Field::MinStayDays, Rule::OutOfRange);
    } else if window >= 1 && i64::from(min) > window {
        add(broken, Field::MinStayDays, Rule::StayLongerThanWindow);
    }
    if !stays.contains(&max) {
        add(broken, Field::MaxStayDays, Rule::OutOfRange);
    } else if stays.contains(&min) && max < min {
        add(broken, Field::MaxStayDays, Rule::ShorterThanMin);
    }
}

/// A new search must still have a trip that leaves today or later, and
/// start within `MAX_DAYS_AHEAD`.
fn check_timing(search: &Query, today: Date, broken: &mut Vec<Violation>) {
    if super::is_over(search.latest_return, search.min_stay_days, today) {
        add(broken, Field::LatestReturn, Rule::InThePast);
    }
    if dates::days_between(today, search.earliest_departure) > MAX_DAYS_AHEAD {
        add(broken, Field::EarliestDeparture, Rule::TooFarAhead);
    }
}

/// The trip's filters and passengers; blocked airlines are its owner's,
/// not the trip's.
fn check_filters(trip: &NewTrip, broken: &mut Vec<Violation>) -> (Filters, u8) {
    if trip
        .max_stops
        .is_some_and(|stops| !STOP_CHOICES.contains(&stops))
    {
        add(broken, Field::MaxStops, Rule::NotAChoice);
    }
    let travel = trip.max_travel_minutes;
    if travel.is_some_and(|minutes| !TRAVEL_MINUTES.contains(&minutes)) {
        add(broken, Field::MaxTravelMinutes, Rule::OutOfRange);
    }
    let passengers = trip.passengers.unwrap_or(1);
    if !PASSENGERS.contains(&passengers) {
        add(broken, Field::Passengers, Rule::OutOfRange);
    }
    let filters = Filters {
        max_stops: trip.max_stops,
        max_travel_minutes: travel,
        departure_weekdays: Weekdays::of(&trip.departure_weekdays),
        return_weekdays: Weekdays::of(&trip.return_weekdays),
        blocked_airlines: Vec::new(),
    };
    (filters, passengers)
}

/// Trimmed; an empty name is no name.
fn check_name(name: Option<String>, broken: &mut Vec<Violation>) -> Option<String> {
    let name = name.map(|name| name.trim().to_owned())?;
    if name.chars().count() > MAX_NAME_LENGTH {
        add(broken, Field::Name, Rule::TooLong);
    }
    if name.chars().any(char::is_control) {
        add(broken, Field::Name, Rule::ControlCharacters);
    }
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests;
