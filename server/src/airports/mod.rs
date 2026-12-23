//! The airports of `data/airports.json`, the same file the web app loads,
//! embedded at compile time. Refresh it with `scripts/update-airports.ts`.
//! Only the codes stay in memory; a search reads the file again.

mod search;

use std::{collections::HashSet, sync::OnceLock};

use serde::{Deserialize, Serialize};

pub use search::{of_place, search};

const DATA: &str = include_str!("../../../data/airports.json");

static CODES: OnceLock<HashSet<String>> = OnceLock::new();

/// One row of the file, its columns in this order.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Airport {
    /// IATA code, upper case.
    code: String,
    name: String,
    /// The city it serves, in English (Milan for Malpensa).
    city: String,
    /// The city's Italian name, empty when the same.
    #[serde(skip_serializing_if = "String::is_empty")]
    city_it: String,
    /// IATA code of the city (MIL), empty when the same as `code`.
    #[serde(skip_serializing_if = "String::is_empty")]
    city_code: String,
    /// ISO 3166-1 alpha-2.
    country: String,
    latitude: f64,
    longitude: f64,
    size: Size,
    #[serde(skip_serializing)]
    keywords: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Size {
    Large,
    Medium,
    Small,
}

#[derive(Deserialize)]
struct File {
    airports: Vec<Airport>,
}

/// Every airport.
pub fn read() -> serde_json::Result<Vec<Airport>> {
    Ok(serde_json::from_str::<File>(DATA)?.airports)
}

/// Parses the embedded file. Called once at startup, so a broken file stops
/// the server instead of leaving it without airports.
pub fn init() -> serde_json::Result<usize> {
    let codes: HashSet<String> = read()?.into_iter().map(|airport| airport.code).collect();
    let count = codes.len();
    // A second call keeps the first result; the data is the same.
    let _ = CODES.set(codes);
    Ok(count)
}

/// Whether this IATA code (upper case) is an airport with scheduled flights.
/// False before `init`.
pub fn is_known(code: &str) -> bool {
    CODES.get().is_some_and(|codes| codes.contains(code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_data_parses_and_knows_codes() {
        assert!(init().unwrap() > 3000);
        assert!(is_known("MXP"));
        assert!(is_known("FNC"));
        assert!(!is_known("mxp"));
        assert!(!is_known("XXX"));
    }
}
