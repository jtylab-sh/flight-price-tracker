//! Prices for a party, divided by its size.

use serde_json::json;
use url::Url;

use super::super::answer;
use crate::{money::Currency, providers::FetchError};

/// The price per person of a result whose total for nine is `total`.
fn for_nine(total: f64) -> Result<i64, FetchError> {
    let airport = |id: &str| json!({ "id": id, "time": "2027-02-04 06:25" });
    let flight = json!({ "departure_airport": airport("MXP"), "arrival_airport": airport("FNC") });
    let body = json!({
        "search_metadata": { "status": "Success" },
        "best_flights": [{ "flights": [flight], "price": total }],
    });
    let url = Url::parse("http://localhost/?engine=google_flights&type=2&adults=9").unwrap();
    let quotes = answer::quotes(body.to_string().as_bytes(), &url, Currency::Eur, (0, 1))?;
    Ok(quotes[0].price)
}

#[test]
fn the_lowest_fare_is_per_person_not_per_party() {
    assert_eq!(for_nine(900.0).unwrap(), 10_000);
    assert_eq!(for_nine(9.0).unwrap(), 100);
    // Plausible for one, not for nine.
    assert!(for_nine(5.0).is_err());
}
