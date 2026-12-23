//! "Describe your trip": a person types what they want, a model reads it and
//! the answer is a draft of a trip, for them to check and save. One text is
//! one call to Anthropic, counted before it is sent. Sent are our
//! instructions, today's date and the text, nothing about the person.
//! Nothing is stored, and neither the text nor what was read is ever logged.
//! Off without `DESCRIBE_API_KEY`.

mod answer;
mod config;
mod model;
mod prompt;

#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use axum::{
    Json,
    extract::{DefaultBodyLimit, State},
};
use serde::Deserialize;
use sqlx::SqlitePool;
use time::{OffsetDateTime, Time};
use tracing::{info, warn};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use self::{
    answer::{Answer, TripDraft},
    model::{Failure, Model, Reply, Usage},
};
pub use config::DescribeConfig;

use crate::{
    airports,
    auth::current_user::CurrentUser,
    config::Secret,
    dates,
    error::{AppError, BoxError, Field, Problem, Refusal, Rule, Violation, WriteProblems},
    http::JsonBody,
    limiter::Limiter,
    providers,
    state::AppState,
};

/// Characters a text may have.
pub const MAX_TEXT_LENGTH: usize = 500;
/// A text of that length with every character escaped, and some room.
const BODY_LIMIT: usize = 16 * 1024;
const DAY: Duration = Duration::from_secs(24 * 3600);

/// Reads texts, within the server's limits.
pub struct Describer {
    model: Model,
    per_person: Limiter,
    per_month: u32,
}

/// The describer of this server's settings; None without a key.
pub fn configured(config: &DescribeConfig) -> Result<Option<Describer>, BoxError> {
    let Some(key) = Secret::given(config.describe_api_key.as_ref()) else {
        info!("describe your trip is off: no DESCRIBE_API_KEY");
        return Ok(None);
    };
    let model = &config.describe_model;
    let describer = Describer {
        model: Model::new(key, model, &config.describe_base_url)?,
        per_person: Limiter::new(config.describe_per_person, DAY),
        per_month: config.describe_per_month,
    };
    info!(model, "describe your trip is on");
    Ok(Some(describer))
}

impl Describer {
    /// What `text` says, for one of the account's readings and one of the
    /// month's. A reading that fails counts too: it may have been billed.
    async fn read(&self, db: &SqlitePool, user_id: i64, text: &str) -> Result<TripDraft, AppError> {
        let used_up = |retry_after| AppError::TooSoon {
            reason: Refusal::ReadingsUsed,
            retry_after,
        };
        let started = Instant::now();
        self.per_person.take(user_id, started).map_err(used_up)?;
        let now = OffsetDateTime::now_utc();
        let today = now.date();
        let reserved = providers::reserve_reading(db, self.per_month, today).await?;
        let Some(readings_this_month) = reserved else {
            let next = dates::next_month(today).unwrap_or(today);
            let left = OffsetDateTime::new_utc(next, Time::MIDNIGHT) - now;
            return Err(used_up(left.unsigned_abs()));
        };
        let answer = self.model.ask(today, text).await.and_then(parse);
        let duration_ms = started.elapsed().as_millis();
        match answer {
            Ok((answer, usage)) => {
                let (input_tokens, output_tokens) = (usage.input_tokens, usage.output_tokens);
                info!(
                    duration_ms,
                    input_tokens, output_tokens, readings_this_month, "trip text read"
                );
                let airports =
                    airports::read().map_err(|error| AppError::Internal(error.into()))?;
                Ok(answer.draft(&airports))
            }
            Err(error) => {
                warn!(duration_ms, readings_this_month, %error, "trip text not read");
                Err(AppError::Unavailable {
                    detail: "the text could not be read, try again or fill in the trip yourself",
                    retry_after: None,
                })
            }
        }
    }
}

/// What is wrong with an answer is not said: serde would quote it.
fn parse(reply: Reply) -> Result<(Answer, Usage), Failure> {
    let answer = serde_json::from_str(&reply.text).map_err(|_| Failure::Unreadable)?;
    Ok((answer, reply.usage))
}

/// What a person typed about a trip.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct Description {
    /// In any language, up to `maxDescriptionLength` of `GET /api/server`.
    text: String,
}

/// Reads a text about a trip into a draft, for the person to check, complete
/// and save as a new trip. Nothing is saved here. The text and today's date
/// go to Anthropic, whose model reads them: one call, billed to the server's
/// key, that counts against the limits even when it fails.
#[utoipa::path(
    post,
    path = "/api/describe-trip",
    tag = "trips",
    security(("session" = [])),
    request_body = Description,
    responses(
        (status = OK, description = "What the text says; all null and empty when it says nothing about a trip", body = TripDraft),
        (status = UNAUTHORIZED, description = "No valid session: sign in", body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "The account's readings of 24 hours or everybody's of this month are used up; `code`: `readings_used`", body = Problem, content_type = "application/problem+json", headers(("Retry-After" = u64, description = "Seconds until it is possible"))),
        (status = SERVICE_UNAVAILABLE, description = "The server reads no texts (`maxDescriptionLength` in `GET /api/server` is null), or the model did not answer or not as asked", body = Problem, content_type = "application/problem+json"),
        WriteProblems,
    ),
)]
pub async fn describe_trip(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    JsonBody(Description { text }): JsonBody<Description>,
) -> Result<Json<TripDraft>, AppError> {
    let text = text.trim();
    let broken = |code| {
        let field = Field::Text;
        AppError::Rules(vec![Violation { field, code }])
    };
    if text.is_empty() {
        return Err(broken(Rule::Required));
    }
    if text.chars().count() > MAX_TEXT_LENGTH {
        return Err(broken(Rule::TooLong));
    }
    let describer = state.describer.as_deref().ok_or(AppError::Unavailable {
        detail: "this server reads no texts: it has no DESCRIBE_API_KEY",
        retry_after: None,
    })?;
    describer.read(&state.db, user.id, text).await.map(Json)
}

pub fn routes() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(describe_trip))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
}
