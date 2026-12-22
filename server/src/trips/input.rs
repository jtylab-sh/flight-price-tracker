//! The trip bodies clients send. Unknown fields are refused, so a typo is an
//! error instead of a change that silently does nothing; so is null on a
//! field that cannot be empty.

use serde::{Deserialize, Deserializer};
use time::Date;
use utoipa::ToSchema;

use super::model::Trip;
use crate::{
    money::Currency,
    providers::{Source, TripType, Weekday},
};

/// A new trip. Airport codes are IATA codes of airports, any case.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewTrip {
    pub name: Option<String>,
    /// Missing: a round trip.
    #[serde(default)]
    pub trip_type: TripType,
    pub origins: Vec<String>,
    pub destinations: Vec<String>,
    /// An open jaw's way back: the airports it leaves from. Required for an
    /// open jaw, refused for the other types.
    #[serde(default)]
    pub return_origins: Vec<String>,
    /// An open jaw's way back: the airports it lands at. Missing or empty:
    /// the trip's origins. Refused for the other types.
    #[serde(default)]
    pub return_destinations: Vec<String>,
    pub earliest_departure: Date,
    /// The last day the trip may come back; for a one-way, the last day it
    /// may leave.
    pub latest_return: Date,
    /// Required, except for a one-way, which refuses them.
    pub min_stay_days: Option<u16>,
    pub max_stay_days: Option<u16>,
    /// Missing: the server's default currency.
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = Currency)]
    pub currency: Option<Currency>,
    /// Missing or null: the server's default interval. Otherwise one of its choices.
    pub check_interval_minutes: Option<u32>,
    /// The price sources to ask, in order; sources without a quota go
    /// first. Missing, null or empty: the server's default. A source the
    /// server does not have is passed over; with none of them, the server's
    /// sources without a quota are asked.
    pub sources: Option<Vec<Source>>,
    /// Most stops each way: 0 (direct only), 1 or 2. Missing or null: any.
    #[schema(minimum = 0, maximum = 2)]
    pub max_stops: Option<u8>,
    /// Longest travel time each way in minutes, stopovers included, within
    /// the server's range. Missing or null: any.
    #[schema(minimum = 60, maximum = 2880)]
    pub max_travel_minutes: Option<u32>,
    /// Days the trip may leave on. Missing or empty: any day.
    #[serde(default)]
    pub departure_weekdays: Vec<Weekday>,
    /// Days the trip may come back on. Missing or empty: any day.
    #[serde(default)]
    pub return_weekdays: Vec<Weekday>,
    /// How many people travel, 1 to 9. Missing: 1.
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = u8, minimum = 1, maximum = 9)]
    pub passengers: Option<u8>,
    #[serde(default)]
    pub paused: bool,
    /// Alerts for a new lowest price. Missing: the account's default for new
    /// trips (`newLowAlerts` in `GET /api/me/notifications`).
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = bool)]
    pub new_low_alerts: Option<bool>,
    /// A place in the weekly summary. Missing: the account's default for new
    /// trips (`weeklyDigest` in `GET /api/me/notifications`).
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = bool)]
    pub weekly_digest: Option<bool>,
}

/// Changes to a trip; what is missing stays as it is, and the result must
/// meet the rules of its type. A change to the type, airports, dates, stay,
/// currency or filters (stops, travel time, weekdays) starts the trip's
/// prices over; the order of the airports does not count, and neither do its
/// sources, passengers or what it sends.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TripChanges {
    /// Null removes the name.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<String>)]
    pub name: Option<Option<String>>,
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = TripType)]
    pub trip_type: Option<TripType>,
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = Vec<String>)]
    pub origins: Option<Vec<String>>,
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = Vec<String>)]
    pub destinations: Option<Vec<String>>,
    /// Empty: none, for a trip that is not an open jaw.
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = Vec<String>)]
    pub return_origins: Option<Vec<String>>,
    /// Empty: none, or the origins for an open jaw.
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = Vec<String>)]
    pub return_destinations: Option<Vec<String>>,
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = Date)]
    pub earliest_departure: Option<Date>,
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = Date)]
    pub latest_return: Option<Date>,
    /// Null for a one-way.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<u16>)]
    pub min_stay_days: Option<Option<u16>>,
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<u16>)]
    pub max_stay_days: Option<Option<u16>>,
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = Currency)]
    pub currency: Option<Currency>,
    /// Null goes back to the server's default.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<u32>)]
    pub check_interval_minutes: Option<Option<u32>>,
    /// Null goes back to the server's default sources. Not a new search:
    /// the trip keeps its prices.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<Vec<Source>>)]
    pub sources: Option<Option<Vec<Source>>>,
    /// Null: any number of stops.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<u8>, minimum = 0, maximum = 2)]
    pub max_stops: Option<Option<u8>>,
    /// Null: any travel time.
    #[serde(default, deserialize_with = "present")]
    #[schema(value_type = Option<u32>, minimum = 60, maximum = 2880)]
    pub max_travel_minutes: Option<Option<u32>>,
    /// Empty: any day.
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = Vec<Weekday>)]
    pub departure_weekdays: Option<Vec<Weekday>>,
    /// Empty: any day.
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = Vec<Weekday>)]
    pub return_weekdays: Option<Vec<Weekday>>,
    /// How many people travel, 1 to 9. Not a new search: prices stay per
    /// person.
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = u8, minimum = 1, maximum = 9)]
    pub passengers: Option<u8>,
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = bool)]
    pub paused: Option<bool>,
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = bool)]
    pub new_low_alerts: Option<bool>,
    #[serde(default, deserialize_with = "not_null")]
    #[schema(value_type = bool)]
    pub weekly_digest: Option<bool>,
}

/// A field that is present, even as null: `Some(None)`. Missing stays `None`.
fn present<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::deserialize(deserializer).map(Some)
}

/// A field that may be missing (`None`) but not null.
fn not_null<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

impl TripChanges {
    /// The trip with these changes made, to validate as a whole. An open
    /// jaw that comes back to its origins (the default) keeps doing so when
    /// they change.
    pub fn apply(self, trip: &Trip) -> NewTrip {
        let sorted = |codes: &[String]| {
            let mut codes = codes.to_vec();
            codes.sort();
            codes
        };
        let home = sorted(&trip.return_destinations) == sorted(&trip.origins);
        NewTrip {
            name: self.name.unwrap_or_else(|| trip.name.clone()),
            trip_type: self.trip_type.unwrap_or(trip.trip_type),
            origins: self.origins.unwrap_or_else(|| trip.origins.clone()),
            destinations: self
                .destinations
                .unwrap_or_else(|| trip.destinations.clone()),
            return_origins: self
                .return_origins
                .unwrap_or_else(|| trip.return_origins.clone()),
            return_destinations: self.return_destinations.unwrap_or_else(|| {
                // Empty: the origins, once the change is made.
                if home {
                    Vec::new()
                } else {
                    trip.return_destinations.clone()
                }
            }),
            earliest_departure: self.earliest_departure.unwrap_or(trip.earliest_departure),
            latest_return: self.latest_return.unwrap_or(trip.latest_return),
            min_stay_days: self.min_stay_days.unwrap_or(trip.min_stay_days),
            max_stay_days: self.max_stay_days.unwrap_or(trip.max_stay_days),
            currency: Some(self.currency.unwrap_or(trip.currency)),
            check_interval_minutes: self
                .check_interval_minutes
                .unwrap_or(trip.check_interval_minutes),
            sources: self.sources.unwrap_or_else(|| trip.sources.clone()),
            max_stops: self.max_stops.unwrap_or(trip.max_stops),
            max_travel_minutes: self.max_travel_minutes.unwrap_or(trip.max_travel_minutes),
            departure_weekdays: self
                .departure_weekdays
                .unwrap_or_else(|| trip.departure_weekdays.clone()),
            return_weekdays: self
                .return_weekdays
                .unwrap_or_else(|| trip.return_weekdays.clone()),
            passengers: Some(self.passengers.unwrap_or(trip.passengers)),
            paused: self.paused.unwrap_or(trip.paused),
            new_low_alerts: Some(self.new_low_alerts.unwrap_or(trip.new_low_alerts)),
            weekly_digest: Some(self.weekly_digest.unwrap_or(trip.weekly_digest)),
        }
    }
}

#[cfg(test)]
mod tests;
