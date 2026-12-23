//! The tools: what an agent reads about each, and what each does. The trip
//! rules are not here but in `trips::service`, as for the HTTP API.

use axum::http::StatusCode;
use rmcp::model::{CallToolResult, ContentBlock, JsonObject, Tool, ToolAnnotations};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::task::spawn_blocking;
use utoipa::ToSchema;

use super::schema;
use crate::{
    airports,
    auth::KeyKind,
    error::{AppError, Field, Rule, Violation},
    state::AppState,
    trips::{INTERVAL_CHOICES, NewTrip, TripChanges, TripDetail, service},
};

/// Characters `find_airports` takes: the longest airport name has 90.
const MAX_QUERY_LENGTH: usize = 100;

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct AirportQuery {
    /// A city, an airport's name or an IATA code, in English or Italian:
    /// `Milan`, `Madeira`, `MXP`. One place at a time, no country, at most
    /// 100 characters.
    query: String,
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct Nothing {}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OneTrip {
    /// The trip's `id`, from list_trips.
    trip_id: i64,
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ChangedTrip {
    /// The trip's `id`, from list_trips.
    trip_id: i64,
    changes: TripChanges,
}

/// Every tool with the kind of key it takes.
pub fn all() -> [(KeyKind, Tool); 6] {
    let reads = ToolAnnotations::new().read_only(true).open_world(false);
    let writes = ToolAnnotations::new().read_only(false).open_world(true);
    [
        (
            KeyKind::Read,
            tool::<AirportQuery>(
                "find_airports",
                "Find airports",
                "Finds airports with scheduled flights by city, airport name or IATA code, best \
                match first, at most 12. Trips need the `code` of each airport; a big city has \
                several (Milan: MXP, LIN, BGY), and a trip can use them all.",
                reads.clone(),
            ),
        ),
        (
            KeyKind::Read,
            tool::<Nothing>(
                "list_trips",
                "List trips",
                "Lists the person's trips with their airports, dates, status, last and next \
                check, and `best`, the best price now. A price is per person, its `amount` in \
                the currency's smallest unit: 11900 EUR is 119.00 euros.",
                reads.clone(),
            ),
        ),
        (
            KeyKind::Read,
            tool::<OneTrip>(
                "get_trip",
                "Read a trip",
                "Reads one trip with `cheapest`, its cheapest options (at most one per route \
                and departure day: dates, airline, stops, where to book), and `sources`: what \
                each price source did in the last check, or why it was skipped. `lastCheckedAt` \
                says how fresh it is. A price is per person, its `amount` in the currency's \
                smallest unit: 11900 EUR is 119.00 euros.",
                reads,
            ),
        ),
        (
            KeyKind::Change,
            tool::<NewTrip>(
                "create_trip",
                "Add a trip",
                "Adds a trip to watch and answers it as get_trip does. Needs origins, \
                destinations (codes from find_airports), earliestDeparture, latestReturn and, \
                except for a one-way, minStayDays and maxStayDays. One trip covers every \
                combination of its airports (at most 12 pairs), days and stay lengths, so add \
                one trip and not several. Its first check is queued by itself as a rule, no \
                need for check_trip: read it with get_trip a minute or two later.",
                writes.clone().destructive(false).idempotent(false),
            ),
        ),
        (
            KeyKind::Change,
            tool::<ChangedTrip>(
                "change_trip",
                "Change a trip",
                "Changes a trip; what is left out of `changes` stays as it is. To add or remove \
                airports, send only those, as in {\"origins\": {\"add\": [\"BGY\"], \"remove\": \
                [\"LIN\"]}}: a whole list replaces what the person chose meanwhile. \
                {\"paused\": true} pauses it, {\"paused\": false} resumes it. Changing its \
                type, airports, dates, stay, currency or filters is a new search: the prices \
                and the price history found so far are dropped and it is checked again.",
                writes.clone().destructive(true).idempotent(true),
            ),
        ),
        (
            KeyKind::Change,
            tool::<OneTrip>(
                "check_trip",
                "Check a trip now",
                "Queues a check of a trip's prices now, instead of at its next check. Read the \
                trip with get_trip a minute or two later: `lastCheckedAt` moves when the check \
                is done. Refused for a trip that was checked in the last hour, is paused or is \
                over.",
                writes.destructive(false).idempotent(false),
            ),
        ),
    ]
}

fn tool<T: ToSchema>(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    hints: ToolAnnotations,
) -> Tool {
    let mut tool = Tool::new(name, description, schema::of::<T>());
    tool.title = Some(title.to_owned());
    tool.annotations = Some(hints);
    tool
}

/// Runs a tool of `all` for the person.
pub async fn call(
    state: &AppState,
    user_id: i64,
    name: &str,
    arguments: JsonObject,
) -> Result<Value, AppError> {
    match name {
        "find_airports" => {
            let AirportQuery { query } = read(arguments)?;
            if query.chars().count() > MAX_QUERY_LENGTH {
                return Err(AppError::Invalid(
                    "query: at most 100 characters, the name of one place",
                ));
            }
            // It reads the whole airport file, too long for a thread that
            // answers requests.
            let found = spawn_blocking(move || airports::search(&query))
                .await
                .map_err(|error| AppError::Internal(error.into()))?
                .map_err(|error| AppError::Internal(error.into()))?;
            if found.is_empty() {
                return Err(AppError::Invalid(
                    "no airport found: ask for one place at a time and without its country \
                    (Milan, not Milan, Italy), or for a bigger city near it",
                ));
            }
            Ok(json!({ "airports": found }))
        }
        "list_trips" => {
            let Nothing {} = read(arguments)?;
            Ok(json!({ "trips": service::list(state, user_id).await? }))
        }
        "get_trip" => {
            let OneTrip { trip_id } = read(arguments)?;
            Ok(brief(&service::detail(state, user_id, trip_id).await?))
        }
        "create_trip" => {
            let trip = read(arguments)?;
            Ok(brief(&service::create(state, user_id, trip, None).await?))
        }
        "change_trip" => {
            let ChangedTrip { trip_id, changes } = read(arguments)?;
            let changed = service::update(state, user_id, trip_id, changes).await?;
            Ok(brief(&changed))
        }
        "check_trip" => {
            let OneTrip { trip_id } = read(arguments)?;
            Ok(brief(&service::check_now(state, user_id, trip_id).await?))
        }
        _ => Err(AppError::NotFound),
    }
}

fn read<T: DeserializeOwned>(arguments: JsonObject) -> Result<T, AppError> {
    serde_path_to_error::deserialize(Value::Object(arguments)).map_err(|error| AppError::BadBody {
        status: StatusCode::UNPROCESSABLE_ENTITY,
        detail: format!("wrong arguments: {error}"),
    })
}

/// A trip without its price history: a point per check, for months. The app
/// draws it, a model only pays for it.
fn brief(detail: &TripDetail) -> Value {
    let mut data = json!(detail);
    if let Some(data) = data.as_object_mut() {
        data.remove("history");
    }
    data
}

/// Why a tool did not do it, in words the agent can act on.
pub fn refusal(error: &AppError) -> CallToolResult {
    error.log();
    let text = match error {
        AppError::NotFound => "no such trip: list_trips has the ids".to_owned(),
        AppError::ReadOnlyKey => {
            "this API key can only read: its person can make one that may change trips".to_owned()
        }
        // The account was removed during the call, and its keys with it.
        AppError::Unauthorized => AppError::BadApiKey.to_string(),
        AppError::TooSoon { retry_after, .. } => {
            let minutes = retry_after.as_secs().div_ceil(60);
            format!("{error} (possible in {minutes} min)")
        }
        AppError::Rules(broken) => broken.iter().map(rule).collect::<Vec<_>>().join("; "),
        _ => error.to_string(),
    };
    CallToolResult::error(vec![ContentBlock::text(text)])
}

/// A broken rule with its field, and where to find what the field takes.
fn rule(broken: &Violation) -> String {
    let hint = match (broken.field, broken.code) {
        (_, Rule::UnknownAirport) => " (find_airports has the codes)".to_owned(),
        (Field::CheckIntervalMinutes, _) => format!(" ({INTERVAL_CHOICES:?})"),
        _ => String::new(),
    };
    let field = json!(broken.field);
    let field = field.as_str().unwrap_or_default();
    format!("{field}: {}{hint}", broken.message())
}
