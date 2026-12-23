//! Reads a `grouped_prices` or `prices_for_dates` answer: an entry with a
//! `return_at` is a round trip, one without is a one-way fare (`duration_back`
//! and `return_transfers` are then 0, not data). Prices are whole units of
//! the asked currency; `origin` is a city code, so the airports come from
//! `origin_airport` and `destination_airport`. Times are local wall times
//! with their offset, so a flight's local date is the date as written. An
//! entry missing what a quote needs is skipped, not the whole answer; an
//! answer with entries but none readable is refused (a changed format).
//! `airline` is one per ticket; the link names the first flight's carrier,
//! which can differ (`airline` W4, first flight U2), so both are kept.
//! `duration_to` leaves the waits between flights out; a one-way fare's
//! `duration` keeps them (2 days in Porto: 3485 against 285), so it is the
//! travel time of a one-way fare.

use serde::Deserialize;
use serde_json::Value;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tracing::debug;

use super::{CAPABILITIES, SOURCE};
use crate::{
    money::Currency,
    providers::{
        self, CheckFailure, FetchError, Leg, Quote,
        answer::{airline_code, flight_number, readable},
        http,
    },
};

const BOOKING_SITE: &str = "https://www.aviasales.com";
/// Longer than any link seen (about 200 characters); it is stored.
const MAX_LINK: usize = 2048;

#[derive(Deserialize)]
struct Answer {
    success: bool,
    currency: Option<String>,
    /// An object keyed by departure date; an empty answer may be a list.
    #[serde(default)]
    data: Value,
}

#[derive(Deserialize)]
struct Entry {
    price: Option<f64>,
    origin_airport: Option<String>,
    destination_airport: Option<String>,
    /// Local time at the origin, with its offset.
    departure_at: Option<String>,
    /// Local time at the destination, with its offset.
    return_at: Option<String>,
    airline: Option<String>,
    /// Usually digits only, as a string.
    flight_number: Option<Value>,
    transfers: Option<u8>,
    return_transfers: Option<u8>,
    /// A one-way fare's whole journey, waits included.
    duration: Option<u32>,
    duration_to: Option<u32>,
    duration_back: Option<u32>,
    /// A path on the Aviasales site.
    link: Option<String>,
}

/// The round trips of an answer, or its one-way fares when `one_way` was
/// asked: an entry of the other kind is skipped, so a changed format shows
/// as a bad answer.
pub fn read(
    body: &[u8],
    currency: Currency,
    observed_at: i64,
    one_way: bool,
) -> Result<providers::Answer, FetchError> {
    let answer: Answer =
        serde_json::from_slice(body).map_err(|error| http::unreadable(SOURCE, &error))?;
    if !answer.success {
        let detail = "travelpayouts answered success: false";
        return Err(FetchError::new(CheckFailure::BadAnswer, detail));
    }
    let asked = currency.code();
    let other = |answered: &String| !answered.eq_ignore_ascii_case(&asked);
    if let Some(answered) = answer.currency.filter(other) {
        let detail = format!("travelpayouts answered in {answered}, not {asked}");
        return Err(FetchError::new(CheckFailure::BadAnswer, detail));
    }
    let entries = match answer.data {
        Value::Object(entries) => entries.into_values().collect(),
        Value::Array(entries) => entries,
        _ => {
            let detail = "travelpayouts answered without data";
            return Err(FetchError::new(CheckFailure::BadAnswer, detail));
        }
    };
    // Ok for a round trip, Err for a one-way fare.
    let read = readable(SOURCE, entries, |entry: Value| {
        let entry: Entry = serde_json::from_value(entry).ok()?;
        let out = leg(&entry, currency, observed_at)?;
        match (&entry.return_at, one_way) {
            (Some(back), false) => Some(Ok(round_trip(&entry, out, back)?)),
            (None, true) => Some(Err(Leg {
                duration_minutes: entry.duration.or(out.duration_minutes),
                ..out
            })),
            _ => None,
        }
    })?;
    let mut answer = providers::Answer::default();
    for entry in read {
        match entry {
            Ok(quote) => answer.quotes.push(quote),
            Err(leg) => answer.legs.push(leg),
        }
    }
    Ok(answer)
}

/// The way out of an entry, as a one-way fare.
fn leg(entry: &Entry, currency: Currency, observed_at: i64) -> Option<Leg> {
    // Parsed in its own offset: `date()` is the local date.
    let departure = OffsetDateTime::parse(entry.departure_at.as_deref()?, &Rfc3339).ok()?;
    let airline = entry.airline.as_deref().and_then(airline_code);
    let flight_number = entry
        .flight_number
        .clone()
        .and_then(|number| designator(airline.as_deref(), number));
    let first_carrier = entry.link.as_deref().and_then(first_carrier);
    let other_airlines = first_carrier
        .filter(|code| airline.as_deref() != Some(code.as_str()))
        .into_iter()
        .collect();
    Some(Leg {
        origin: entry.origin_airport.clone()?,
        destination: entry.destination_airport.clone()?,
        date: departure.date(),
        price: currency.minor_units(entry.price?)?,
        currency,
        airline,
        other_airlines,
        flight_number,
        stops: entry.transfers,
        duration_minutes: entry.duration_to,
        clock_minutes: None,
        observed_at,
        expires_at: observed_at.saturating_add(stale_after_secs()),
        source: SOURCE,
        booking_url: entry
            .link
            .as_ref()
            .filter(|link| link.starts_with('/') && link.len() <= MAX_LINK)
            .map(|link| format!("{BOOKING_SITE}{link}")),
    })
}

/// A round trip: the way out and the return the ticket includes.
fn round_trip(entry: &Entry, out: Leg, return_at: &str) -> Option<Quote> {
    let back = OffsetDateTime::parse(return_at, &Rfc3339).ok()?;
    Some(Quote {
        origin: out.origin,
        destination: out.destination,
        departure_date: out.date,
        return_date: Some(back.date()),
        return_route: None,
        return_ticket: None,
        return_airline: None,
        return_flight_number: None,
        price: out.price,
        currency: out.currency,
        airline: out.airline,
        other_airlines: out.other_airlines,
        flight_number: out.flight_number,
        stops_out: out.stops,
        stops_back: entry.return_transfers,
        duration_out_minutes: out.duration_minutes,
        duration_back_minutes: entry.duration_back,
        observed_at: out.observed_at,
        expires_at: out.expires_at,
        source: SOURCE,
        booking_url: out.booking_url,
    })
}

/// The carrier of the first flight, from the link's `t=` parameter:
/// `t=U21803302400...` starts with its code and then the departure time.
/// The way back's carrier is not in it.
fn first_carrier(link: &str) -> Option<String> {
    let code = link
        .split(['?', '&'])
        .find_map(|part| part.strip_prefix("t="))
        .and_then(carrier);
    if code.is_none() {
        // The link can carry a partner marker: only that it did not parse.
        debug!(
            provider = SOURCE.as_str(),
            "booking link without a readable carrier"
        );
    }
    code
}

fn carrier(ticket: &str) -> Option<String> {
    let (code, rest) = (ticket.get(..2)?, ticket.get(2..)?);
    let valid = code
        .bytes()
        .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
        && rest.starts_with(|next: char| next.is_ascii_digit());
    valid.then(|| code.to_owned())
}

/// `FR6672` from airline `FR` and number `6672`.
fn designator(airline: Option<&str>, number: Value) -> Option<String> {
    let number = match number {
        Value::String(number) => number,
        Value::Number(number) => number.to_string(),
        _ => return None,
    };
    flight_number(match airline {
        Some(airline) if number.bytes().all(|byte| byte.is_ascii_digit()) => {
            format!("{airline}{number}")
        }
        _ => number,
    })
}

fn stale_after_secs() -> i64 {
    i64::try_from(CAPABILITIES.stale_after.as_secs()).unwrap_or(i64::MAX)
}
