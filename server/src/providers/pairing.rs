//! One-way fares into round trips. For each outbound fare on a trip's
//! route, the cheapest fare back on the same route that fits the window and
//! the stay range and, for fares with clock times only, the longest travel
//! time. A pair is our combination of two one-way tickets, not a round trip
//! the source sells.

use std::collections::HashMap;

use time::Date;

use super::{DatePair, Leg, Query, Quote};
use crate::dates;

/// What an estimate of a way's travel time adds for winds and a clock change
/// between the two dates: it errs toward leaving a pair out.
const MARGIN_MINUTES: i64 = 60;

/// The best pair for each outbound fare that has one; with `max_minutes`,
/// only pairs whose estimated travel time each way is within it.
pub fn round_trips(legs: &[Leg], query: &Query, max_minutes: Option<u32>) -> Vec<Quote> {
    let cheapest = cheapest_per_day(legs);
    let mut quotes: Vec<Quote> = cheapest
        .values()
        .copied()
        .filter(|out| {
            query.origins.contains(&out.origin) && query.destinations.contains(&out.destination)
        })
        .filter_map(|out| {
            let back = best_return(&cheapest, out, query, max_minutes)?;
            Some(pair(out, back))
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
/// earlier one.
fn best_return<'a>(
    cheapest: &HashMap<Day<'a>, &'a Leg>,
    out: &'a Leg,
    query: &Query,
    max_minutes: Option<u32>,
) -> Option<&'a Leg> {
    (query.min_stay_days..=query.max_stay_days)
        .filter_map(|stay| dates::add_days(out.date, i64::from(stay)))
        .filter(|back| {
            let dates = DatePair {
                departure: out.date,
                back: *back,
            };
            query.accepts_dates(dates)
        })
        .filter_map(|back| cheapest.get(&(out.destination.as_str(), out.origin.as_str(), back)))
        .copied()
        .filter(|back| back.currency == out.currency)
        .filter(|back| max_minutes.is_none_or(|max| within(out, back, max)))
        .min_by_key(|back| (back.price, back.date))
}

/// Whether a pair's travel time each way is within `max`. With clock times
/// only, the zones cancel out over the two ways (the same airports): each
/// way is taken as half their sum plus a margin. Ways the source timed were
/// checked before pairing.
fn within(out: &Leg, back: &Leg, max: u32) -> bool {
    match (out.clock_minutes, back.clock_minutes) {
        (Some(out), Some(back)) => (out + back) / 2 + MARGIN_MINUTES <= i64::from(max),
        _ => true,
    }
}

/// The round trip of two fares: priced as both, as old as the older one.
fn pair(out: &Leg, back: &Leg) -> Quote {
    Quote {
        origin: out.origin.clone(),
        destination: out.destination.clone(),
        departure_date: out.date,
        return_date: back.date,
        price: out.price.saturating_add(back.price),
        currency: out.currency,
        airline: out.airline.clone(),
        other_airlines: Vec::new(),
        flight_number: out.flight_number.clone(),
        stops_out: out.stops,
        stops_back: back.stops,
        duration_out_minutes: out.duration_minutes,
        duration_back_minutes: back.duration_minutes,
        observed_at: out.observed_at.min(back.observed_at),
        expires_at: out.expires_at.min(back.expires_at),
        source: out.source,
        booking_url: None,
    }
}

#[cfg(test)]
mod tests {
    use time::macros::date;

    use super::*;
    use crate::providers::{Source, testing::madeira};

    fn leg(from: &str, to: &str, date: Date, price: i64) -> Leg {
        Leg {
            origin: from.into(),
            destination: to.into(),
            date,
            price,
            currency: crate::money::Currency::Eur,
            airline: Some("FR".into()),
            flight_number: None,
            stops: Some(0),
            duration_minutes: None,
            clock_minutes: None,
            observed_at: 100,
            expires_at: 200,
            source: Source::Ryanair,
        }
    }

    #[test]
    fn each_departure_gets_the_cheapest_return_inside_the_stay_range() {
        let legs = [
            leg("MXP", "FNC", date!(2027 - 02 - 04), 8_032),
            // 4 days: too short. 5 and 7 days fit; 8 days: too long.
            leg("FNC", "MXP", date!(2027 - 02 - 08), 1_000),
            leg("FNC", "MXP", date!(2027 - 02 - 09), 9_999),
            leg("FNC", "MXP", date!(2027 - 02 - 11), 5_131),
            leg("FNC", "MXP", date!(2027 - 02 - 12), 1_000),
            // A dearer fare the same day is not the one used.
            leg("FNC", "MXP", date!(2027 - 02 - 11), 7_000),
        ];
        let quotes = round_trips(&legs, &madeira(), None);
        assert_eq!(quotes.len(), 1);
        let quote = &quotes[0];
        assert_eq!(quote.dates().back, date!(2027 - 02 - 11));
        assert_eq!(quote.price, 8_032 + 5_131);
        assert_eq!((quote.stops_out, quote.stops_back), (Some(0), Some(0)));
        assert_eq!((quote.observed_at, quote.expires_at), (100, 200));
    }

    #[test]
    fn no_pair_without_a_return_inside_the_window_or_on_the_route() {
        let legs = [
            // Back on the 30th: after the window ends on the 28th.
            leg("MXP", "FNC", date!(2027 - 03 - 23), 5_000),
            leg("FNC", "MXP", date!(2027 - 03 - 30), 5_000),
            // Back to Bergamo, not to Linate.
            leg("LIN", "FNC", date!(2027 - 02 - 04), 5_000),
            leg("FNC", "BGY", date!(2027 - 02 - 10), 5_000),
            // Turin is not one of the trip's airports.
            leg("TRN", "FNC", date!(2027 - 02 - 04), 5_000),
            leg("FNC", "TRN", date!(2027 - 02 - 10), 5_000),
        ];
        assert!(round_trips(&legs, &madeira(), None).is_empty());
    }
}
