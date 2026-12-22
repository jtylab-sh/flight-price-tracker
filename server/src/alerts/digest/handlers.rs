use axum::{Json, extract::State};

use super::summary;
use crate::{
    alerts::handlers::{TestResult, ready, send_now},
    auth::current_user::CurrentUser,
    dates,
    error::{AppError, Problem, Refusal, SessionProblems},
    state::AppState,
};

/// Sends the signed-in account's weekly summary now, as it would be at this
/// moment, so it can be seen without waiting. It does not count as the
/// week's summary, and shares the limit of the test message: one of them
/// every 30 seconds. Delivered to every URL, it clears `lastFailure`.
#[utoipa::path(
    post,
    path = "/api/me/notifications/digest",
    tag = "notifications",
    security(("session" = [])),
    responses(
        (status = OK, description = "Whether Apprise delivered it, and why not", body = TestResult),
        (status = FORBIDDEN, description = "Sent from another site's page (the cross-origin check)", body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Nothing to send; `code`: `alerts_off` (the server has no Apprise), `no_notification_urls` or `no_active_trips` (no active trip has the weekly summary on)", body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "A test or the weekly summary was sent less than 30 seconds ago; `code`: `test_sent_recently`", body = Problem, content_type = "application/problem+json", headers(("Retry-After" = u64, description = "Seconds until the next message"))),
        SessionProblems,
    ),
)]
pub async fn send_digest(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<TestResult>, AppError> {
    let (notifier, urls) = ready(&state, user.id).await?;
    let text = summary::digest(&state.db, notifier, user.id, user.locale, dates::now()).await?;
    let text = text.ok_or(AppError::Conflict(Refusal::NoActiveTrips))?;
    Ok(Json(
        send_now(&state, notifier, user.id, &urls, &text).await?,
    ))
}
