//! One-way fares into the trip's options. A one-way trip takes each fare
//! on its way out as it is. A round trip pairs each fare out with the
//! cheapest fare back on the same route that fits the window and the stay
//! range and, for fares with clock times only, the longest travel time: our
//! combination of two one-way fares, which the source books as one trip
//! (`Provider::round_trip_url`). An open jaw pairs it with the cheapest fare
//! on any of its ways back: two separate tickets, each with its own price
//! and booking link.

use std::collections::HashMap;

use time::Date;

use super::{DatePair, Leg, Query, Quote, Ticket, TripType};
use crate::dates;

/// What an estimate of a way's travel time adds for winds and a clock change
/// between the two dates: it errs toward leaving a pair out.
const MARGIN_MINUTES: i64 = 60;

/// The best option for each fare out that has one; with `max_minutes`,
/// only round trips whose estimated travel time each way is within it.
pub fn options(legs: &[Leg], query: &Query, max_minutes: Option<u32>) -> Vec<Quote> {
    let cheapest = cheapest_per_day(legs);
    let mut quotes: Vec<Quote> = cheapest
        .values()
        .copied()
        .filter(|out| query.is_outbound(out))
        .filter_map(|out| match query.trip_type {
            TripType::OneWay => Some(one_way(out)),
            _ => Some(pair(
                out,
                best_return(&cheapest, out, query, max_minutes)?,
                query,
            )),
        })
        .collect();
    quotes.sort_by_key(|quote| {
        (
            quote.origin.clone(),
            quote.destination.clone(),
            quote.dates(),
        )
    });
    quotes
}

type Day<'a> = (&'a str, &'a str, Date);

/// The cheapest fare per route and day.
fn cheapest_per_day(legs: &[Leg]) -> HashMap<Day<'_>, &Leg> {
    let mut cheapest: HashMap<Day<'_>, &Leg> = HashMap::new();
    for leg in legs {
        let day = (leg.origin.as_str(), leg.destination.as_str(), leg.date);
        cheapest
            .entry(day)
            .and_modify(|kept| {
                if leg.price < kept.price {
                    *kept = leg;
                }
            })
            .or_insert(leg);
    }
    cheapest
}

/// The cheapest way back for `out`; between two at the same price, the
/// earlier one. A round trip comes back on the same route reversed.
fn best_return<'a>(
    cheapest: &HashMap<Day<'a>, &'a Leg>,
    out: &'a Leg,
    query: &Query,
    max_minutes: Option<u32>,
) -> Option<&'a Leg> {
    let routes: Vec<(&str, &str)> = match (query.trip_type, query.way_back()) {
        (TripType::RoundTrip, _) => vec![(&out.destination, &out.origin)],
        (_, Some((froms, tos))) => froms
            .iter()
            .flat_map(|from| tos.iter().map(move |to| (from.as_str(), to.as_str())))
            .collect(),
        (_, None) => Vec::new(),
    };
    let clock_timed = query.trip_type == TripType::RoundTrip;
    (query.min_stay_days..=query.max_stay_days)
        .filter_map(|stay| dates::add_days(out.date, i64::from(stay)))
        .filter(|back| {
            let dates = DatePair {
                departure: out.date,
                back: Some(*back),
            };
            query.accepts_dates(dates)
        })
        .flat_map(|back| {
            let routes = &routes;
            routes
                .iter()
                .filter_map(move |(from, to)| cheapest.get(&(*from, *to, back)))
        })
        .copied()
        .filter(|back| back.currency == out.currency)
        .filter(|back| !clock_timed || max_minutes.is_none_or(|max| within(out, back, max)))
        .min_by_key(|back| (back.price, back.date))
}

/// Whether a pair's travel time each way is within `max`. With clock times
/// only, the zones cancel out over the two ways of a round trip (the same
/// airports): each way is taken as half their sum plus a margin. Ways the
/// source timed were checked before pairing.
fn within(out: &Leg, back: &Leg, max: u32) -> bool {
    match (out.clock_minutes, back.clock_minutes) {
        (Some(out), Some(back)) => (out + back) / 2 + MARGIN_MINUTES <= i64::from(max),
        _ => true,
    }
}

/// A one-way fare as a one-way trip.
pub fn one_way(out: &Leg) -> Quote {
    Quote {
        origin: out.origin.clone(),
        destination: out.destination.clone(),
        departure_date: out.date,
        return_date: None,
        return_route: None,
        return_ticket: None,
        return_airline: None,
        return_flight_number: None,
        price: out.price,
        currency: out.currency,
        airline: out.airline.clone(),
        other_airlines: out.other_airlines.clone(),
        flight_number: out.flight_number.clone(),
        stops_out: out.stops,
        stops_back: None,
        duration_out_minutes: out.duration_minutes,
        duration_back_minutes: None,
        observed_at: out.observed_at,
        expires_at: out.expires_at,
        source: out.source,
        booking_url: out.booking_url.clone(),
    }
}

/// The trip of two fares: priced as both, as old as the older one. An open
/// jaw's are two tickets, each booked on its own.
fn pair(out: &Leg, back: &Leg, query: &Query) -> Quote {
    let separate = query.trip_type == TripType::OpenJaw;
    Quote {
        return_date: Some(back.date),
        return_route: separate.then(|| (back.origin.clone(), back.destination.clone())),
        return_ticket: separate.then(|| Ticket {
            price: back.price,
            booking_url: back.booking_url.clone(),
        }),
        return_airline: back.airline.clone(),
        return_flight_number: back.flight_number.clone(),
        price: out.price.saturating_add(back.price),
        stops_back: back.stops,
        duration_back_minutes: back.duration_minutes,
        observed_at: out.observed_at.min(back.observed_at),
        expires_at: out.expires_at.min(back.expires_at),
        booking_url: separate.then(|| out.booking_url.clone()).flatten(),
        ..one_way(out)
    }
}

#[cfg(test)]
mod tests;
