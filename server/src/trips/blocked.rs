//! The airlines an account never wants, and the list to choose them from.
//! A new list restarts every trip of the account that is not over, as a
//! new search does (`store::start_over`), but quietly: their next first
//! price sends no alert. The unpaused ones are due at once, through the
//! checker's schedule: the account's immediate checks are not spent.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, HeaderValue, header},
    response::Response,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tracing::info;
use utoipa::ToSchema;

use super::store;
use crate::{
    airlines,
    auth::current_user::CurrentUser,
    error::{AppError, Field, Problem, Rule, SessionProblems, Violation, WriteProblems},
    http::{JsonBody, etag},
    state::AppState,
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

/// The airlines an account never wants. Options flown by them are never
/// saved, shown or alerted on.
#[derive(Serialize, ToSchema)]
pub struct BlockedAirlines {
    /// Sorted by code.
    airlines: Vec<Airline>,
}

/// A new list of blocked airlines.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewBlockedAirlines {
    /// IATA codes of airlines in `GET /api/airlines`, or already blocked,
    /// any case; kept upper case, each once. Empty for none.
    airlines: Vec<String>,
}

impl BlockedAirlines {
    fn of(codes: Vec<String>) -> Self {
        let airlines = codes.into_iter().map(Airline::of).collect();
        Self { airlines }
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
        .map(|&(code, name)| Airline {
            code: code.to_owned(),
            name: Some(name),
        })
        .collect();
    let mut response = etag::json(&headers, &all)?;
    let cache = HeaderValue::from_static(AIRLINES_CACHE);
    response.headers_mut().insert(header::CACHE_CONTROL, cache);
    Ok(response)
}

/// The signed-in account's blocked airlines.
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
    let blocked = BlockedAirlines::of(load(&db, user.id).await?);
    etag::json(&headers, &blocked)
}

/// Replaces the signed-in account's blocked airlines. A different list
/// restarts every trip that is not over, as a new search: its prices go, it
/// is due at once unless paused (not counted as an immediate check), and
/// its next first price sends no alert.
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
    let stored = load(&state.db, user.id).await?;
    let airlines = known(&body.airlines, &stored)?;
    if airlines != stored {
        let restarted = save(&state.db, user.id, &airlines).await?;
        info!(
            airlines = airlines.len(),
            trips = restarted,
            "blocked airlines changed, trips restarted"
        );
        state.checker.notify_one();
    }
    Ok(Json(BlockedAirlines::of(airlines)))
}

/// Upper case, sorted, each once; every code must be an airline in service
/// or one already blocked (a release may drop an airline from the table).
fn known(codes: &[String], stored: &[String]) -> Result<Vec<String>, AppError> {
    let mut cleaned: Vec<String> = codes
        .iter()
        .map(|code| code.trim().to_ascii_uppercase())
        .collect();
    let unknown = |code: &String| airlines::name(code).is_none() && !stored.contains(code);
    if cleaned.iter().any(unknown) {
        let violation = Violation {
            field: Field::Airlines,
            code: Rule::UnknownAirline,
        };
        return Err(AppError::Rules(vec![violation]));
    }
    cleaned.sort();
    cleaned.dedup();
    Ok(cleaned)
}

async fn load(db: &SqlitePool, user_id: i64) -> Result<Vec<String>, sqlx::Error> {
    let joined = sqlx::query_scalar!(
        r#"SELECT blocked_airlines AS "airlines?" FROM users WHERE id = ?1"#,
        user_id,
    )
    .fetch_optional(db)
    .await?
    .flatten();
    Ok(super::airline_codes(joined.as_deref()))
}

/// Saves the list and restarts the account's trips that are not over (the
/// checker's `next_due` rule), in one transaction: how many.
async fn save(db: &SqlitePool, user_id: i64, airlines: &[String]) -> Result<usize, sqlx::Error> {
    let joined = (!airlines.is_empty()).then(|| airlines.join(","));
    let mut transaction = db.begin().await?;
    sqlx::query!(
        "UPDATE users SET blocked_airlines = ?2 WHERE id = ?1",
        user_id,
        joined,
    )
    .execute(&mut *transaction)
    .await?;
    let restarted = sqlx::query_scalar!(
        r#"UPDATE trips
        SET next_check_at =
            CASE WHEN paused THEN next_check_at ELSE MIN(next_check_at, unixepoch()) END
        WHERE user_id = ?1 AND date(latest_return, -min_stay_days || ' days') >= date('now')
        RETURNING id AS "id!""#,
        user_id,
    )
    .fetch_all(&mut *transaction)
    .await?;
    for id in &restarted {
        store::start_over(&mut transaction, *id, true).await?;
    }
    transaction.commit().await?;
    Ok(restarted.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(list: &[&str]) -> Vec<String> {
        list.iter().map(|code| (*code).to_owned()).collect()
    }

    #[test]
    fn codes_are_cleaned_up_and_unknown_ones_refused() {
        let cleaned = known(&codes(&[" w4", "FR", "fr"]), &[]).unwrap();
        assert_eq!(cleaned, ["FR", "W4"]);
        assert!(known(&codes(&["FR", "XX"]), &[]).is_err());
        assert!(known(&[], &[]).unwrap().is_empty());
        // No longer in the table, but already blocked: kept.
        let dropped = codes(&["XX"]);
        assert_eq!(
            known(&codes(&["FR", "xx"]), &dropped).unwrap(),
            ["FR", "XX"]
        );
    }
}
