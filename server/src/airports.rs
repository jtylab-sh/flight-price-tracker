//! Airports from `data/airports.json`, the same file the web app loads,
//! embedded at compile time. Refresh it with `scripts/update-airports.mjs`.

use std::{collections::HashMap, sync::OnceLock};

use serde::{Deserialize, de::IgnoredAny};

const DATA: &str = include_str!("../../data/airports.json");

static AIRPORTS: OnceLock<HashMap<String, Airport>> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Size {
    Large,
    Medium,
    Small,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(from = "Row")]
pub struct Airport {
    /// IATA code, upper case.
    pub code: String,
    pub name: String,
    /// The city it serves, in English.
    pub city: String,
    /// IATA code of that city (MIL for Malpensa); price sources answer with it.
    pub city_code: String,
    /// ISO 3166-1 alpha-2.
    pub country: String,
    pub latitude: f64,
    pub longitude: f64,
    pub size: Size,
}

/// One row of the file. The Italian city name and the search keywords are for the web app.
type Row = (
    String,
    String,
    String,
    IgnoredAny,
    String,
    String,
    f64,
    f64,
    Size,
    IgnoredAny,
);

impl From<Row> for Airport {
    fn from(row: Row) -> Self {
        let (code, name, city, _, city_code, country, latitude, longitude, size, _) = row;
        // The file leaves the city code out when it equals the airport's own.
        let city_code = if city_code.is_empty() {
            code.clone()
        } else {
            city_code
        };
        Self {
            code,
            name,
            city,
            city_code,
            country,
            latitude,
            longitude,
            size,
        }
    }
}

#[derive(Deserialize)]
struct File {
    airports: Vec<Airport>,
}

fn parse(json: &str) -> serde_json::Result<HashMap<String, Airport>> {
    let file: File = serde_json::from_str(json)?;
    Ok(file
        .airports
        .into_iter()
        .map(|airport| (airport.code.clone(), airport))
        .collect())
}

/// Parses the embedded file. Called once at startup, so a broken file stops
/// the server instead of leaving it without airports.
pub fn init() -> serde_json::Result<usize> {
    let airports = parse(DATA)?;
    let count = airports.len();
    // A second call keeps the first result; the data is the same.
    let _ = AIRPORTS.set(airports);
    Ok(count)
}

/// The airport with this IATA code (upper case), if it has scheduled flights.
/// None before `init`.
pub fn find(code: &str) -> Option<&'static Airport> {
    AIRPORTS.get()?.get(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_data_parses_and_finds_by_code() {
        assert!(init().unwrap() > 3000);

        let malpensa = find("MXP").unwrap();
        assert!(malpensa.name.contains("Malpensa"), "{}", malpensa.name);
        assert_eq!(
            (malpensa.city.as_str(), malpensa.city_code.as_str()),
            ("Milan", "MIL")
        );
        assert_eq!(
            (malpensa.country.as_str(), malpensa.size),
            ("IT", Size::Large)
        );
        assert!((malpensa.latitude - 45.63).abs() < 0.05);
        assert!((malpensa.longitude - 8.73).abs() < 0.05);
        // Serving its own city, the file leaves the code out.
        assert_eq!(find("FNC").unwrap().city_code, "FNC");
        assert_eq!(find("mxp"), None);
    }
}
