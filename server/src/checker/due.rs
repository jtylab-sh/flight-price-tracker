//! The trip the checker takes next, and what it asks the sources.

use sqlx::SqlitePool;
use time::Date;

use crate::{
    money::Currency,
    providers::{Filters, Query, TripType, Weekdays},
    safety_lists, trips,
};

/// A trip to check.
pub struct DueTrip {
    pub id: i64,
    pub user_id: i64,
    pub trip_type: TripType,
    pub origins: String,
    pub destinations: String,
    pub return_origins: String,
    pub return_destinations: String,
    pub earliest_departure: Date,
    pub latest_return: Date,
    pub min_stay_days: u16,
    pub max_stay_days: u16,
    pub currency: Currency,
    pub check_interval_minutes: Option<u32>,
    pub max_stops: Option<u8>,
    pub max_travel_minutes: Option<u32>,
    pub departure_weekdays: u8,
    pub return_weekdays: u8,
    pub passengers: u8,
    /// The owner's blocked airlines, joined by commas.
    pub blocked_airlines: Option<String>,
    /// The airlines on the safety lists the owner turned on, as stored now,
    /// joined by commas.
    pub listed_airlines: Option<String>,
    pub search_revision: i64,
    pub failures: u32,
    pub next_check_at: i64,
}

impl DueTrip {
    /// What to ask the sources: the part of the window not yet past.
    pub fn query(&self, today: Date) -> Query {
        Query {
            trip_type: self.trip_type,
            origins: trips::airport_codes(&self.origins),
            destinations: trips::airport_codes(&self.destinations),
            return_origins: trips::airport_codes(&self.return_origins),
            return_destinations: trips::airport_codes(&self.return_destinations),
            earliest_departure: self.earliest_departure.max(today),
            latest_return: self.latest_return,
            min_stay_days: self.min_stay_days,
            max_stay_days: self.max_stay_days,
            currency: self.currency,
            filters: Filters {
                max_stops: self.max_stops,
                max_travel_minutes: self.max_travel_minutes,
                departure_weekdays: Weekdays(self.departure_weekdays),
                return_weekdays: Weekdays(self.return_weekdays),
                blocked_airlines: safety_lists::left_out(
                    &trips::airline_codes(self.blocked_airlines.as_deref()),
                    trips::airline_codes(self.listed_airlines.as_deref()),
                ),
            },
            passengers: self.passengers,
        }
    }
}

/// The unpaused trip that is due first. A trip that is over is never due:
/// the same rule as `trips::is_over`, in SQL.
pub async fn next_due(db: &SqlitePool) -> Result<Option<DueTrip>, sqlx::Error> {
    sqlx::query_as!(
        DueTrip,
        r#"SELECT t.id AS "id!", t.user_id AS "user_id!", t.trip_type AS "trip_type!: TripType",
            t.origins AS "origins!", t.destinations AS "destinations!",
            t.return_origins AS "return_origins!",
            t.return_destinations AS "return_destinations!", t.earliest_departure AS "earliest_departure!: Date",
            t.latest_return AS "latest_return!: Date", t.min_stay_days AS "min_stay_days!: u16",
            t.max_stay_days AS "max_stay_days!: u16", t.currency AS "currency!: Currency",
            t.check_interval_minutes AS "check_interval_minutes?: u32",
            t.max_stops AS "max_stops?: u8", t.max_travel_minutes AS "max_travel_minutes?: u32",
            t.departure_weekdays AS "departure_weekdays!: u8",
            t.return_weekdays AS "return_weekdays!: u8", t.passengers AS "passengers!: u8",
            u.blocked_airlines AS "blocked_airlines?",
            (SELECT group_concat(json_extract(j.value, '$.code'))
                FROM safety_lists s, json_each(s.airlines) j
                WHERE instr(',' || u.safety_lists || ',', ',' || s.id || ',') > 0
            ) AS "listed_airlines?: String",
            t.search_revision AS "search_revision!", t.failures AS "failures!: u32",
            t.next_check_at AS "next_check_at!"
        FROM trips t JOIN users u ON u.id = t.user_id
        WHERE NOT t.paused AND date(t.latest_return, -t.min_stay_days || ' days') >= date('now')
        ORDER BY t.next_check_at, t.id LIMIT 1"#,
    )
    .fetch_optional(db)
    .await
}
