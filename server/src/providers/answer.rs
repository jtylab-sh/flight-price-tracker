//! What one call to a source gives, and the rule for reading its entries.

use serde::{Deserialize, Serialize};
use time::Date;
use tracing::warn;

use super::{Cause, CheckFailure, FetchError, Quote, Source};
use crate::money::Currency;

/// The prices of one call: round trips, or one-way fares the engine turns
/// into the trip's type (`pairing`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub quotes: Vec<Quote>,
    pub legs: Vec<Leg>,
}

impl Answer {
    /// No price at all.
    pub fn is_empty(&self) -> bool {
        self.quotes.is_empty() && self.legs.is_empty()
    }
}

/// One flight's price, one way.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Leg {
    pub origin: String,
    pub destination: String,
    /// Local date of the flight.
    pub date: Date,
    /// In minor units of `currency`.
    pub price: i64,
    pub currency: Currency,
    pub airline: Option<String>,
    /// Other airlines the source names for it (`Quote::other_airlines`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_airlines: Vec<String>,
    pub flight_number: Option<String>,
    pub stops: Option<u8>,
    pub duration_minutes: Option<u32>,
    /// Local arrival time minus local departure time, when the source gives
    /// no time zones (Ryanair): the travel time plus the difference between
    /// the zones, which a way back on the same airports takes back.
    #[serde(default)]
    pub clock_minutes: Option<i64>,
    /// When this server fetched it, in Unix seconds.
    pub observed_at: i64,
    /// Until when it is kept without being seen again, in Unix seconds.
    pub expires_at: i64,
    pub source: Source,
    /// Where to book this flight alone.
    #[serde(default)]
    pub booking_url: Option<String>,
}

/// The dates of a trip: out, and back unless it is a one-way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DatePair {
    pub departure: Date,
    pub back: Option<Date>,
}

/// The airline a source names, as an IATA code in upper case. None for any
/// other text, however long: it is stored with the price and shown, and no
/// list of blocked airlines could match it.
pub fn airline_code(text: &str) -> Option<String> {
    let valid = text.len() == 2 && text.bytes().all(|byte| byte.is_ascii_alphanumeric());
    valid.then(|| text.to_ascii_uppercase())
}

/// A flight number, its airline's code included, or None for any other text.
pub fn flight_number(text: String) -> Option<String> {
    let valid = (3..=8).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric());
    valid.then_some(text)
}

/// The entries `read` makes sense of. One it cannot read is skipped with a
/// warning, not the whole answer; when there are entries but none is
/// readable, the answer is refused: the source's format changed.
pub fn readable<E, T>(
    source: Source,
    entries: Vec<E>,
    read: impl FnMut(E) -> Option<T>,
) -> Result<Vec<T>, FetchError> {
    let total = entries.len();
    let read: Vec<T> = entries.into_iter().filter_map(read).collect();
    if total > 0 && read.is_empty() {
        let detail = format!(
            "none of the {total} {} entries is readable",
            source.as_str()
        );
        let error = FetchError::new(CheckFailure::BadAnswer, detail);
        return Err(error.caused(Cause::Unreadable));
    }
    let skipped = total - read.len();
    if skipped > 0 {
        warn!(
            provider = source.as_str(),
            skipped, total, "price entries skipped"
        );
    }
    Ok(read)
}
