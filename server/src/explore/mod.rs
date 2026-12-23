//! Explore: where the account can go cheaply. The cheapest round trip to
//! every destination from a few airports, in a month, for a stay range,
//! from Travelpayouts' cached prices (see `providers::Explorer`). Nothing
//! is stored but the source's answers in the request cache.

mod search;

#[cfg(test)]
mod tests;

use axum::{extract::State, http::HeaderMap, response::Response};
use std::time::Duration;

use futures_util::future::join_all;
use tokio::time::timeout;
use utoipa_axum::{router::OpenApiRouter, routes};

use self::search::{ExploreParams, Search};
use crate::{
    auth::current_user::CurrentUser,
    dates,
    error::{AppError, Problem, SessionProblems},
    http::{QueryParams, etag},
    state::AppState,
    trips::{self, PriceOption},
};

/// The cheapest round trip to each destination from these airports,
/// leaving in the month, cheapest first. The prices are Travelpayouts':
/// fares Aviasales users found in the last days, not a live search, so a
/// destination or a date nobody searched is missing. The account's blocked
/// airlines and safety lists apply as they do to trips. Answers are reused
/// for an hour, whoever asked.
#[utoipa::path(
    get,
    path = "/api/explore",
    tag = "explore",
    security(("session" = [])),
    params(
        ExploreParams,
        ("If-None-Match" = Option<String>, Header, description = "The ETag of an earlier answer"),
    ),
    responses(
        (status = OK, description = "One option per destination airport, cheapest first", body = [PriceOption], headers(("ETag" = String, description = "Changes when the answer does"))),
        (status = NOT_MODIFIED, description = "Same as the answer with the ETag in `If-None-Match`"),
        (status = BAD_REQUEST, description = "A parameter is missing or malformed", body = Problem, content_type = "application/problem+json"),
        (status = UNPROCESSABLE_ENTITY, description = "Values break rules (`errors` says which)", body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "The account's searches asked Travelpayouts too often in the last hour; `code`: `explore_calls_used`. Searches already answered in the hour still work", body = Problem, content_type = "application/problem+json", headers(("Retry-After" = u64, description = "Seconds until it is possible"))),
        (status = SERVICE_UNAVAILABLE, description = "The server has no Travelpayouts (`sources` in `GET /api/server`), it is held (it asked to wait or refused us) or it did not answer: `detail` says which, `Retry-After` when known", body = Problem, content_type = "application/problem+json", headers(("Retry-After" = u64, description = "Seconds until the hold ends, or the wait the source asked for; sent when known"))),
        SessionProblems,
    ),
)]
pub async fn explore(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    headers: HeaderMap,
    QueryParams(params): QueryParams<ExploreParams>,
) -> Result<Response, AppError> {
    let search = Search::check(params, dates::today())?;
    let explorer = state.explorer.as_deref();
    let explorer = explorer.ok_or(AppError::Unavailable {
        detail: "explore needs travelpayouts (TRAVELPAYOUTS_TOKEN), which this server does not have",
        retry_after: None,
    })?;
    let currency = state.trips.default_currency;
    let asks = search.origins.iter().map(|origin| {
        let (month, direct) = (search.month, search.direct);
        explorer.round_trips(&state.db, user.id, origin, month, currency, direct)
    });
    // Every airport is asked to the end, so the answers that came are
    // cached even when another failed: a retry asks only that one.
    let answers = timeout(DEADLINE, join_all(asks)).await.map_err(|_| {
        let detail = "travelpayouts is slow, try again later";
        let retry_after = None;
        AppError::Unavailable {
            detail,
            retry_after,
        }
    })?;
    let answers: Result<Vec<_>, AppError> = answers.into_iter().collect();
    let quotes = answers?.into_iter().flatten().collect();
    let left_out = trips::left_out(&state.db, user.id).await?;
    let found: Vec<PriceOption> = search
        .cheapest(quotes, left_out)
        .into_iter()
        .map(PriceOption::from)
        .collect();
    etag::json(&headers, &found)
}

/// The longest a search waits for the source: most take a second or two,
/// twelve airports two at a time a few more.
const DEADLINE: Duration = Duration::from_secs(20);

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(explore))
}
