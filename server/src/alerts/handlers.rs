use std::time::Instant;

use axum::{Json, extract::State};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use tracing::{info, warn};
use utoipa::ToSchema;

use super::{
    Notifier,
    apprise::SendError,
    message::{self, Message},
    store, urls,
};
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
    /// Whether a new trip starts with alerts for a new lowest price on
    /// (`newLowAlerts` of the trip). Changing it changes no existing trip.
    new_low_alerts: bool,
    /// Whether a new trip starts in the weekly summary (`weeklyDigest` of the
    /// trip). Changing it changes no existing trip.
    weekly_digest: bool,
    /// Each URL as its scheme and a fingerprint of its hash, for example
    /// `ntfy://… #3f9a1c`; nothing of the URL itself.
    masked_urls: Vec<String>,
    /// Set when the latest finished alert or digest could not be delivered, until the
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

/// Changes to the notification settings; what is left out stays as it is.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NotificationChanges {
    /// New notification URLs: they replace the ones set before, and an
    /// empty list removes them. Apprise URLs, for example
    /// `ntfy://ntfy.sh/my-topic`; at most 10. Generic webhooks (`json`,
    /// `xml`, `form`, `apprise` and their `s` forms) are refused.
    #[serde(default)]
    urls: Option<Vec<String>>,
    /// What a new trip starts with: alerts for a new lowest price.
    #[serde(default)]
    new_low_alerts: Option<bool>,
    /// What a new trip starts with: a place in the weekly summary.
    #[serde(default)]
    weekly_digest: Option<bool>,
}

/// What became of a message sent now (a test or the weekly summary), sent to each
/// URL on its own.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TestResult {
    delivered: bool,
    /// Why it did not reach every URL (the last failure).
    #[schema(required = true)]
    error: Option<SendError>,
}

async fn settings(state: &AppState, user_id: i64) -> Result<NotificationSettings, AppError> {
    let urls = store::load_urls(&state.db, user_id).await?;
    let (new_low_alerts, weekly_digest) = store::trip_defaults(&state.db, user_id).await?;
    let failure = store::last_failure(&state.db, user_id).await?;
    Ok(NotificationSettings {
        alerts_available: state.notifier.is_some(),
        urls_set: !urls.is_empty(),
        new_low_alerts,
        weekly_digest,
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
    Ok(Json(settings(&state, user.id).await?))
}

/// Changes the signed-in account's notification settings. New URLs replace
/// the old ones (duplicates dropped) and clear `lastFailure`. They can be
/// set while the server has no Apprise; alerts start once it has one.
#[utoipa::path(
    put,
    path = "/api/me/notifications",
    tag = "notifications",
    security(("session" = [])),
    request_body = NotificationChanges,
    responses(
        (status = OK, description = "The settings as saved, URLs masked", body = NotificationSettings),
        (status = UNAUTHORIZED, description = "No valid session: sign in", body = Problem, content_type = "application/problem+json"),
        WriteProblems,
    ),
)]
pub async fn replace_notifications(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    JsonBody(body): JsonBody<NotificationChanges>,
) -> Result<Json<NotificationSettings>, AppError> {
    if let Some(urls) = &body.urls {
        let urls = urls::check(urls).map_err(AppError::Rules)?;
        store::save_urls(&state.db, user.id, &urls).await?;
        store::clear_failures(&state.db, user.id).await?;
        info!(count = urls.len(), "notification urls saved");
    }
    if body.new_low_alerts.is_some() || body.weekly_digest.is_some() {
        let (new_low, weekly) = (body.new_low_alerts, body.weekly_digest);
        store::save_trip_defaults(&state.db, user.id, new_low, weekly).await?;
        info!(?new_low, ?weekly, "defaults for new trips saved");
    }
    Ok(Json(settings(&state, user.id).await?))
}

/// Sends a test message to the signed-in account's notification URLs, at
/// most one message sent now (a test or the weekly summary) every 30 seconds.
/// Delivered to every URL, it clears `lastFailure`.
#[utoipa::path(
    post,
    path = "/api/me/notifications/test",
    tag = "notifications",
    security(("session" = [])),
    responses(
        (status = OK, description = "Whether Apprise delivered it, and why not", body = TestResult),
        (status = FORBIDDEN, description = "Sent from another site's page (the cross-origin check)", body = Problem, content_type = "application/problem+json"),
        (status = CONFLICT, description = "Nothing to send with; `code`: `alerts_off` (the server has no Apprise) or `no_notification_urls`", body = Problem, content_type = "application/problem+json"),
        (status = TOO_MANY_REQUESTS, description = "A test or the weekly summary was sent less than 30 seconds ago; `code`: `test_sent_recently`", body = Problem, content_type = "application/problem+json", headers(("Retry-After" = u64, description = "Seconds until the next test"))),
        SessionProblems,
    ),
)]
pub async fn send_test(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<TestResult>, AppError> {
    let (notifier, urls) = ready(&state, user.id).await?;
    let text = message::test(user.locale);
    Ok(Json(
        send_now(&state, notifier, user.id, &urls, &text).await?,
    ))
}

/// The notifier and the account's URLs, for a message sent now: `409`
/// without them.
pub async fn ready(state: &AppState, user_id: i64) -> Result<(&Notifier, Vec<String>), AppError> {
    let notifier = state.notifier.as_deref();
    let notifier = notifier.ok_or(AppError::Conflict(Refusal::AlertsOff))?;
    let urls = store::load_urls(&state.db, user_id).await?;
    if urls.is_empty() {
        return Err(AppError::Conflict(Refusal::NoNotificationUrls));
    }
    Ok((notifier, urls))
}

/// Sends `text` now, at most one message every 30 seconds per account.
/// Delivered to every URL, it clears `lastFailure`.
pub async fn send_now(
    state: &AppState,
    notifier: &Notifier,
    user_id: i64,
    urls: &[String],
    text: &Message,
) -> Result<TestResult, AppError> {
    if let Err(retry_after) = notifier.may_test(user_id, Instant::now()) {
        let reason = Refusal::TestSentRecently;
        return Err(AppError::TooSoon {
            reason,
            retry_after,
        });
    }
    // One call per URL, so a URL Apprise cannot use is not skipped quietly.
    let mut error = None;
    for url in urls {
        if let Err(failure) = notifier.apprise.send(url, text).await {
            error = Some(failure);
            if failure == SendError::Unreachable {
                break;
            }
        }
    }
    match error {
        None => {
            store::clear_failures(&state.db, user_id).await?;
            info!(count = urls.len(), "message sent now");
        }
        Some(error) => warn!(error = error.code(), "message sent now not delivered"),
    }
    Ok(TestResult {
        delivered: error.is_none(),
        error,
    })
}
