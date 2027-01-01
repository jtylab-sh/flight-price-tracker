//! A trip's row, and the trip the API shows from it.

use time::Date;

use super::{
    TripSettings,
    model::{PriceOption, Trip, TripStatus},
    recent::RecentPrices,
};
use crate::{
    dates,
    money::{Currency, Money},
    providers::{CheckFailure, Source, TripType, Weekdays},
};

/// A trip's row.
pub struct StoredTrip {
    pub id: i64,
    pub name: Option<String>,
    pub trip_type: TripType,
    pub origins: String,
    pub destinations: String,
    /// An open jaw's way back, joined like `origins`; empty for the others.
    pub return_origins: String,
    pub return_destinations: String,
    pub earliest_departure: Date,
    pub latest_return: Date,
    /// 0 for a one-way.
    pub min_stay_days: u16,
    pub max_stay_days: u16,
    pub currency: Currency,
    pub check_interval_minutes: Option<u32>,
    /// Source names joined by commas; None for the server's default.
    pub sources: Option<String>,
    pub max_stops: Option<u8>,
    pub max_travel_minutes: Option<u32>,
    /// Weekdays as bits (`Weekdays`).
    pub departure_weekdays: u8,
    pub return_weekdays: u8,
    pub passengers: u8,
    pub paused: bool,
    pub new_low_alerts: bool,
    pub weekly_digest: bool,
    pub next_check_at: i64,
    pub last_checked_at: Option<i64>,
    pub last_error: Option<CheckFailure>,
    pub created_at: i64,
}

impl StoredTrip {
    /// Whether no departure can still happen.
    pub fn is_over(&self) -> bool {
        super::is_over(self.latest_return, self.min_stay_days, dates::today())
    }

    /// The trip as the API shows it. Without a price source for its type
    /// (`TripSettings::prices`) nothing is checked, so there is no next
    /// check.
    pub fn into_trip(
        self,
        best: Option<PriceOption>,
        recent: RecentPrices,
        settings: &TripSettings,
    ) -> Trip {
        let price_source = settings.prices(self.trip_type);
        let over = self.is_over();
        let status = match (self.paused, self.last_checked_at, self.last_error) {
            _ if over => TripStatus::Over,
            (true, ..) => TripStatus::Paused,
            _ if !price_source => TripStatus::NoSource,
            (false, None, _) => TripStatus::Pending,
            (false, Some(_), Some(_)) => TripStatus::Failed,
            (false, Some(_), None) => TripStatus::Ok,
        };
        let scheduled = !over && !self.paused && price_source;
        let stays = self.trip_type != TripType::OneWay;
        let interval = self
            .check_interval_minutes
            .unwrap_or(settings.default_interval_minutes);
        let fresh = !self.paused && recent.is_fresh(interval);
        let currency = self.currency;
        let money = |amount| Money { amount, currency };
        Trip {
            id: self.id,
            name: self.name,
            trip_type: self.trip_type,
            origins: super::airport_codes(&self.origins),
            destinations: super::airport_codes(&self.destinations),
            return_origins: super::airport_codes(&self.return_origins),
            return_destinations: super::airport_codes(&self.return_destinations),
            earliest_departure: self.earliest_departure,
            latest_return: self.latest_return,
            min_stay_days: stays.then_some(self.min_stay_days),
            max_stay_days: stays.then_some(self.max_stay_days),
            currency,
            check_interval_minutes: self.check_interval_minutes,
            sources: self
                .sources
                .as_deref()
                .map(Source::parse_list)
                .filter(|sources| !sources.is_empty()),
            max_stops: self.max_stops,
            max_travel_minutes: self.max_travel_minutes,
            departure_weekdays: Weekdays(self.departure_weekdays).list(),
            return_weekdays: Weekdays(self.return_weekdays).list(),
            passengers: self.passengers,
            paused: self.paused,
            new_low_alerts: self.new_low_alerts,
            weekly_digest: self.weekly_digest,
            status,
            last_checked_at: self.last_checked_at.map(dates::instant),
            next_check_at: scheduled.then(|| dates::instant(self.next_check_at)),
            last_error: self.last_error,
            hot_deal: best
                .as_ref()
                .is_some_and(|best| fresh && recent.is_hot(best.price.amount)),
            best,
            average_price: recent.average().map(money),
            week_ago_price: recent.week_ago.map(money),
            created_at: dates::instant(self.created_at),
        }
    }
}
