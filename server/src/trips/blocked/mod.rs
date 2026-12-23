//! The airlines an account never wants: its own block list, the list to
//! choose them from, and the official safety lists it can turn on. When
//! what it leaves out changes, every trip of the account that is not over
//! restarts, as a new search does (`restart::start_over`), but quietly: their
//! next first price sends no alert. The unpaused ones are due at once,
//! through the checker's schedule: the account's immediate checks are not
//! spent.

mod choice;

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, HeaderValue, header},
    response::Response,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use time::{Date, OffsetDateTime};
use tracing::info;
use utoipa::ToSchema;

use self::choice::Choice;
use crate::{
    airlines,
    auth::current_user::CurrentUser,
    dates,
    db::begin_write,
    error::{AppError, Problem, SessionProblems, WriteProblems},
    http::{JsonBody, etag},
    safety_lists::{self, SafetyListId},
    state::AppState,
    trips::list_change::ListChange,
};

/// The table changes only with a release; the ETag catches that.
const AIRLINES_CACHE: &str = "private, max-age=86400";

/// An airline.
#[derive(Serialize, ToSchema)]
pub struct Airline {
    /// Two character IATA code.
    code: String,
    /// Null only in a block list, for an airline no longer in service.
    #[schema(required = true)]
    name: Option<&'static str>,
}

impl Airline {
    fn of(code: String) -> Self {
        let name = airlines::name(&code);
        Self { code, name }
    }
}

/// The airlines an account never wants: its own block list and the
/// official safety lists it turned on. Options flown by them are never
/// saved, shown or alerted on.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BlockedAirlines {
    /// The account's own, sorted by code.
    airlines: Vec<Airline>,
    /// Every official safety list the server has a copy of.
    safety_lists: Vec<SafetyList>,
}

/// An official list of airlines banned on safety grounds, as the server
/// last read it (or as bundled, before its first read). The official list
/// is what counts: the copy can be out of date.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SafetyList {
    id: SafetyListId,
    /// The date the official page gives the file the copy was made from.
    date: Date,
    /// How many of its airlines have an IATA code: the ones left out.
    /// Airlines without one never show up in prices.
    airlines: usize,
    /// The official page.
    link: &'static str,
    /// The last read of the official file that was used; null before the
    /// first one, or with the refresh turned off.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    checked_at: Option<OffsetDateTime>,
    /// Since when the official file could not be read or did not pass the
    /// checks; null when the last read was used. The stored copy still
    /// applies meanwhile.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(required = true)]
    failing_since: Option<OffsetDateTime>,
    /// Whether the account leaves its airlines out.
    on: bool,
}

/// What changes in what an account never wants; what is left out of the
/// body stays as it is.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewBlockedAirlines {
    /// The block list: IATA codes of airlines in `GET /api/airlines`, or
    /// already blocked, any case; kept upper case, each once. An empty list
    /// for none.
    #[serde(default)]
    airlines: Option<ListChange<String>>,
    /// The safety lists whose airlines are left out, each once; an empty
    /// list for none.
    #[serde(default)]
    safety_lists: Option<ListChange<SafetyListId>>,
}

impl BlockedAirlines {
    fn of(choice: Choice, lists: &[safety_lists::Stored]) -> Self {
        let safety_lists = lists
            .iter()
            .map(|stored| SafetyList {
                id: stored.id,
                date: stored.list.date,
                airlines: stored.list.airlines.len(),
                link: stored.id.official().page,
                checked_at: stored.checked_at.map(dates::instant),
                failing_since: stored.failed_at.map(dates::instant),
                on: choice.lists.contains(&stored.id),
            })
            .collect();
        let airlines = choice.airlines.into_iter().map(Airline::of).collect();
        Self {
            airlines,
            safety_lists,
        }
    }
}

/// Every airline in service, by code, for choosing blocked ones. Cached a
/// day; the list changes only with a new server version.
#[utoipa::path(
    get,
    path = "/api/airlines",
    tag = "airlines",
    security(("session" = [])),
    params(("If-None-Match" = Option<String>, Header, description = "The ETag of an earlier answer")),
    responses(
        (status = OK, description = "The airlines, sorted by code", body = [Airline], headers(("ETag" = String, description = "Changes when the answer does"))),
        (status = NOT_MODIFIED, description = "Same as the answer with the ETag in `If-None-Match`"),
        SessionProblems,
    ),
)]
pub async fn list_airlines(_user: CurrentUser, headers: HeaderMap) -> Result<Response, AppError> {
    let all: Vec<Airline> = airlines::all()
        .iter()
        .map(|airline| Airline {
            code: airline.code.to_owned(),
            name: Some(airline.name),
        })
        .collect();
    let mut response = etag::json(&headers, &all)?;
    let cache = HeaderValue::from_static(AIRLINES_CACHE);
    response.headers_mut().insert(header::CACHE_CONTROL, cache);
    Ok(response)
}

/// What an account leaves out: its blocked airlines and those of the
/// safety lists it turned on.
pub async fn left_out(db: &SqlitePool, user_id: i64) -> Result<Vec<String>, sqlx::Error> {
    let lists = safety_lists::load(db).await?;
    Ok(choice::load(db, user_id).await?.left_out(&lists))
}

/// The signed-in account's blocked airlines and safety lists.
#[utoipa::path(
    get,
    path = "/api/me/blocked-airlines",
    tag = "airlines",
    security(("session" = [])),
    params(("If-None-Match" = Option<String>, Header, description = "The ETag of an earlier answer")),
    responses(
        (status = OK, description = "The blocked airlines", body = BlockedAirlines, headers(("ETag" = String, description = "Changes when the answer does"))),
        (status = NOT_MODIFIED, description = "Same as the answer with the ETag in `If-None-Match`"),
        SessionProblems,
    ),
)]
pub async fn read_blocked(
    State(db): State<SqlitePool>,
    CurrentUser(user): CurrentUser,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let lists = safety_lists::load(&db).await?;
    let blocked = BlockedAirlines::of(choice::load(&db, user.id).await?, &lists);
    etag::json(&headers, &blocked)
}

/// Replaces the signed-in account's blocked airlines, its safety lists, or
/// both. When the airlines left out change (the blocked ones and
/// those on the lists turned on), every trip that is not over restarts, as
/// a new search: its prices go, it is due at once unless paused (not
/// counted as an immediate check), and its next first price sends no alert.
#[utoipa::path(
    put,
    path = "/api/me/blocked-airlines",
    tag = "airlines",
    security(("session" = [])),
    request_body = NewBlockedAirlines,
    responses(
        (status = OK, description = "The blocked airlines as saved", body = BlockedAirlines),
        (status = UNAUTHORIZED, description = "No valid session: sign in", body = Problem, content_type = "application/problem+json"),
        WriteProblems,
    ),
)]
pub async fn replace_blocked(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    JsonBody(body): JsonBody<NewBlockedAirlines>,
) -> Result<Json<BlockedAirlines>, AppError> {
    let lists = safety_lists::load(&state.db).await?;
    // What is left out stays, also next to another change at the same moment.
    let mut transaction = begin_write(&state.db).await?;
    let stored = choice::load(&mut *transaction, user.id).await?;
    let choice = Choice::chosen(body.airlines, body.safety_lists, &stored)?;
    if choice != stored {
        let left_out = choice.left_out(&lists);
        let restart = left_out != stored.left_out(&lists);
        let restarted = choice::save(&mut transaction, user.id, &choice, restart).await?;
        transaction.commit().await?;
        info!(
            airlines = left_out.len(),
            trips = restarted,
            "blocked airlines changed"
        );
        state.checker.notify_one();
    }
    Ok(Json(BlockedAirlines::of(choice, &lists)))
}
