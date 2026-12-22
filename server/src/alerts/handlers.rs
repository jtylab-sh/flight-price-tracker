use std::time::Instant;

use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use tracing::{info, warn};
use utoipa::ToSchema;

use super::{apprise::SendError, message, store, urls};
use crate::{
    auth::current_user::CurrentUser,
    dates,
    error::{AppError, Problem, Refusal, SessionProblems, WriteProblems},
    http::JsonBody,
    state::AppState,
};

/// Where the account's alerts go. The URLs are secrets: they are only ever
/// shown masked.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NotificationSettings {
    /// Whether this server sends alerts: false without `APPRISE_URL`.
    alerts_available: bool,
    /// Whether the account has notification URLs.
    urls_set: bool,
    /// Each URL as its scheme and a fingerprint of its hash, for example
    /// `ntfy://… #3f9a1c`; nothing of the URL itself.
    masked_urls: Vec<String>,
    /// Set when the latest finished alert could not be delivered, until the
    /// URLs are saved again or a test reaches every one.
    #[schema(required = true)]
    last_failure: Option<LastFailure>,
}

/// An alert that was given up: Apprise refused a URL, or it still failed a
/// day after the new low was found.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LastFailure {
    #[serde(with = "time::serde::rfc3339")]
    at: OffsetDateTime,
    error: SendError,
}

/// New notification URLs: they replace the ones set before, and an empty
/// list removes them.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NotificationUrls {
    /// Apprise URLs, for example `ntfy://ntfy.sh/my-topic`; at most 10.
    /// Generic webhooks (`json`, `xml`, `form`, `apprise` and their `s`
    /// forms) are refused.
    urls: Vec<String>,
}

/// What became of a test message, sent to each URL on its own.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    delivered: bool,
    /// Why it did not reach every URL (the last failure).
    #[schema(required = true)]
    error: Option<SendError>,
}

async fn settings(
    state: &AppState,
    user_id: i64,
    urls: &[String],
) -> Result<NotificationSettings, AppError> {
    let failure = store::last_failure(&state.db, user_id).await?;
    Ok(NotificationSettings {
        alerts_available: state.notifier.is_some(),
        urls_set: !urls.is_empty(),
        masked_urls: urls.iter().map(|url| urls::mask(url)).collect(),
        last_failure: failure.map(|(at, error)| LastFailure {
            at: dates::instant(at),
            error,
        }),
    })
}

/// The signed-in account's notification settings.
#[utoipa::path(
    get,
    path = "/api/me/notifications",
    tag = "notifications",
    security(("session" = [])),
    responses(
        (status = OK, description = "The settings, URLs masked", body = NotificationSettings),
        SessionProblems,
    ),
)]
pub async fn read_notifications(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<NotificationSettings>, AppError> {
    let urls = store::load_urls(&state.db, user.id).await?;
    Ok(Json(settings(&state, user.id, &urls).await?))
}

/// Replaces the signed-in account's notification URLs (duplicates dropped)
/// and clears `lastFailure`. They can be set while the server has no
/// Apprise; alerts start once it has one.
#[utoipa::path(
    put,
    path = "/api/me/notifications",
    tag = "notifications",
    security(("session" = [])),
    request_body = NotificationUrls,
    responses(
        (status = OK, description = "The settings as saved, URLs masked", body = NotificationSettings),
        (status = UNAUTHORIZED, description = "No valid session: sign in", body = Problem, content_type = "application/problem+json"),
        WriteProblems,
    ),
)]
pub async fn replace_notifications(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    JsonBody(body): JsonBody<NotificationUrls>,
) -> Result<Json<NotificationSettings>, AppError> {
    let urls = urls::check(&body.urls).map_err(AppError::Rules)?;
    store::save_urls(&state.db, user.id, &urls).await?;
    store::clear_failures(&state.db, user.id).await?;
    info!(count = urls.len(), "notification urls saved");
    Ok(Json(settings(&state, user.id, &urls).await?))
}

/// Sends a test message to the signed-in account's notification URLs, at
/// most one every 30 seconds. Delivered to every URL, it clears
/// `lastFailure`.
#[utoipa::path(
    post,
    path = "/api/me/notifications/test",
    tag = "notifications",
    security(("session" = [])),
    responses(
        (status = OK, description = "Whether Apprise delivered it, and why not", body = TestResult),
        (status = FORBIDDEN, description = "Sent from another site's page (the cross-origin check)", body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Nothing to send with; `code`: `alerts_off` (the server has no Apprise) or `no_notification_urls`", body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "A test was sent less than 30 seconds ago; `code`: `test_sent_recently`", body = Problem, content_type = "application/problem+json", headers(("Retry-After" = u64, description = "Seconds until the next test"))),
        SessionProblems,
    ),
)]
pub async fn send_test(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<TestResult>, AppError> {
    let notifier = state.notifier.as_deref();
    let notifier = notifier.ok_or(AppError::Conflict(Refusal::AlertsOff))?;
    let urls = store::load_urls(&state.db, user.id).await?;
    if urls.is_empty() {
        return Err(AppError::Conflict(Refusal::NoNotificationUrls));
    }
    if let Err(retry_after) = notifier.may_test(user.id, Instant::now()) {
        let reason = Refusal::TestSentRecently;
        return Err(AppError::TooSoon {
            reason,
            retry_after,
        });
    }
    let text = message::test(user.locale);
    // One call per URL, so a URL Apprise cannot use is not skipped quietly.
    let mut error = None;
    for url in &urls {
        if let Err(failure) = notifier.apprise.send(url, &text).await {
            error = Some(failure);
            if failure == SendError::Unreachable {
                break;
            }
        }
    }
    match error {
        None => {
            store::clear_failures(&state.db, user.id).await?;
            info!(count = urls.len(), "test notification sent");
        }
        Some(error) => warn!(error = error.code(), "test notification not delivered"),
    }
    Ok(Json(TestResult {
        delivered: error.is_none(),
        error,
    }))
}
