use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::Response,
};
use sqlx::{SqliteConnection, SqliteExecutor, SqlitePool};
use tracing::info;

use super::{
    immediate,
    input::{NewTrip, TripChanges},
    model::{Trip, TripDetail},
    prices,
    row::StoredTrip,
    store,
    validate::{self, ValidTrip},
};
use crate::{
    auth::current_user::CurrentUser,
    dates,
    error::{AppError, Problem, Refusal, SessionProblems, WriteProblems},
    http::{Id, JsonBody, etag},
    state::AppState,
};

/// The signed-in user's trips, oldest first.
#[utoipa::path(
    get,
    path = "/api/trips",
    tag = "trips",
    security(("session" = [])),
    params(("If-None-Match" = Option<String>, Header, description = "The ETag of an earlier answer")),
    responses(
        (status = OK, description = "The trips, each with its best price", body = [Trip], headers(("ETag" = String, description = "Changes when the answer does"))),
        (status = NOT_MODIFIED, description = "Same as the answer with the ETag in `If-None-Match`"),
        SessionProblems,
    ),
)]
pub async fn list(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let mut best = prices::best(&state.db, user.id, dates::today()).await?;
    let trips: Vec<Trip> = store::trips(&state.db, user.id, None)
        .await?
        .into_iter()
        .map(|trip| {
            let (best, priced) = (best.remove(&trip.id), state.trips.prices(trip.trip_type));
            trip.into_trip(best, priced)
        })
        .collect();
    etag::json(&headers, &trips)
}

/// One trip with its cheapest options and price history.
#[utoipa::path(
    get,
    path = "/api/trips/{id}",
    tag = "trips",
    security(("session" = [])),
    params(
        ("id" = i64, Path, description = "The trip"),
        ("If-None-Match" = Option<String>, Header, description = "The ETag of an earlier answer"),
    ),
    responses(
        (status = OK, description = "The trip and its prices", body = TripDetail, headers(("ETag" = String, description = "Changes when the answer does"))),
        (status = NOT_MODIFIED, description = "Same as the answer with the ETag in `If-None-Match`"),
        (status = NOT_FOUND, description = "No such trip, or not yours", body = Problem, content_type = "application/problem+json"),
        SessionProblems,
    ),
)]
pub async fn read(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Id(id): Id,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    etag::json(&headers, &detail(&state, user.id, id).await?)
}

/// Adds a trip. It is checked right away if the account has an immediate
/// check left this hour, otherwise one interval later.
#[utoipa::path(
    post,
    path = "/api/trips",
    tag = "trips",
    security(("session" = [])),
    request_body = NewTrip,
    responses(
        (status = CREATED, description = "The new trip", body = TripDetail),
        (status = UNAUTHORIZED, description = "No valid session: sign in", body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "The account has as many trips as the server allows (`code`: `too_many_trips`)", body = Problem, content_type = "application/problem+json"),
        WriteProblems,
    ),
)]
pub async fn create(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    JsonBody(trip): JsonBody<NewTrip>,
) -> Result<(StatusCode, Json<TripDetail>), AppError> {
    let trip = validate::check(trip, state.trips.default_currency, None, dates::today())?;
    state.trips.refuse_unpriced(trip.search.trip_type, None)?;
    let interval = trip
        .check_interval_minutes
        .unwrap_or(state.trips.default_interval_minutes);
    let id = store::insert(&state.db, user.id, &trip, interval)
        .await?
        .ok_or(AppError::Conflict(Refusal::TooManyTrips))?;
    info!(trip_id = id, "trip created");
    check_new_search(&state, user.id, id, &trip).await?;
    Ok((
        StatusCode::CREATED,
        Json(detail(&state, user.id, id).await?),
    ))
}

/// Changes a trip, pauses or resumes it. A new search (airports, dates,
/// stay, currency or filters) drops the trip's prices and is checked like a
/// new trip; other sources or passengers are not a new search. A trip that
/// is over cannot be resumed.
#[utoipa::path(
    patch,
    path = "/api/trips/{id}",
    tag = "trips",
    security(("session" = [])),
    params(("id" = i64, Path, description = "The trip")),
    request_body = TripChanges,
    responses(
        (status = OK, description = "The trip as changed", body = TripDetail),
        (status = UNAUTHORIZED, description = "No valid session: sign in", body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such trip, or not yours", body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Resuming a trip that is over (`code`: `trip_over`)", body = Problem, content_type = "application/problem+json"),
        WriteProblems,
    ),
)]
pub async fn update(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Id(id): Id,
    JsonBody(changes): JsonBody<TripChanges>,
) -> Result<Json<TripDetail>, AppError> {
    let settings = &state.trips;
    let change = |row: StoredTrip| {
        let over = row.is_over();
        let current = row.into_trip(None, false);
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
    let trip = store::update(&state.db, user.id, id, default_interval, change).await?;
    check_new_search(&state, user.id, id, &trip).await?;
    Ok(Json(detail(&state, user.id, id).await?))
}

/// Deletes a trip and its prices.
#[utoipa::path(
    delete,
    path = "/api/trips/{id}",
    tag = "trips",
    security(("session" = [])),
    params(("id" = i64, Path, description = "The trip")),
    responses(
        (status = NO_CONTENT, description = "Deleted"),
        (status = FORBIDDEN, description = "Sent from another site's page (the cross-origin check)", body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such trip, or not yours", body = Problem, content_type = "application/problem+json"),
        SessionProblems,
    ),
)]
pub async fn delete(
    State(db): State<SqlitePool>,
    CurrentUser(user): CurrentUser,
    Id(id): Id,
) -> Result<StatusCode, AppError> {
    if !store::delete(&db, user.id, id).await? {
        return Err(AppError::NotFound);
    }
    info!(trip_id = id, "trip deleted");
    Ok(StatusCode::NO_CONTENT)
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
pub async fn stored(
    db: impl SqliteExecutor<'_>,
    user_id: i64,
    id: i64,
) -> Result<StoredTrip, AppError> {
    store::trips(db, user_id, Some(id))
        .await?
        .pop()
        .ok_or(AppError::NotFound)
}

pub async fn detail(state: &AppState, user_id: i64, id: i64) -> Result<TripDetail, AppError> {
    let trip = stored(&state.db, user_id, id).await?;
    let options = prices::options(&state.db, user_id, Some(id), dates::today()).await?;
    let cheapest: Vec<_> = options.into_iter().map(|(_, option)| option).collect();
    let history = prices::history(&state.db, user_id, id).await?;
    let sources = prices::sources(&state.db, user_id, id).await?;
    let priced = state.trips.prices(trip.trip_type);
    Ok(TripDetail {
        trip: trip.into_trip(cheapest.first().cloned(), priced),
        cheapest,
        history,
        sources,
    })
}
