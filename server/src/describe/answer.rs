//! From the model's answer to a draft of a trip. The answer is somebody
//! else's data: it is read into strict types, and its places become airports
//! of our own table. Whether the trip can be saved is not looked at: the form
//! shows what breaks a rule, and saving checks it as any trip.

use serde::{
    Deserialize, Deserializer, Serialize,
    de::{DeserializeOwned, IntoDeserializer},
};
use time::Date;
use utoipa::ToSchema;

use crate::{
    airports::{self, Airport},
    providers::{TripType, Weekday, Weekdays},
};

/// Places of one list that are looked up. More are more than a trip can have.
const MAX_PLACES: usize = 12;
const MAX_PLACE_LENGTH: usize = 60;

/// What the model was asked for (`prompt::schema`).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Answer {
    trip_type: Option<AnyCase<TripType>>,
    origins: Vec<Place>,
    destinations: Vec<Place>,
    return_origins: Vec<Place>,
    return_destinations: Vec<Place>,
    earliest_departure: Option<Date>,
    latest_return: Option<Date>,
    min_stay_days: Option<u16>,
    max_stay_days: Option<u16>,
    departure_weekdays: Vec<AnyCase<Weekday>>,
    return_weekdays: Vec<AnyCase<Weekday>>,
    max_stops: Option<u8>,
    max_travel_minutes: Option<u32>,
    passengers: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Place {
    name: String,
    country: Option<String>,
}

/// A value of an enum in any case: the provider does not promise the
/// schema's.
struct AnyCase<T>(T);

impl<'de, T: DeserializeOwned> Deserialize<'de> for AnyCase<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?.to_lowercase();
        T::deserialize(name.into_deserializer()).map(Self)
    }
}

/// What a text says about a trip, under the names a new trip has
/// (`NewTrip`). What it does not say is null or empty. It may break the rules
/// of a trip: they are checked when it is saved.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TripDraft {
    #[schema(required = true)]
    trip_type: Option<TripType>,
    /// IATA codes, as in every list of airports here.
    origins: Vec<String>,
    destinations: Vec<String>,
    return_origins: Vec<String>,
    return_destinations: Vec<String>,
    #[schema(required = true)]
    earliest_departure: Option<Date>,
    #[schema(required = true)]
    latest_return: Option<Date>,
    #[schema(required = true)]
    min_stay_days: Option<u16>,
    #[schema(required = true)]
    max_stay_days: Option<u16>,
    departure_weekdays: Vec<Weekday>,
    return_weekdays: Vec<Weekday>,
    #[schema(required = true)]
    max_stops: Option<u8>,
    #[schema(required = true)]
    max_travel_minutes: Option<u32>,
    #[schema(required = true)]
    passengers: Option<u8>,
    /// Places the text names whose airports are not clear: none has that
    /// name, or it is a name in several countries. Plain text from outside.
    not_found: Vec<String>,
}

impl Answer {
    pub fn draft(self, airports: &[Airport]) -> TripDraft {
        let mut not_found = Vec::new();
        let mut codes = |places| codes(airports, places, &mut not_found);
        let origins = codes(self.origins);
        let destinations = codes(self.destinations);
        let return_origins = codes(self.return_origins);
        let return_destinations = codes(self.return_destinations);
        TripDraft {
            trip_type: self.trip_type.map(|AnyCase(trip_type)| trip_type),
            origins,
            destinations,
            return_origins,
            return_destinations,
            earliest_departure: self.earliest_departure,
            latest_return: self.latest_return,
            min_stay_days: self.min_stay_days,
            max_stay_days: self.max_stay_days,
            departure_weekdays: weekdays(self.departure_weekdays),
            return_weekdays: weekdays(self.return_weekdays),
            max_stops: self.max_stops,
            max_travel_minutes: self.max_travel_minutes,
            passengers: self.passengers,
            not_found,
        }
    }
}

/// The airports of `places`, each once; the names of those without any go to
/// `not_found`.
fn codes(airports: &[Airport], places: Vec<Place>, not_found: &mut Vec<String>) -> Vec<String> {
    let mut codes: Vec<String> = Vec::new();
    for place in places.into_iter().take(MAX_PLACES) {
        let printable = place.name.chars().filter(|c| !c.is_control());
        let name: String = printable.take(MAX_PLACE_LENGTH).collect();
        let name = name.trim();
        let found = airports::of_place(airports, name, place.country.as_deref());
        let named = not_found.iter().any(|other| other == name);
        if found.is_empty() && !name.is_empty() && !named {
            not_found.push(name.to_owned());
        }
        for code in found {
            if !codes.iter().any(|known| known == code) {
                codes.push(code.to_owned());
            }
        }
    }
    codes
}

/// Each day once, in the week's order; every day is no limit, so none.
fn weekdays(days: Vec<AnyCase<Weekday>>) -> Vec<Weekday> {
    let days: Vec<Weekday> = days.into_iter().map(|AnyCase(day)| day).collect();
    Weekdays::of(&days).list()
}
