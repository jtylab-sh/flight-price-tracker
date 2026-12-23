//! Trip queries. Every one is scoped to the user who owns the trip.

use sqlx::{SqliteExecutor, SqlitePool};
use time::Date;

use super::{MAX_TRIPS, restart::start_over, row::StoredTrip, validate::ValidTrip};
use crate::{
    alerts,
    db::begin_write,
    error::AppError,
    money::Currency,
    providers::{CheckFailure, Source, TripType},
};

/// The user's trips, oldest first; with `id`, only that one.
pub async fn trips(
    db: impl SqliteExecutor<'_>,
    user_id: i64,
    id: Option<i64>,
) -> Result<Vec<StoredTrip>, sqlx::Error> {
    sqlx::query_as!(
        StoredTrip,
        r#"SELECT id AS "id!", name AS "name?", trip_type AS "trip_type!: TripType",
            origins AS "origins!", destinations AS "destinations!",
            return_origins AS "return_origins!", return_destinations AS "return_destinations!",
            earliest_departure AS "earliest_departure!: Date",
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
    let way_back = (
        search.return_origins.join(","),
        search.return_destinations.join(","),
    );
    let sources = trip.sources.as_deref().map(Source::join);
    let interval_secs = i64::from(interval_minutes) * 60;
    let filters = &search.filters;
    let (out_days, back_days) = (filters.departure_weekdays.0, filters.return_weekdays.0);
    let inserted = sqlx::query!(
        "INSERT INTO trips (user_id, name, trip_type, origins, destinations, earliest_departure,
            latest_return, min_stay_days, max_stay_days, currency, check_interval_minutes, paused,
            next_check_at, sources, max_stops, max_travel_minutes, departure_weekdays,
            return_weekdays, passengers, new_low_alerts, weekly_digest, return_origins,
            return_destinations)
        SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, unixepoch() + ?13, ?15, ?16,
            ?17, ?18, ?19, ?20, COALESCE(?21, users.new_low_alerts),
            COALESCE(?22, users.weekly_digest), ?23, ?24
        FROM users WHERE users.id = ?1
            AND (SELECT COUNT(*) FROM trips WHERE user_id = ?1) < ?14",
        user_id,
        trip.name,
        search.trip_type,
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
        way_back.0,
        way_back.1,
    )
    .execute(db)
    .await?;
    Ok((inserted.rows_affected() == 1).then(|| inserted.last_insert_rowid()))
}

/// Changes the user's trip to what `change` makes of the stored one, unless
/// it refuses. Both in one transaction: every column is written, so another
/// change between the read and the write would be undone. A new search
/// starts over (`start_over`) and its lowest price is forgotten, and its
/// first price is announced again. Alerts turned off drop the one waiting.
/// A shorter interval brings the next check closer. A new search that is due
/// already waits an interval like a new trip: checking it at once costs an
/// immediate check, also while the old search is being checked.
pub async fn update(
    db: &SqlitePool,
    user_id: i64,
    id: i64,
    default_interval_minutes: u32,
    change: impl FnOnce(StoredTrip) -> Result<ValidTrip, AppError>,
) -> Result<ValidTrip, AppError> {
    let mut transaction = begin_write(db).await?;
    let stored = trips(&mut *transaction, user_id, Some(id)).await?.pop();
    let trip = change(stored.ok_or(AppError::NotFound)?)?;
    let (new_search, search) = (trip.new_search, &trip.search);
    let (origins, destinations) = (search.origins.join(","), search.destinations.join(","));
    let way_back = (
        search.return_origins.join(","),
        search.return_destinations.join(","),
    );
    let sources = trip.sources.as_deref().map(Source::join);
    let interval = trip.check_interval_minutes;
    let interval_secs = i64::from(interval.unwrap_or(default_interval_minutes)) * 60;
    let filters = &search.filters;
    let (out_days, back_days) = (filters.departure_weekdays.0, filters.return_weekdays.0);
    sqlx::query!(
        "UPDATE trips SET name = ?3, origins = ?4, destinations = ?5, earliest_departure = ?6,
            latest_return = ?7, min_stay_days = ?8, max_stay_days = ?9, currency = ?10,
            check_interval_minutes = ?11, paused = ?12, sources = ?14, max_stops = ?15,
            max_travel_minutes = ?16, departure_weekdays = ?17, return_weekdays = ?18,
            passengers = ?19, new_low_alerts = COALESCE(?20, new_low_alerts),
            weekly_digest = COALESCE(?21, weekly_digest), trip_type = ?22,
            return_origins = ?23, return_destinations = ?24,
            next_check_at = CASE WHEN ?25 AND next_check_at <= unixepoch()
                THEN unixepoch() + ?13 ELSE MIN(next_check_at, unixepoch() + ?13) END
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
        interval,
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
        search.trip_type,
        way_back.0,
        way_back.1,
        new_search,
    )
    .execute(&mut *transaction)
    .await?;
    if new_search {
        start_over(&mut transaction, id, false).await?;
    }
    if trip.new_low_alerts == Some(false) {
        alerts::drop_pending(&mut transaction, id).await?;
    }
    transaction.commit().await?;
    Ok(trip)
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
