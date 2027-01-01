//! Trips: what to watch, and the prices the checker found for them.

mod actions;
mod blocked;
mod handlers;
mod immediate;
mod input;
mod list_change;
mod made;
mod model;
mod option;
mod prices;
mod recent;
mod restart;
mod row;
pub mod service;
mod store;
pub mod validate;

#[cfg(test)]
mod tests;

pub use blocked::left_out;
pub use input::{NewTrip, TripChanges};
pub use made::MadeTrips;
pub use model::{PriceOption, TripDetail};
pub use prices::best as best_prices;
pub use recent::recent as recent_prices;
pub use restart::forget_airlines;

use std::{ops::RangeInclusive, time::Duration};

use axum::extract::DefaultBodyLimit;
use time::Date;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    config::Config,
    dates,
    error::{AppError, Field, Rule, Violation},
    money::Currency,
    providers::{SourceSetup, TripType},
    state::AppState,
};

pub const DEFAULT_INTERVAL_MINUTES: u32 = 360;
/// What `CHECK_INTERVAL_MINUTES` may be: an hour to a week.
pub const INTERVAL_BOUNDS: RangeInclusive<i64> = 60..=10_080;
/// What a trip may choose instead of the default.
pub const INTERVAL_CHOICES: [u32; 5] = [60, 180, 360, 720, 1440];
pub const DEFAULT_CHEAPEST_OPTIONS: u16 = 3;
/// Trips per account: each one costs calls to the price source.
const MAX_TRIPS: u32 = 50;
/// Checks out of schedule (Check now, a new trip, a changed search) per
/// account and hour. Beyond them a new search waits for its schedule.
const IMMEDIATE_CHECKS_PER_HOUR: u32 = 10;
/// A trip body is a few short lists and strings.
const BODY_LIMIT: usize = 16 * 1024;

/// The server's trip settings, from the configuration.
#[derive(Debug, Clone)]
pub struct TripSettings {
    pub default_interval_minutes: u32,
    pub cheapest_options: u16,
    pub default_currency: Currency,
    /// Whether a price source is configured; without one nothing is checked.
    pub price_source: bool,
    /// Whether a configured source prices open jaws (SerpApi does not).
    pub open_jaw_source: bool,
    /// The shortest time between a trip's last check and Check now: as long
    /// as the sources' answers stay fresh, so Check now always asks anew.
    pub check_now_gap: Duration,
    /// Every price source, configured or not.
    pub sources: Vec<SourceSetup>,
}

impl TripSettings {
    pub fn new(config: &Config, sources: Vec<SourceSetup>) -> Self {
        let defaults = Self::default();
        let fresh_for = sources
            .iter()
            .filter(|setup| setup.off.is_none())
            .map(|setup| setup.capabilities.fresh_for)
            .min();
        Self {
            default_interval_minutes: config.check_interval_minutes,
            cheapest_options: config.cheapest_options,
            default_currency: config.default_currency,
            price_source: fresh_for.is_some(),
            open_jaw_source: sources
                .iter()
                .any(|setup| setup.off.is_none() && setup.capabilities.open_jaw),
            check_now_gap: fresh_for.unwrap_or(defaults.check_now_gap),
            sources,
        }
    }
}

impl TripSettings {
    /// Whether a configured source prices trips of this type: the others
    /// are not checked (`TripStatus::NoSource`).
    pub fn prices(&self, trip_type: TripType) -> bool {
        self.price_source && (trip_type != TripType::OpenJaw || self.open_jaw_source)
    }

    /// Refuses a trip of a type no configured source prices, when the
    /// server has sources: made so, or changed into it. A trip that already
    /// had the type is kept, its status saying why it is not checked.
    pub fn refuse_unpriced(
        &self,
        trip_type: TripType,
        was: Option<TripType>,
    ) -> Result<(), AppError> {
        if self.price_source && !self.prices(trip_type) && was != Some(trip_type) {
            let broken = Violation {
                field: Field::TripType,
                code: Rule::NoPriceSource,
            };
            return Err(AppError::Rules(vec![broken]));
        }
        Ok(())
    }
}

impl Default for TripSettings {
    fn default() -> Self {
        Self {
            default_interval_minutes: DEFAULT_INTERVAL_MINUTES,
            cheapest_options: DEFAULT_CHEAPEST_OPTIONS,
            default_currency: Currency::Eur,
            price_source: false,
            open_jaw_source: false,
            check_now_gap: Duration::from_secs(3600),
            sources: Vec::new(),
        }
    }
}

/// Whether no departure can still happen: no trip of the shortest stay (0
/// for a one-way) leaves today or later. The checker's `next_due` has the
/// same rule in SQL.
pub fn is_over(latest_return: Date, min_stay_days: u16, today: Date) -> bool {
    dates::last_departure(latest_return, min_stay_days).is_none_or(|last| last < today)
}

/// The airports of a trip as stored: IATA codes joined by commas; an empty
/// list (an open jaw's way back on other trips) is stored as an empty string.
pub fn airport_codes(joined: &str) -> Vec<String> {
    joined
        .split(',')
        .filter(|code| !code.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Blocked airlines as stored: IATA codes joined by commas, or none.
pub fn airline_codes(joined: Option<&str>) -> Vec<String> {
    let codes = joined.into_iter().flat_map(|joined| joined.split(','));
    codes
        .filter(|code| !code.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handlers::list, handlers::create))
        .routes(routes!(handlers::read, handlers::update, handlers::delete))
        .routes(routes!(actions::check_now))
        .routes(routes!(actions::server_info))
        .routes(routes!(blocked::list_airlines))
        .routes(routes!(blocked::read_blocked, blocked::replace_blocked))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
}
