//! Delivery of recorded digests, round by round as alerts are
//! (`alerts/round.rs`): each URL on its own, retries for a day.

use futures_util::future::join_all;
use sqlx::SqlitePool;
use tracing::{error, info, instrument, warn};

use super::store::{self, Pending};
use crate::alerts::{
    Notifier,
    message::Message,
    round::{self, Outcome, Progress},
    urls,
};

/// Sends the digests due at `now`, side by side. Returns when the next
/// pending one is due, if any.
pub async fn deliver(
    db: &SqlitePool,
    notifier: &Notifier,
    now: i64,
) -> Result<Option<i64>, sqlx::Error> {
    let due = store::due(db, now).await?;
    let sends = due
        .iter()
        .map(|digest| deliver_one(db, notifier, digest, now));
    join_all(sends)
        .await
        .into_iter()
        .collect::<Result<(), sqlx::Error>>()?;
    store::next_attempt(db).await
}

/// Sends the digest to each URL that does not have it yet.
#[instrument(skip_all, fields(digest_id = digest.id, user_id = digest.user_id))]
async fn deliver_one(
    db: &SqlitePool,
    notifier: &Notifier,
    digest: &Pending,
    now: i64,
) -> Result<(), sqlx::Error> {
    let urls = digest
        .apprise_urls
        .as_deref()
        .map(urls::split)
        .unwrap_or_default();
    if urls.is_empty() {
        info!("digest dropped, no urls");
        return store::drop_pending(db, digest.id, now).await;
    }
    let text = Message {
        title: digest.title.clone(),
        body: digest.body.clone(),
    };
    let progress = Progress {
        created_at: digest.created_at,
        done_urls: &digest.done_urls,
        refused_urls: digest.refused_urls,
        last_error: digest.last_error,
    };
    let attempt = round::attempt(notifier, &text, &progress, &urls, now).await;
    let ending = attempt.ending(now, digest.created_at);
    let error = ending.last_error;
    match ending.outcome {
        Outcome::Sent => info!("digest sent"),
        Outcome::Refused => error!("digest not delivered, apprise refused a url"),
        Outcome::GivenUp => error!(?error, "digest not delivered, given up"),
        Outcome::Retry => warn!(?error, "digest not delivered, retrying"),
    }
    store::finish(db, digest.id, &attempt, &ending).await
}
