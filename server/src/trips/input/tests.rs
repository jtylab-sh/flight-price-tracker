use serde_json::{Value, json};

use super::*;

fn parse<T: for<'de> Deserialize<'de>>(body: Value) -> Result<T, String> {
    serde_json::from_value(body).map_err(|error| error.to_string())
}

#[test]
fn typos_and_nulls_are_refused() {
    let typo = parse::<TripChanges>(json!({ "origin": ["MXP"] })).unwrap_err();
    assert!(typo.contains("unknown field `origin`"), "{typo}");
    assert!(parse::<TripChanges>(json!({ "origins": null })).is_err());
    assert!(parse::<TripChanges>(json!({ "paused": null })).is_err());
    let cleared = json!({ "name": null, "checkIntervalMinutes": null });
    let cleared = parse::<TripChanges>(cleared).unwrap();
    assert_eq!(
        (cleared.name, cleared.check_interval_minutes),
        (Some(None), Some(None))
    );
    assert_eq!(parse::<TripChanges>(json!({})).unwrap().origins, None);

    let trip = json!({
        "origins": ["MXP"], "destinations": ["FNC"],
        "earliestDeparture": "2027-01-01", "latestReturn": "2027-01-10",
        "minStayDays": 5, "maxStayDays": 7,
    });
    assert!(parse::<NewTrip>(trip.clone()).is_ok());
    for (field, value) in [("currency", Value::Null), ("stay", json!(5))] {
        let mut bad = trip.clone();
        bad[field] = value;
        assert!(parse::<NewTrip>(bad).is_err(), "{field}");
    }
}
