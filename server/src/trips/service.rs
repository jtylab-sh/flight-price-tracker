//! What can be done with a user's trips. The HTTP API and the MCP tools
//! both call these, so there is one set of rules.

use std::time::{Duration, Instant};

use sqlx::{SqliteConnection, SqliteExecutor};
use tracing::info;

use super::{
    immediate,
    input::{NewTrip, TripChanges},
    model::{Trip, TripDetail},
    prices,
    recent::{RecentPrices, recent},
    row::StoredTrip,
    store,
    validate::{self, ValidTrip},
};
use crate::{
    dates,
    db::begin_write,
    error::{AppError, Refusal},
    state::AppState,
};

/// The user's trips, oldest first.
pub async fn list(state: &AppState, user_id: i64) -> Result<Vec<Trip>, AppError> {
    let mut best = prices::best(&state.db, user_id, dates::today()).await?;
    let recent = recent(&state.db, user_id, None, dates::now()).await?;
    let trips = store::trips(&state.db, user_id, None).await?;
    let trips = trips.into_iter().map(|trip| {
        let (best, priced) = (best.remove(&trip.id), state.trips.prices(trip.trip_type));
        let recent = recent.get(&trip.id).copied().unwrap_or_default();
        trip.into_trip(best, recent, priced)
    });
    Ok(trips.collect())
}

pub async fn detail(state: &AppState, user_id: i64, id: i64) -> Result<TripDetail, AppError> {
    let trip = stored(&state.db, user_id, id).await?;
    let options = prices::options(&state.db, user_id, Some(id), dates::today()).await?;
    let cheapest: Vec<_> = options.into_iter().map(|(_, option)| option).collect();
    let history = prices::history(&state.db, user_id, id).await?;
    let recent = recent(&state.db, user_id, Some(id), dates::now()).await?;
    let recent = recent.get(&id).copied().unwrap_or_default();
    let sources = prices::sources(&state.db, user_id, id).await?;
    let priced = state.trips.prices(trip.trip_type);
    Ok(TripDetail {
        trip: trip.into_trip(cheapest.first().cloned(), recent, priced),
        cheapest,
        history,
        sources,
    })
}

/// Adds a trip, checked right away if the user has an immediate check left.
pub async fn create(
    state: &AppState,
    user_id: i64,
    trip: NewTrip,
    key: Option<String>,
) -> Result<TripDetail, AppError> {
    let made = key.map(|key| state.made_trips.of(user_id, key, Instant::now()));
    // Held until the trip is in: the same request may come while this one
    // runs. Only that request waits for it.
    let mut made = match &made {
        Some(made) => Some(made.lock().await),
        None => None,
    };
    if let Some(id) = made.as_deref().copied().flatten() {
        match detail(state, user_id, id).await {
            // Deleted since: made again.
            Err(AppError::NotFound) => {}
            answer => return answer,
        }
    }
    let trip = validate::check(trip, state.trips.default_currency, None, dates::today())?;
    state.trips.refuse_unpriced(trip.search.trip_type, None)?;
    let interval = trip
        .check_interval_minutes
        .unwrap_or(state.trips.default_interval_minutes);
    let id = store::insert(&state.db, user_id, &trip, interval)
        .await?
        .ok_or(AppError::Conflict(Refusal::TooManyTrips))?;
    if let Some(made) = &mut made {
        **made = Some(id);
    }
    drop(made);
    info!(trip_id = id, "trip created");
    check_new_search(state, user_id, id, &trip).await?;
    detail(state, user_id, id).await
}

/// Changes a trip, pauses or resumes it.
pub async fn update(
    state: &AppState,
    user_id: i64,
    id: i64,
    changes: TripChanges,
) -> Result<TripDetail, AppError> {
    let settings = &state.trips;
    let change = |row: StoredTrip| {
        let over = row.is_over();
        let current = row.into_trip(None, RecentPrices::default(), false);
        let search = current.search();
        let changed = changes.apply(&current);
        let currency = settings.default_currency;
        let trip = validate::check(changed, currency, Some(&search), dates::today())?;
        settings.refuse_unpriced(trip.search.trip_type, Some(current.trip_type))?;
        if over && current.paused && !trip.paused && !trip.new_search {
            return Err(AppError::Conflict(Refusal::TripOver));
        }
        Ok(trip)
    };
    let default_interval = settings.default_interval_minutes;
    let trip = store::update(&state.db, user_id, id, default_interval, change).await?;
    check_new_search(state, user_id, id, &trip).await?;
    detail(state, user_id, id).await
}

/// Queues a check of the trip, as soon as the checker is free.
pub async fn check_now(state: &AppState, user_id: i64, id: i64) -> Result<TripDetail, AppError> {
    let mut transaction = begin_write(&state.db).await?;
    let trip = stored(&mut *transaction, user_id, id).await?;
    refuse(state, &trip)?;
    // One that is due already is waiting for the checker, or being checked.
    if trip.next_check_at > dates::now() {
        let taken = immediate::take_immediate_check(&mut transaction, user_id).await?;
        taken.map_err(|retry_after| AppError::TooSoon {
            reason: Refusal::HourlyChecksUsed,
            retry_after,
        })?;
        immediate::check_soon(&mut transaction, user_id, id).await?;
    }
    transaction.commit().await?;
    state.checker.notify_one();
    detail(state, user_id, id).await
}

/// Why the trip cannot be checked now, if it cannot. A failing trip waits
/// for its retry, so Check now keeps its backoff.
fn refuse(state: &AppState, trip: &StoredTrip) -> Result<(), AppError> {
    let conflict = if !state.trips.prices(trip.trip_type) {
        Some(Refusal::NoPriceSource)
    } else if trip.is_over() {
        Some(Refusal::TripOver)
    } else if trip.paused {
        Some(Refusal::TripPaused)
    } else {
        None
    };
    if let Some(reason) = conflict {
        return Err(AppError::Conflict(reason));
    }
    let now = dates::now();
    let gap = i64::try_from(state.trips.check_now_gap.as_secs()).unwrap_or(i64::MAX);
    if let Some(last) = trip.last_checked_at {
        too_soon(last.saturating_add(gap) - now, Refusal::CheckedRecently)?;
    }
    if trip.last_error.is_some() {
        too_soon(trip.next_check_at - now, Refusal::RetryScheduled)?;
    }
    Ok(())
}

fn too_soon(wait_secs: i64, reason: Refusal) -> Result<(), AppError> {
    if wait_secs <= 0 {
        return Ok(());
    }
    let retry_after = Duration::from_secs(wait_secs.unsigned_abs());
    Err(AppError::TooSoon {
        reason,
        retry_after,
    })
}

/// Checks a new search right away if the user has an immediate check left
/// this hour; otherwise it waits for its schedule. Then wakes the checker,
/// since any change may bring the trip's next check closer.
async fn check_new_search(
    state: &AppState,
    user_id: i64,
    id: i64,
    trip: &ValidTrip,
) -> Result<(), AppError> {
    let priced = state.trips.prices(trip.search.trip_type);
    let mut connection = state.db.acquire().await?;
    if trip.new_search && may_check_now(&mut connection, user_id, priced).await? {
        immediate::check_soon(&mut connection, user_id, id).await?;
    }
    state.checker.notify_one();
    Ok(())
}

/// Takes one of the user's immediate checks, if one is left. Without a
/// price source for the trip nothing is spent: it is due once one is.
async fn may_check_now(
    connection: &mut SqliteConnection,
    user_id: i64,
    priced: bool,
) -> Result<bool, AppError> {
    if !priced {
        return Ok(true);
    }
    Ok(immediate::take_immediate_check(connection, user_id)
        .await
        .map_err(AppError::of_account)?
        .is_ok())
}

/// The user's trip, or 404: another user's trip does not exist for them.
async fn stored(
    db: impl SqliteExecutor<'_>,
    user_id: i64,
    id: i64,
) -> Result<StoredTrip, AppError> {
    store::trips(db, user_id, Some(id))
        .await?
        .pop()
        .ok_or(AppError::NotFound)
}
