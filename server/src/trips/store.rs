//! Trip queries. Every one is scoped to the user who owns the trip.

use sqlx::{SqliteConnection, SqlitePool};
use time::Date;

use super::{MAX_TRIPS, model::TripType, row::StoredTrip, validate::ValidTrip};
use crate::{
    alerts,
    money::Currency,
    providers::{CheckFailure, Source},
};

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
            check_interval_minutes AS "check_interval_minutes?: u32", sources AS "sources?",
            max_stops AS "max_stops?: u8", max_travel_minutes AS "max_travel_minutes?: u32",
            departure_weekdays AS "departure_weekdays!: u8",
            return_weekdays AS "return_weekdays!: u8", passengers AS "passengers!: u8",
            paused AS "paused!: bool", new_low_alerts AS "new_low_alerts!: bool",
            weekly_digest AS "weekly_digest!: bool", next_check_at AS "next_check_at!", last_checked_at AS "last_checked_at?",
            last_error AS "last_error?: CheckFailure", created_at AS "created_at!"
        FROM trips WHERE user_id = ?1 AND (?2 IS NULL OR id = ?2) ORDER BY id"#,
        user_id,
        id,
    )
    .fetch_all(db)
    .await
}

/// Adds the trip, first checked one interval from now, with the account's
/// defaults for what it sends unless it has its own; None when the user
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
    let sources = trip.sources.as_deref().map(Source::join);
    let interval_secs = i64::from(interval_minutes) * 60;
    let filters = &search.filters;
    let (out_days, back_days) = (filters.departure_weekdays.0, filters.return_weekdays.0);
    let inserted = sqlx::query!(
        "INSERT INTO trips (user_id, name, trip_type, origins, destinations, earliest_departure,
            latest_return, min_stay_days, max_stay_days, currency, check_interval_minutes, paused,
            next_check_at, sources, max_stops, max_travel_minutes, departure_weekdays,
            return_weekdays, passengers, new_low_alerts, weekly_digest)
        SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, unixepoch() + ?13, ?15, ?16,
            ?17, ?18, ?19, ?20, COALESCE(?21, users.new_low_alerts),
            COALESCE(?22, users.weekly_digest)
        FROM users WHERE users.id = ?1
            AND (SELECT COUNT(*) FROM trips WHERE user_id = ?1) < ?14",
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
        sources,
        filters.max_stops,
        filters.max_travel_minutes,
        out_days,
        back_days,
        search.passengers,
        trip.new_low_alerts,
        trip.weekly_digest,
    )
    .execute(db)
    .await?;
    Ok((inserted.rows_affected() == 1).then(|| inserted.last_insert_rowid()))
}

/// Saves a changed trip; false if the user has no such trip. A new search
/// starts over (`start_over`) and its lowest price is forgotten, and its
/// first price is announced again. Alerts turned off drop the one waiting. A shorter interval brings the next check
/// closer; nothing else moves it.
pub async fn update(
    db: &SqlitePool,
    user_id: i64,
    id: i64,
    trip: &ValidTrip,
    interval_minutes: u32,
) -> Result<bool, sqlx::Error> {
    let (new_search, search) = (trip.new_search, &trip.search);
    let (origins, destinations) = (search.origins.join(","), search.destinations.join(","));
    let sources = trip.sources.as_deref().map(Source::join);
    let interval_secs = i64::from(interval_minutes) * 60;
    let filters = &search.filters;
    let (out_days, back_days) = (filters.departure_weekdays.0, filters.return_weekdays.0);
    let mut transaction = db.begin().await?;
    let updated = sqlx::query!(
        "UPDATE trips SET name = ?3, origins = ?4, destinations = ?5, earliest_departure = ?6,
            latest_return = ?7, min_stay_days = ?8, max_stay_days = ?9, currency = ?10,
            check_interval_minutes = ?11, paused = ?12, sources = ?14, max_stops = ?15,
            max_travel_minutes = ?16, departure_weekdays = ?17, return_weekdays = ?18,
            passengers = ?19, new_low_alerts = COALESCE(?20, new_low_alerts),
            weekly_digest = COALESCE(?21, weekly_digest),
            next_check_at = MIN(next_check_at, unixepoch() + ?13)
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
        interval_secs,
        sources,
        filters.max_stops,
        filters.max_travel_minutes,
        out_days,
        back_days,
        search.passengers,
        trip.new_low_alerts,
        trip.weekly_digest,
    )
    .execute(&mut *transaction)
    .await?;
    if updated.rows_affected() == 0 {
        transaction.rollback().await?;
        return Ok(false);
    }
    if new_search {
        start_over(&mut transaction, id, false).await?;
    }
    if trip.new_low_alerts == Some(false) {
        alerts::drop_pending(&mut transaction, id).await?;
    }
    transaction.commit().await?;
    Ok(true)
}

/// A new search: the revision moves on (a check running meanwhile is not
/// saved), the lowest price and the last check are forgotten, its prices
/// are deleted and what its sources did no longer shows. When each source
/// was last asked stays, so an edit does not restart the interval of a
/// source with a quota: it answers for the new search when its interval
/// allows. `quiet` for a restart its owner did not ask of this trip: a
/// trip that had a price then records no alert for its next first price.
pub async fn start_over(
    connection: &mut SqliteConnection,
    id: i64,
    quiet: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE trips SET search_revision = search_revision + 1, last_checked_at = NULL,
            last_error = NULL, failures = 0, lowest_price = NULL,
            quiet_restart = ?2 AND (quiet_restart OR lowest_price IS NOT NULL)
        WHERE id = ?1",
        id,
        quiet,
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!("DELETE FROM trip_options WHERE trip_id = ?1", id)
        .execute(&mut *connection)
        .await?;
    sqlx::query!("DELETE FROM price_history WHERE trip_id = ?1", id)
        .execute(&mut *connection)
        .await?;
    sqlx::query!(
        "UPDATE trip_sources SET position = NULL WHERE trip_id = ?1",
        id
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// After a safety list adds `airlines` (a JSON array of IATA codes, upper
/// case), a gentler step than `start_over`: no price history is deleted.
/// The trip drops its stored options of those airlines (a cache the next
/// check rebuilds) and its lowest price becomes the lowest of its history
/// not set by them (a point with no airline counts); with none left it
/// starts quietly, as after `start_over(.., true)`. The revision moves on,
/// so a check under way with the old list is not saved, and an unpaused
/// trip is due at `now`.
pub async fn forget_airlines(
    connection: &mut SqliteConnection,
    id: i64,
    airlines: &str,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM trip_options
        WHERE trip_id = ?1 AND upper(airline) IN (SELECT value FROM json_each(?2))",
        id,
        airlines,
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "WITH kept AS (SELECT MIN(price_minor) AS lowest FROM price_history WHERE trip_id = ?1
            AND (airline IS NULL OR upper(airline) NOT IN (SELECT value FROM json_each(?2))))
        UPDATE trips SET search_revision = search_revision + 1,
            next_check_at = CASE WHEN paused THEN next_check_at ELSE MIN(next_check_at, ?3) END,
            lowest_price = (SELECT lowest FROM kept),
            quiet_restart = quiet_restart
                OR ((SELECT lowest FROM kept) IS NULL AND lowest_price IS NOT NULL)
        WHERE id = ?1",
        id,
        airlines,
        now,
    )
    .execute(connection)
    .await?;
    Ok(())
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
