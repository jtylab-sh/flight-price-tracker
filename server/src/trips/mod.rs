//! Trips: what to watch, and the prices the checker found for them.

mod actions;
mod handlers;
mod input;
mod model;
mod prices;
mod store;
mod validate;

#[cfg(test)]
mod tests;

use std::{ops::RangeInclusive, time::Duration};

use axum::extract::DefaultBodyLimit;
use time::Date;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{config::Config, dates, money::Currency, providers::Capabilities, state::AppState};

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
    /// The shortest time between a trip's last check and Check now: as long
    /// as the source's answers stay fresh, so Check now always asks anew.
    pub check_now_gap: Duration,
}

impl TripSettings {
    /// `source`: the capabilities of the configured price source, if any.
    pub fn new(config: &Config, source: Option<Capabilities>) -> Self {
        let defaults = Self::default();
        Self {
            default_interval_minutes: config.check_interval_minutes,
            cheapest_options: config.cheapest_options,
            default_currency: config.default_currency,
            price_source: source.is_some(),
            check_now_gap: source.map_or(defaults.check_now_gap, |source| source.fresh_for),
        }
    }
}

impl Default for TripSettings {
    fn default() -> Self {
        Self {
            default_interval_minutes: DEFAULT_INTERVAL_MINUTES,
            cheapest_options: DEFAULT_CHEAPEST_OPTIONS,
            default_currency: Currency::Eur,
            price_source: false,
            check_now_gap: Duration::from_secs(3600),
        }
    }
}

/// Whether no departure can still happen: no trip of the shortest stay
/// leaves today or later. The checker's `next_due` has the same rule in SQL.
pub fn is_over(latest_return: Date, min_stay_days: u16, today: Date) -> bool {
    dates::last_departure(latest_return, min_stay_days).is_none_or(|last| last < today)
}

/// The airports of a trip as stored: IATA codes joined by commas.
pub fn airport_codes(joined: &str) -> Vec<String> {
    joined.split(',').map(str::to_owned).collect()
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(handlers::list, handlers::create))
        .routes(routes!(handlers::read, handlers::update, handlers::delete))
        .routes(routes!(actions::check_now))
        .routes(routes!(actions::server_info))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
}
