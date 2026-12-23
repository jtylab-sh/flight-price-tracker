use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::Response,
};
use sqlx::SqlitePool;
use tracing::{Instrument, info};

use super::{
    input::{NewTrip, TripChanges},
    model::{Trip, TripDetail},
    service, store,
};
use crate::{
    auth::current_user::CurrentUser,
    error::{AppError, Problem, SessionProblems, WriteProblems},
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
    etag::json(&headers, &service::list(&state, user.id).await?)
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
    etag::json(&headers, &service::detail(&state, user.id, id).await?)
}

/// Adds a trip. It is checked right away if the account has an immediate
/// check left this hour, otherwise one interval later.
#[utoipa::path(
    post,
    path = "/api/trips",
    tag = "trips",
    security(("session" = [])),
    params(("Idempotency-Key" = Option<String>, Header, description = "Any text of up to 64 characters. The same request sent again with it within an hour, as after a lost answer, gets the trip the first one made")),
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
    headers: HeaderMap,
    JsonBody(trip): JsonBody<NewTrip>,
) -> Result<(StatusCode, Json<TripDetail>), AppError> {
    let key = headers
        .get("idempotency-key")
        .and_then(|key| key.to_str().ok())
        .filter(|key| key.len() <= 64)
        .map(ToOwned::to_owned);
    // A task of its own: a connection that closes cannot stop it between the
    // trip and its key.
    let create = async move { service::create(&state, user.id, trip, key).await };
    let created = tokio::spawn(create.in_current_span())
        .await
        .map_err(|error| AppError::Internal(error.into()))??;
    Ok((StatusCode::CREATED, Json(created)))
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
    Ok(Json(service::update(&state, user.id, id, changes).await?))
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
