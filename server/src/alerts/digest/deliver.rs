//! Delivery of recorded digests, round by round as alerts are
//! (`alerts/round.rs`): each URL on its own, retries for a day.

use sqlx::SqlitePool;
use tracing::{error, info, instrument, warn};

use super::store::{self, Pending};
use crate::alerts::{
    Notifier,
    apprise::SendError,
    deliver::BATCH,
    message::Message,
    round::{self, Outcome, Progress},
    urls,
};

/// Sends the digests due at `now` until Apprise refuses a connection.
/// Returns when the next pending one is due, if any.
pub async fn deliver(
    db: &SqlitePool,
    notifier: &Notifier,
    now: i64,
) -> Result<Option<i64>, sqlx::Error> {
    for digest in store::due(db, now, BATCH).await? {
        if deliver_one(db, notifier, &digest, now).await? == Some(SendError::Unreachable) {
            break;
        }
    }
    store::next_attempt(db).await
}

/// Sends the digest to each URL that does not have it yet. Returns the
/// last failure.
#[instrument(skip_all, fields(digest_id = digest.id, user_id = digest.user_id))]
async fn deliver_one(
    db: &SqlitePool,
    notifier: &Notifier,
    digest: &Pending,
    now: i64,
) -> Result<Option<SendError>, sqlx::Error> {
    let urls = digest
        .apprise_urls
        .as_deref()
        .map(urls::split)
        .unwrap_or_default();
    if urls.is_empty() {
        info!("digest dropped, no urls");
        store::drop_pending(db, digest.id, now).await?;
        return Ok(None);
    }
    let text = Message {
        title: digest.title.clone(),
        body: digest.body.clone(),
    };
    let progress = Progress {
        done_urls: &digest.done_urls,
        failed_urls: &digest.failed_urls,
        refused_urls: digest.refused_urls,
    };
    let attempt = round::attempt(notifier, &text, &progress, &urls).await;
    let ending = attempt.ending(now, digest.created_at);
    let error = ending.last_error;
    match ending.outcome {
        Outcome::Sent => info!("digest sent"),
        Outcome::Refused => error!("digest not delivered, apprise refused a url"),
        Outcome::GivenUp => error!(?error, "digest not delivered, given up"),
        Outcome::Retry => warn!(?error, "digest not delivered, retrying"),
    }
    store::finish(db, digest.id, &attempt, &ending).await?;
    Ok(attempt.error)
}
