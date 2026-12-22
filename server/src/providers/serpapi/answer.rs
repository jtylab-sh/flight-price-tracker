//! Reads a SerpApi answer, from either engine. Prices are whole units of
//! the asked currency, for the round trip and, in a flight search, the party
//! asked (`adults`): divided by it and rounded up, so prices stay per person
//! and a total is never understated. Times are local wall times
//! (`2027-02-04 19:05`), so a flight's date is the date as written. A
//! search Google has no results for is a success with an `error` message:
//! no data. A failed search (`status: Error`) is not billed by SerpApi.

use serde::Deserialize;
use serde_json::Value;
use time::{Date, macros::format_description};
use url::Url;

use super::SOURCE;
use crate::{
    money::Currency,
    providers::{CheckFailure, FetchError, Quote, answer::readable, http},
};

const BOOKING_PAGE: &str = "https://www.google.com/travel/flights";

#[derive(Deserialize)]
struct Answer {
    search_metadata: Option<Metadata>,
    error: Option<String>,
    #[serde(default)]
    best_flights: Vec<Value>,
    #[serde(default)]
    other_flights: Vec<Value>,
    #[serde(default)]
    prices: Vec<Value>,
}

#[derive(Deserialize)]
struct Metadata {
    status: Option<String>,
}

/// One result of the Google Flights engine: the outbound flights of a round
/// trip, priced for the whole round trip, or the flights of a one-way trip.
#[derive(Deserialize)]
struct Itinerary {
    flights: Vec<Flight>,
    price: f64,
    total_duration: Option<u32>,
}

#[derive(Deserialize)]
struct Flight {
    departure_airport: Place,
    arrival_airport: Place,
    /// `FR 6672`.
    flight_number: Option<String>,
}

#[derive(Deserialize)]
struct Place {
    id: String,
    time: String,
}

/// One day of the calendar engine; no return date for a one-way.
#[derive(Deserialize)]
struct Day {
    outbound_date: Date,
    return_date: Option<Date>,
    price: f64,
}

/// What a quote needs from the request: what was asked.
struct Asked {
    calendar: bool,
    /// `type` 2: a day of the calendar then has no return date, and every
    /// round trip day must have one.
    one_way: bool,
    departure_id: String,
    arrival_id: String,
    return_date: Option<Date>,
    currency: Currency,
    /// The party the prices are for: they are divided by it, prices are
    /// per person.
    adults: u64,
}

/// Every entry is stamped `observed_at` and kept until `expires_at`.
pub fn quotes(
    body: &[u8],
    url: &Url,
    currency: Currency,
    (observed_at, expires_at): (i64, i64),
) -> Result<Vec<Quote>, FetchError> {
    let answer: Answer =
        serde_json::from_slice(body).map_err(|error| http::unreadable(SOURCE, &error))?;
    let status = answer.search_metadata.and_then(|metadata| metadata.status);
    match (status.as_deref(), answer.error) {
        (Some("Success"), Some(_)) => return Ok(Vec::new()),
        (Some("Success"), None) => {}
        (status, error) => {
            let detail = format!("serpapi search not done: {}", error.unwrap_or_default());
            return Err(FetchError {
                free: status == Some("Error"),
                ..FetchError::new(CheckFailure::BadAnswer, detail)
            });
        }
    }
    let asked = asked(url, currency);
    let stamp = |mut quote: Quote| {
        quote.observed_at = observed_at;
        quote.expires_at = expires_at;
        quote
    };
    if asked.calendar {
        readable(SOURCE, answer.prices, |day| {
            day_quote(day, &asked).map(stamp)
        })
    } else {
        let mut entries = answer.best_flights;
        entries.extend(answer.other_flights);
        readable(SOURCE, entries, |entry| {
            flight_quote(entry, &asked).map(stamp)
        })
    }
}

fn asked(url: &Url, currency: Currency) -> Asked {
    let param = |key: &str| {
        url.query_pairs()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.into_owned())
            .unwrap_or_default()
    };
    Asked {
        calendar: param("engine") == "google_flights_calendar",
        one_way: param("type") == "2",
        departure_id: param("departure_id"),
        arrival_id: param("arrival_id"),
        return_date: local_date(&param("return_date")),
        currency,
        adults: param("adults").parse::<u8>().map_or(1, u64::from).max(1),
    }
}

fn flight_quote(entry: Value, asked: &Asked) -> Option<Quote> {
    let itinerary: Itinerary = serde_json::from_value(entry).ok()?;
    let first = itinerary.flights.first()?;
    let last = itinerary.flights.last()?;
    let (airline, flight_number) = designator(first.flight_number.as_deref());
    let mut other_airlines: Vec<String> = Vec::new();
    for flight in &itinerary.flights {
        let (code, _) = designator(flight.flight_number.as_deref());
        if let Some(code) = code.filter(|code| Some(code) != airline.as_ref())
            && !other_airlines.contains(&code)
        {
            other_airlines.push(code);
        }
    }
    let quote = Quote {
        origin: first.departure_airport.id.clone(),
        destination: last.arrival_airport.id.clone(),
        departure_date: local_date(&first.departure_airport.time)?,
        return_date: asked.return_date,
        return_route: None,
        return_ticket: None,
        return_airline: None,
        return_flight_number: None,
        price: per_person(asked.currency.minor_units(itinerary.price)?, asked.adults)?,
        currency: asked.currency,
        airline,
        other_airlines,
        flight_number,
        stops_out: u8::try_from(itinerary.flights.len() - 1).ok(),
        stops_back: None,
        duration_out_minutes: itinerary.total_duration,
        duration_back_minutes: None,
        observed_at: 0,
        expires_at: 0,
        source: SOURCE,
        booking_url: None,
    };
    Some(with_link(quote))
}

fn day_quote(day: Value, asked: &Asked) -> Option<Quote> {
    let day: Day = serde_json::from_value(day).ok()?;
    if day.return_date.is_some() == asked.one_way {
        return None;
    }
    let quote = Quote {
        origin: asked.departure_id.clone(),
        destination: asked.arrival_id.clone(),
        departure_date: day.outbound_date,
        return_date: day.return_date,
        return_route: None,
        return_ticket: None,
        return_airline: None,
        return_flight_number: None,
        price: asked.currency.minor_units(day.price)?,
        currency: asked.currency,
        airline: None,
        other_airlines: Vec::new(),
        flight_number: None,
        stops_out: None,
        stops_back: None,
        duration_out_minutes: None,
        duration_back_minutes: None,
        observed_at: 0,
        expires_at: 0,
        source: SOURCE,
        booking_url: None,
    };
    Some(with_link(quote))
}

/// A party's total divided by its size, rounded up.
fn per_person(total: i64, adults: u64) -> Option<i64> {
    i64::try_from(u64::try_from(total).ok()?.div_ceil(adults)).ok()
}

/// `FR 6672` is airline `FR`, flight `FR6672`.
fn designator(number: Option<&str>) -> (Option<String>, Option<String>) {
    match number.map(str::trim) {
        Some(number) => match number.split_once(' ') {
            Some((airline, digits)) => {
                let flight = format!("{airline}{digits}");
                (Some(airline.to_owned()), Some(flight))
            }
            None => (None, Some(number.to_owned())),
        },
        None => (None, None),
    }
}

/// The date of a local time such as `2027-02-04 19:05`, or of `2027-02-04`.
fn local_date(text: &str) -> Option<Date> {
    let format = format_description!("[year]-[month]-[day]");
    Date::parse(text.get(..10)?, &format).ok()
}

/// Google Flights' search for the trip, where it can be booked.
fn with_link(mut quote: Quote) -> Quote {
    let (to, from, out) = (&quote.destination, &quote.origin, quote.departure_date);
    let search = match quote.return_date {
        Some(back) => format!("Flights to {to} from {from} on {out} through {back}"),
        None => format!("One way flights to {to} from {from} on {out}"),
    };
    quote.booking_url = Url::parse_with_params(BOOKING_PAGE, [("q", search)])
        .ok()
        .map(String::from);
    quote
}
