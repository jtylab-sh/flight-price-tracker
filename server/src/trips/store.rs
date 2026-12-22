//! Trip queries. Every one is scoped to the user who owns the trip.

use std::time::Duration;

use sqlx::SqlitePool;
use time::Date;

use super::{
    IMMEDIATE_CHECKS_PER_HOUR, MAX_TRIPS,
    model::{PriceOption, Trip, TripStatus, TripType},
    validate::ValidTrip,
};
use crate::{dates, money::Currency, providers::CheckFailure};

/// A trip's row.
pub struct StoredTrip {
    pub id: i64,
    pub name: Option<String>,
    pub trip_type: TripType,
    pub origins: String,
    pub destinations: String,
    pub earliest_departure: Date,
    pub latest_return: Date,
    pub min_stay_days: u16,
    pub max_stay_days: u16,
    pub currency: Currency,
    pub check_interval_minutes: Option<u32>,
    pub paused: bool,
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

    /// The trip as the API shows it. Without a price source nothing is
    /// checked, so there is no next check.
    pub fn into_trip(self, best: Option<PriceOption>, price_source: bool) -> Trip {
        let over = self.is_over();
        let status = match (self.paused, self.last_checked_at, self.last_error) {
            _ if over => TripStatus::Over,
            (true, ..) => TripStatus::Paused,
            (false, None, _) => TripStatus::Pending,
            (false, Some(_), Some(_)) => TripStatus::Failed,
            (false, Some(_), None) => TripStatus::Ok,
        };
        let scheduled = !over && !self.paused && price_source;
        Trip {
            id: self.id,
            name: self.name,
            trip_type: self.trip_type,
            origins: super::airport_codes(&self.origins),
            destinations: super::airport_codes(&self.destinations),
            earliest_departure: self.earliest_departure,
            latest_return: self.latest_return,
            min_stay_days: self.min_stay_days,
            max_stay_days: self.max_stay_days,
            currency: self.currency,
            check_interval_minutes: self.check_interval_minutes,
            paused: self.paused,
            status,
            last_checked_at: self.last_checked_at.map(dates::instant),
            next_check_at: scheduled.then(|| dates::instant(self.next_check_at)),
            last_error: self.last_error,
            best,
            created_at: dates::instant(self.created_at),
        }
    }
}

/// The user's trips, oldest first; with `id`, only that one.
pub async fn trips(
    db: &SqlitePool,
    user_id: i64,
    id: Option<i64>,
) -> Result<Vec<StoredTrip>, sqlx::Error> {
    sqlx::query_as!(
        StoredTrip,
        r#"SELECT id AS "id!", name AS "name?", trip_type AS "trip_type!: TripType",
            origins AS "origins!",
            destinations AS "destinations!", earliest_departure AS "earliest_departure!: Date",
            latest_return AS "latest_return!: Date", min_stay_days AS "min_stay_days!: u16",
            max_stay_days AS "max_stay_days!: u16", currency AS "currency!: Currency",
            check_interval_minutes AS "check_interval_minutes?: u32", paused AS "paused!: bool",
            next_check_at AS "next_check_at!", last_checked_at AS "last_checked_at?",
            last_error AS "last_error?: CheckFailure", created_at AS "created_at!"
        FROM trips WHERE user_id = ?1 AND (?2 IS NULL OR id = ?2) ORDER BY id"#,
        user_id,
        id,
    )
    .fetch_all(db)
    .await
}

/// Adds the trip, first checked one interval from now; None when the user
/// has `MAX_TRIPS` already. The count and the insert are one statement, so
/// requests at the same time cannot pass the limit together.
pub async fn insert(
    db: &SqlitePool,
    user_id: i64,
    trip: &ValidTrip,
    interval_minutes: u32,
) -> Result<Option<i64>, sqlx::Error> {
    let search = &trip.search;
    let (origins, destinations) = (search.origins.join(","), search.destinations.join(","));
    let interval_secs = i64::from(interval_minutes) * 60;
    let inserted = sqlx::query!(
        "INSERT INTO trips (user_id, name, trip_type, origins, destinations, earliest_departure,
            latest_return, min_stay_days, max_stay_days, currency, check_interval_minutes, paused,
            next_check_at)
        SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, unixepoch() + ?13
        WHERE (SELECT COUNT(*) FROM trips WHERE user_id = ?1) < ?14",
        user_id,
        trip.name,
        trip.trip_type,
        origins,
        destinations,
        search.earliest_departure,
        search.latest_return,
        search.min_stay_days,
        search.max_stay_days,
        search.currency,
        trip.check_interval_minutes,
        trip.paused,
        interval_secs,
        MAX_TRIPS,
    )
    .execute(db)
    .await?;
    Ok((inserted.rows_affected() == 1).then(|| inserted.last_insert_rowid()))
}

/// Saves a changed trip; false if the user has no such trip. A new search
/// starts over: its prices and lowest price are deleted. A shorter interval
/// brings the next check closer; nothing else moves it.
pub async fn update(
    db: &SqlitePool,
    user_id: i64,
    id: i64,
    trip: &ValidTrip,
    interval_minutes: u32,
) -> Result<bool, sqlx::Error> {
    let new_search = trip.new_search;
    let search = &trip.search;
    let (origins, destinations) = (search.origins.join(","), search.destinations.join(","));
    let interval_secs = i64::from(interval_minutes) * 60;
    let mut transaction = db.begin().await?;
    let updated = sqlx::query!(
        "UPDATE trips SET name = ?3, origins = ?4, destinations = ?5, earliest_departure = ?6,
            latest_return = ?7, min_stay_days = ?8, max_stay_days = ?9, currency = ?10,
            check_interval_minutes = ?11, paused = ?12,
            search_revision = search_revision + ?13,
            next_check_at = MIN(next_check_at, unixepoch() + ?14),
            last_checked_at = CASE WHEN ?13 THEN NULL ELSE last_checked_at END,
            last_error = CASE WHEN ?13 THEN NULL ELSE last_error END,
            failures = CASE WHEN ?13 THEN 0 ELSE failures END,
            lowest_price = CASE WHEN ?13 THEN NULL ELSE lowest_price END
        WHERE user_id = ?1 AND id = ?2",
        user_id,
        id,
        trip.name,
        origins,
        destinations,
        search.earliest_departure,
        search.latest_return,
        search.min_stay_days,
        search.max_stay_days,
        search.currency,
        trip.check_interval_minutes,
        trip.paused,
        new_search,
        interval_secs,
    )
    .execute(&mut *transaction)
    .await?;
    if updated.rows_affected() == 0 {
        transaction.rollback().await?;
        return Ok(false);
    }
    if new_search {
        sqlx::query!("DELETE FROM trip_options WHERE trip_id = ?1", id)
            .execute(&mut *transaction)
            .await?;
        sqlx::query!("DELETE FROM price_history WHERE trip_id = ?1", id)
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(true)
}

/// False if the user has no such trip. Its prices go with it.
pub async fn delete(db: &SqlitePool, user_id: i64, id: i64) -> Result<bool, sqlx::Error> {
    let deleted = sqlx::query!(
        "DELETE FROM trips WHERE user_id = ?1 AND id = ?2",
        user_id,
        id
    )
    .execute(db)
    .await?;
    Ok(deleted.rows_affected() == 1)
}

/// Moves the trip's next check to now, unless it is already due.
pub async fn check_soon(db: &SqlitePool, user_id: i64, id: i64) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE trips SET next_check_at = MIN(next_check_at, unixepoch())
        WHERE user_id = ?1 AND id = ?2",
        user_id,
        id,
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Takes one of the user's immediate checks of the last hour, or says how
/// long until one is free again.
pub async fn take_immediate_check(
    db: &SqlitePool,
    user_id: i64,
) -> Result<Result<(), Duration>, sqlx::Error> {
    sqlx::query!("DELETE FROM immediate_checks WHERE requested_at <= unixepoch() - 3600")
        .execute(db)
        .await?;
    let taken = sqlx::query!(
        "INSERT INTO immediate_checks (user_id, requested_at) SELECT ?1, unixepoch()
        WHERE (SELECT COUNT(*) FROM immediate_checks WHERE user_id = ?1) < ?2",
        user_id,
        IMMEDIATE_CHECKS_PER_HOUR,
    )
    .execute(db)
    .await?;
    if taken.rows_affected() == 1 {
        return Ok(Ok(()));
    }
    let oldest = sqlx::query_scalar!(
        r#"SELECT MIN(requested_at) AS "oldest?: i64" FROM immediate_checks WHERE user_id = ?1"#,
        user_id,
    )
    .fetch_one(db)
    .await?;
    let wait = oldest.map_or(1, |oldest| oldest + 3600 - dates::now());
    Ok(Err(Duration::from_secs(wait.max(1).unsigned_abs())))
}
