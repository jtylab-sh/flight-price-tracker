//! The trip types of the API.

use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use utoipa::ToSchema;

use crate::{
    airlines, dates,
    money::{Currency, Money},
    providers::{CheckFailure, Filters, Query, Quote, Source, SourceCheck, Weekday, Weekdays},
};

/// Only round trips for now.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type,
)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum TripType {
    #[default]
    RoundTrip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TripStatus {
    Paused,
    /// Not checked yet, or not since its search changed.
    Pending,
    Ok,
    /// The last check failed; `lastError` says why, the prices shown are older.
    Failed,
    /// No departure can still happen, so it is not checked any more and
    /// cannot be resumed or checked; its price history stays.
    Over,
}

/// A trip as lists show it.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Trip {
    pub id: i64,
    #[schema(required = true)]
    pub name: Option<String>,
    pub trip_type: TripType,
    /// IATA airport codes.
    pub origins: Vec<String>,
    pub destinations: Vec<String>,
    /// The first day the trip may leave.
    pub earliest_departure: Date,
    /// The last day the trip may come back.
    pub latest_return: Date,
    /// Days from departure to return.
    pub min_stay_days: u16,
    pub max_stay_days: u16,
    pub currency: Currency,
    /// Null: the server's default interval.
    #[schema(required = true)]
    pub check_interval_minutes: Option<u32>,
    /// The price sources the trip asks; sources without a quota are asked
    /// first, and this order decides among each. Missing: the server's
    /// default (`defaultSources` in `GET /api/server`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sources: Option<Vec<Source>>,
    /// Most stops each way: 0 (direct only), 1 or 2. Null: any.
    #[schema(required = true, minimum = 0, maximum = 2)]
    pub max_stops: Option<u8>,
    /// Longest travel time each way in minutes, from the first departure to
    /// the last arrival, stopovers included. Null: any.
    #[schema(required = true, minimum = 60, maximum = 2880)]
    pub max_travel_minutes: Option<u32>,
    /// The days the trip may leave on (the local date of the outbound
    /// flight); empty for any day.
    pub departure_weekdays: Vec<Weekday>,
    /// The days the trip may come back on (the local date of the return
    /// flight); empty for any day.
    pub return_weekdays: Vec<Weekday>,
    /// How many people travel. Prices stay per person; a total is the price
    /// times this, an estimate for sources that price one adult.
    #[schema(minimum = 1, maximum = 9)]
    pub passengers: u8,
    pub paused: bool,
    /// Whether a new lowest price (and the first price) sends an alert.
    pub new_low_alerts: bool,
    /// Whether the trip is in the weekly summary.
    pub weekly_digest: bool,
    pub status: TripStatus,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub last_checked_at: Option<OffsetDateTime>,
    /// Null when paused, over, or when no price source is configured.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    pub next_check_at: Option<OffsetDateTime>,
    #[schema(required = true)]
    pub last_error: Option<CheckFailure>,
    /// The cheapest option known that has not left yet.
    #[schema(required = true)]
    pub best: Option<PriceOption>,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// One trip with its prices.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TripDetail {
    pub trip: Trip,
    /// The cheapest options known that have not left yet, cheapest first:
    /// one per route and departure day, the cheapest of the sources (at the
    /// same price, the one seen last). An option its source has not
    /// offered again within the source's staleness age is dropped.
    pub cheapest: Vec<PriceOption>,
    /// The best price of each check, oldest first.
    pub history: Vec<HistoryPoint>,
    /// What each source did in the last check, in the order they were
    /// asked. Missing until the search's first check.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<SourceCheck>,
}

/// A round trip a source offered.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct PriceOption {
    pub origin: String,
    pub destination: String,
    /// Local date of the outbound flight.
    pub departure_date: Date,
    /// Local date of the return flight.
    pub return_date: Date,
    pub price: Money,
    /// IATA code of the outbound airline.
    #[schema(required = true)]
    pub airline: Option<String>,
    /// The airline's name; null when the code is missing or unknown.
    #[schema(required = true)]
    pub airline_name: Option<String>,
    /// Outbound flight, for example `FR6672`.
    #[schema(required = true)]
    pub flight_number: Option<String>,
    #[schema(required = true)]
    pub stops_out: Option<u8>,
    #[schema(required = true)]
    pub stops_back: Option<u8>,
    #[schema(required = true)]
    pub duration_out_minutes: Option<u32>,
    #[schema(required = true)]
    pub duration_back_minutes: Option<u32>,
    /// The price source that found it. A Ryanair round trip is two one-way
    /// fares this server paired, not a fare Ryanair sells as a round trip.
    pub source: Source,
    /// Where to book it.
    #[schema(required = true)]
    pub booking_url: Option<String>,
    /// When this server last fetched this price from the source.
    #[serde(with = "time::serde::rfc3339")]
    pub observed_at: OffsetDateTime,
}

impl From<Quote> for PriceOption {
    fn from(quote: Quote) -> Self {
        let airline_name = quote.airline.as_deref().and_then(airlines::name);
        Self {
            origin: quote.origin,
            destination: quote.destination,
            departure_date: quote.departure_date,
            return_date: quote.return_date,
            price: Money {
                amount: quote.price,
                currency: quote.currency,
            },
            airline: quote.airline,
            airline_name: airline_name.map(str::to_owned),
            flight_number: quote.flight_number,
            stops_out: quote.stops_out,
            stops_back: quote.stops_back,
            duration_out_minutes: quote.duration_out_minutes,
            duration_back_minutes: quote.duration_back_minutes,
            source: quote.source,
            booking_url: quote.booking_url,
            observed_at: dates::instant(quote.observed_at),
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPoint {
    #[serde(with = "time::serde::rfc3339")]
    pub checked_at: OffsetDateTime,
    pub price: Money,
}

impl Trip {
    /// What the trip searches; its owner's blocked airlines are not part of
    /// it here (they are when the checker asks).
    pub fn search(&self) -> Query {
        Query {
            origins: self.origins.clone(),
            destinations: self.destinations.clone(),
            earliest_departure: self.earliest_departure,
            latest_return: self.latest_return,
            min_stay_days: self.min_stay_days,
            max_stay_days: self.max_stay_days,
            currency: self.currency,
            filters: Filters {
                max_stops: self.max_stops,
                max_travel_minutes: self.max_travel_minutes,
                departure_weekdays: Weekdays::of(&self.departure_weekdays),
                return_weekdays: Weekdays::of(&self.return_weekdays),
                blocked_airlines: Vec::new(),
            },
            passengers: self.passengers,
        }
    }
}
