//! The trip types of the API.

use serde::Serialize;
use time::{Date, OffsetDateTime};
use utoipa::ToSchema;

pub use super::option::PriceOption;
use crate::{
    money::{Currency, Money},
    providers::{CheckFailure, Filters, Query, Source, SourceCheck, TripType, Weekday, Weekdays},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TripStatus {
    Paused,
    /// No price source on this server prices this kind of trip (none at
    /// all, or an open jaw with SerpApi only): it is not checked, and has
    /// no next check, until one is configured.
    NoSource,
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
    /// An open jaw's way back: the airports it leaves from (out to Lisbon,
    /// back from Porto: OPO). Empty for the other types.
    pub return_origins: Vec<String>,
    /// An open jaw's way back: the airports it lands at. Empty for the
    /// other types.
    pub return_destinations: Vec<String>,
    /// The first day the trip may leave.
    pub earliest_departure: Date,
    /// The last day of the window: the last day the trip may come back; for
    /// a one-way, the last day it may leave.
    pub latest_return: Date,
    /// Days from the departure to the return's departure. Null for a one-way.
    #[schema(required = true)]
    pub min_stay_days: Option<u16>,
    #[schema(required = true)]
    pub max_stay_days: Option<u16>,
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
    /// flight); empty for any day. Always empty for a one-way.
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
    /// Whether the best price is at least 25% under `averagePrice`. Never
    /// while either is null, the trip is paused, or its last check that
    /// left a price is older than two of its check intervals.
    pub hot_deal: bool,
    /// The average of the best prices of the last 30 days' checks. Null
    /// until the search's price history reaches back 7 days, and when none
    /// of its checks in the last 30 days found a price.
    #[schema(required = true)]
    pub average_price: Option<Money>,
    /// The best price a week ago: of the newest check that is at least 7
    /// and at most 15 days old. Null when the search has none.
    #[schema(required = true)]
    pub week_ago_price: Option<Money>,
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
            trip_type: self.trip_type,
            origins: self.origins.clone(),
            destinations: self.destinations.clone(),
            return_origins: self.return_origins.clone(),
            return_destinations: self.return_destinations.clone(),
            earliest_departure: self.earliest_departure,
            latest_return: self.latest_return,
            min_stay_days: self.min_stay_days.unwrap_or(0),
            max_stay_days: self.max_stay_days.unwrap_or(0),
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
