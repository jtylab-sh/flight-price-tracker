//! Reads a `grouped_prices` answer. Prices are whole units of the asked
//! currency; `origin` is a city code, so the airports come from
//! `origin_airport` and `destination_airport`. Times are local wall times
//! with their offset, so a flight's local date is the date as written. An
//! entry missing what a quote needs is skipped, not the whole answer; an
//! answer with entries but none readable is refused (a changed format).

use serde::Deserialize;
use serde_json::Value;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use super::{CAPABILITIES, SOURCE};
use crate::{
    money::Currency,
    providers::{CheckFailure, FetchError, Quote, answer::readable, http},
};

const BOOKING_SITE: &str = "https://www.aviasales.com";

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
    duration_to: Option<u32>,
    duration_back: Option<u32>,
    /// A path on the Aviasales site.
    link: Option<String>,
}

pub fn quotes(body: &[u8], currency: Currency, observed_at: i64) -> Result<Vec<Quote>, FetchError> {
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
        _ => Vec::new(),
    };
    readable(SOURCE, entries, |entry: Value| {
        quote(serde_json::from_value(entry).ok()?, currency, observed_at)
    })
}

fn quote(entry: Entry, currency: Currency, observed_at: i64) -> Option<Quote> {
    // Parsed in their own offset: `date()` is the local date.
    let departure = OffsetDateTime::parse(&entry.departure_at?, &Rfc3339).ok()?;
    let back = OffsetDateTime::parse(&entry.return_at?, &Rfc3339).ok()?;
    let flight_number = entry
        .flight_number
        .and_then(|number| designator(entry.airline.as_deref(), number));
    Some(Quote {
        origin: entry.origin_airport?,
        destination: entry.destination_airport?,
        departure_date: departure.date(),
        return_date: back.date(),
        price: currency.minor_units(entry.price?)?,
        currency,
        airline: entry.airline,
        flight_number,
        stops_out: entry.transfers,
        stops_back: entry.return_transfers,
        duration_out_minutes: entry.duration_to,
        duration_back_minutes: entry.duration_back,
        observed_at,
        expires_at: observed_at.saturating_add(stale_after_secs()),
        source: SOURCE,
        booking_url: entry
            .link
            .filter(|link| link.starts_with('/'))
            .map(|link| format!("{BOOKING_SITE}{link}")),
    })
}

/// `FR6672` from airline `FR` and number `6672`.
fn designator(airline: Option<&str>, number: Value) -> Option<String> {
    let number = match number {
        Value::String(number) => number,
        Value::Number(number) => number.to_string(),
        _ => return None,
    };
    match airline {
        Some(airline) if number.bytes().all(|byte| byte.is_ascii_digit()) => {
            Some(format!("{airline}{number}"))
        }
        _ => Some(number),
    }
}

fn stale_after_secs() -> i64 {
    i64::try_from(CAPABILITIES.stale_after.as_secs()).unwrap_or(i64::MAX)
}
