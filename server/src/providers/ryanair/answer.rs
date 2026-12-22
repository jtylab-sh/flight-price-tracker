//! Reads a `cheapestPerDay` answer: every day of the month, with the
//! cheapest fare of the day or `unavailable`. A day without a fare is no
//! data, and so is a route Ryanair does not fly (every day unavailable).
//! `day` is the local date of the flight. A currency Ryanair does not
//! support is answered in another one without a word, so each fare's
//! currency is checked: an answer with fares, none in the trip's currency,
//! means Ryanair has no data for the trip.

use serde::Deserialize;
use serde_json::Value;
use time::{Date, PrimitiveDateTime, macros::format_description};

use super::{CAPABILITIES, SOURCE};
use crate::{
    money::Currency,
    providers::{Cause, CheckFailure, FetchError, Leg, answer::readable, http},
};

#[derive(Deserialize)]
struct Answer {
    outbound: Calendar,
}

#[derive(Deserialize)]
struct Calendar {
    #[serde(default)]
    fares: Vec<Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fare {
    day: Date,
    price: Price,
    /// Local wall times without a zone, `2027-02-04T19:05:00`.
    departure_date: Option<String>,
    arrival_date: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Price {
    value: f64,
    currency_code: String,
}

/// The fares of an answer for the route `from` to `to`.
pub fn legs(
    body: &[u8],
    (from, to): (String, String),
    currency: Currency,
    observed_at: i64,
) -> Result<Vec<Leg>, FetchError> {
    let answer: Answer =
        serde_json::from_slice(body).map_err(|error| http::unreadable(SOURCE, &error))?;
    let offered: Vec<Value> = answer.outbound.fares.into_iter().filter(offered).collect();
    let asked = currency.code();
    let codes: Vec<&str> = offered.iter().filter_map(currency_code).collect();
    if !codes.is_empty() && !codes.iter().any(|code| code.eq_ignore_ascii_case(&asked)) {
        let detail = format!("ryanair answers in {}, not {asked}", codes[0]);
        let error = FetchError::new(CheckFailure::BadAnswer, detail);
        return Err(error.caused(Cause::Currency));
    }
    let expires_at = observed_at.saturating_add(stale_after_secs());
    readable(SOURCE, offered, |fare| {
        let fare: Fare = serde_json::from_value(fare).ok()?;
        if !fare
            .price
            .currency_code
            .eq_ignore_ascii_case(&currency.code())
        {
            return None;
        }
        Some(Leg {
            origin: from.clone(),
            destination: to.clone(),
            date: fare.day,
            price: currency.minor_units(fare.price.value)?,
            currency,
            airline: Some("FR".to_owned()),
            other_airlines: Vec::new(),
            flight_number: None,
            stops: Some(0),
            duration_minutes: None,
            clock_minutes: clock_minutes(&fare),
            observed_at,
            expires_at,
            source: SOURCE,
            booking_url: None,
        })
    })
}

/// Arrival minus departure, both local: not the travel time when the two
/// airports are in different zones (see `Leg::clock_minutes`).
fn clock_minutes(fare: &Fare) -> Option<i64> {
    let format = format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]");
    let local = |text: &Option<String>| PrimitiveDateTime::parse(text.as_deref()?, &format).ok();
    let (departure, arrival) = (local(&fare.departure_date)?, local(&fare.arrival_date)?);
    Some((arrival - departure).whole_minutes())
}

/// A day with a fare on sale.
fn offered(fare: &Value) -> bool {
    let flag = |key: &str| fare.get(key).and_then(Value::as_bool).unwrap_or(false);
    let priced = fare.get("price").is_some_and(|price| !price.is_null());
    priced && !flag("unavailable") && !flag("soldOut")
}

fn currency_code(fare: &Value) -> Option<&str> {
    fare.pointer("/price/currencyCode")?.as_str()
}

fn stale_after_secs() -> i64 {
    i64::try_from(CAPABILITIES.stale_after.as_secs()).unwrap_or(i64::MAX)
}
