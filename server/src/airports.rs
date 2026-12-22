//! Airport codes from `data/airports.json`, the same file the web app loads,
//! embedded at compile time. Refresh it with `scripts/update-airports.mjs`.
//! The server only needs to know which codes exist; names, places and sizes
//! are for the web app.

use std::{collections::HashSet, sync::OnceLock};

use serde::{Deserialize, de::IgnoredAny};

const DATA: &str = include_str!("../../data/airports.json");

static CODES: OnceLock<HashSet<String>> = OnceLock::new();

/// One row of the file: the IATA code, then nine columns for the web app.
type Row = (
    String,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
    IgnoredAny,
);

#[derive(Deserialize)]
struct File {
    airports: Vec<Row>,
}

/// Parses the embedded file. Called once at startup, so a broken file stops
/// the server instead of leaving it without airports.
pub fn init() -> serde_json::Result<usize> {
    let file: File = serde_json::from_str(DATA)?;
    let codes: HashSet<String> = file.airports.into_iter().map(|row| row.0).collect();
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
