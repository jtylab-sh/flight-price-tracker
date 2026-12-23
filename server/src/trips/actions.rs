use std::time::Duration;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::Response,
};
use clap::ValueEnum;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use super::{
    IMMEDIATE_CHECKS_PER_HOUR, INTERVAL_CHOICES, MAX_TRIPS,
    handlers::{detail, stored},
    immediate,
    model::TripDetail,
    row::StoredTrip,
    validate::{
        MAX_AIRPORT_PAIRS, MAX_DAYS_AHEAD, MAX_NAME_LENGTH, MAX_STAY_DAYS, MAX_WINDOW_DAYS,
        PASSENGERS, STOP_CHOICES, TRAVEL_MINUTES,
    },
};
use crate::{
    auth::current_user::CurrentUser,
    dates,
    db::begin_write,
    error::{AppError, Problem, Refusal, SessionProblems},
    http::{Id, etag},
    money::Currency,
    providers::{self, Source, SourceInfo},
    state::AppState,
};

/// What the server allows and uses for trips, so forms never hard-code it.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    /// Minutes between checks of trips that do not choose an interval.
    default_check_interval_minutes: u32,
    /// The intervals, in minutes, a trip may choose instead.
    check_interval_choices: Vec<u32>,
    default_currency: Currency,
    currencies: Vec<Currency>,
    /// How many of the cheapest options a trip keeps.
    cheapest_options: u16,
    /// Whether a price source is configured. Without one, trips can be
    /// added but no prices are checked.
    price_source: bool,
    /// The sources a trip asks when it chooses none, in order: the
    /// configured ones, freshest first. Only these can answer a trip.
    default_sources: Vec<Source>,
    /// Every source this server knows, configured or not, with its caps and
    /// the calls it made this month.
    sources: Vec<SourceInfo>,
    /// Trips per account.
    max_trips: u32,
    /// Origins times destinations, at most.
    max_airport_pairs: usize,
    /// From the first departure day to the last return day, at most.
    max_window_days: i64,
    max_stay_days: u16,
    max_name_length: usize,
    /// How many days after today a new search may start, at most.
    max_days_ahead: i64,
    /// Minutes after a trip's last check before Check now is allowed.
    check_now_gap_minutes: u64,
    /// Immediate checks (Check now, a new trip, a changed search) per
    /// account and hour.
    immediate_checks_per_hour: u32,
    /// What a trip's `maxStops` may be.
    stop_choices: Vec<u8>,
    /// The shortest and longest `maxTravelMinutes` a trip may set.
    min_travel_minutes: u32,
    max_travel_minutes: u32,
    max_passengers: u8,
    /// When the weekly summary goes out next; then every week at the same
    /// local hour of the server's time zone. Null only if it cannot be
    /// worked out.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    next_digest_at: Option<OffsetDateTime>,
    /// The server's time zone (`TZ`): a zone name, a POSIX TZ string or `UTC`.
    time_zone: String,
    /// Whether people can add passkeys and sign in with them: `PUBLIC_URL`
    /// is set to the server's https address.
    passkeys: bool,
}

/// Checks the trip as soon as the checker is free, instead of at its next
/// check. It takes one of the account's immediate checks of this hour, or
/// none when the trip is due already (waiting for the checker, or being
/// checked).
#[utoipa::path(
    post,
    path = "/api/trips/{id}/check",
    tag = "trips",
    security(("session" = [])),
    params(("id" = i64, Path, description = "The trip")),
    responses(
        (status = ACCEPTED, description = "The check is queued; the trip as it is now", body = TripDetail),
        (status = FORBIDDEN, description = "Sent from another site's page (the cross-origin check)", body = Problem, content_type = "application/problem+json"),
        (status = NOT_FOUND, description = "No such trip, or not yours", body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Not possible for this trip now; `code`: `no_price_source`, `trip_over` or `trip_paused`", body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "Possible later; `code`: `checked_recently` (within `checkNowGapMinutes` of the last check), `retry_scheduled` (failing, a retry is planned) or `hourly_checks_used`", body = Problem, content_type = "application/problem+json", headers(("Retry-After" = u64, description = "Seconds until it is possible"))),
        SessionProblems,
    ),
)]
pub async fn check_now(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    Id(id): Id,
) -> Result<(StatusCode, Json<TripDetail>), AppError> {
    let mut transaction = begin_write(&state.db).await?;
    let trip = stored(&mut *transaction, user.id, id).await?;
    refuse(&state, &trip)?;
    // One that is due already is waiting for the checker, or being checked.
    if trip.next_check_at > dates::now() {
        let taken = immediate::take_immediate_check(&mut transaction, user.id).await?;
        taken.map_err(|retry_after| AppError::TooSoon {
            reason: Refusal::HourlyChecksUsed,
            retry_after,
        })?;
        immediate::check_soon(&mut transaction, user.id, id).await?;
    }
    transaction.commit().await?;
    state.checker.notify_one();
    Ok((
        StatusCode::ACCEPTED,
        Json(detail(&state, user.id, id).await?),
    ))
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

/// The server's trip settings and limits, for the forms of the web app.
#[utoipa::path(
    get,
    path = "/api/server",
    tag = "trips",
    security(("session" = [])),
    params(("If-None-Match" = Option<String>, Header, description = "The ETag of an earlier answer")),
    responses(
        (status = OK, description = "The settings", body = ServerInfo, headers(("ETag" = String, description = "Changes when the answer does"))),
        (status = NOT_MODIFIED, description = "Same as the answer with the ETag in `If-None-Match`"),
        SessionProblems,
    ),
)]
pub async fn server_info(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let settings = &state.trips;
    let today = dates::today();
    let sources = providers::describe(&settings.sources, &state.db, today, user.is_admin).await?;
    let default_sources = settings
        .sources
        .iter()
        .filter(|setup| setup.off.is_none())
        .map(|setup| setup.source)
        .collect();
    let info = ServerInfo {
        default_check_interval_minutes: settings.default_interval_minutes,
        check_interval_choices: INTERVAL_CHOICES.to_vec(),
        default_currency: settings.default_currency,
        currencies: Currency::value_variants().to_vec(),
        cheapest_options: settings.cheapest_options,
        price_source: settings.price_source,
        default_sources,
        sources,
        max_trips: MAX_TRIPS,
        max_airport_pairs: MAX_AIRPORT_PAIRS,
        max_window_days: MAX_WINDOW_DAYS,
        max_stay_days: MAX_STAY_DAYS,
        max_name_length: MAX_NAME_LENGTH,
        max_days_ahead: MAX_DAYS_AHEAD,
        check_now_gap_minutes: settings.check_now_gap.as_secs() / 60,
        immediate_checks_per_hour: IMMEDIATE_CHECKS_PER_HOUR,
        stop_choices: STOP_CHOICES.to_vec(),
        min_travel_minutes: *TRAVEL_MINUTES.start(),
        max_travel_minutes: *TRAVEL_MINUTES.end(),
        max_passengers: *PASSENGERS.end(),
        next_digest_at: state
            .digest
            .around(dates::now())
            .map(|(_, next)| dates::instant(next)),
        time_zone: state.digest.zone.name.clone(),
        passkeys: state.auth.passkeys_on(),
    };
    etag::json(&headers, &info)
}
