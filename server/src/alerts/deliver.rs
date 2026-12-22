//! Delivery: the checker sends the alerts that are due between checks, one
//! Apprise call per URL, and remembers (by hash) which URLs have the alert,
//! so a retry goes only to the ones that failed, and tries the ones that
//! failed before last. Retries wait as long as
//! the alert is old, from a minute up to an hour; a day after it was
//! recorded, an alert still not delivered is given up and shown in
//! Settings. Each URL gets it at least once: an answer lost on the way (a
//! restart, a timeout) repeats that one message.

use sqlx::SqlitePool;
use time::Date;
use tracing::{error, info, instrument, warn};

use super::{AlertKind, Notifier, apprise::SendError, message, urls};
use crate::{auth::Locale, dates, money::Currency};

const MIN_RETRY_SECS: i64 = 60;
const MAX_RETRY_SECS: i64 = 3600;
/// How long an alert is tried, whatever went wrong.
const MAX_AGE_SECS: i64 = 24 * 3600;
/// Alerts handled per round, so a backlog never holds price checks up long.
const BATCH: i64 = 20;
/// Delivered and given up alerts are kept this long, then deleted.
const KEPT_SECS: i64 = 30 * 24 * 3600;

/// A pending alert with what its message needs.
struct Pending {
    id: i64,
    trip_id: i64,
    kind: AlertKind,
    price_minor: i64,
    previous_minor: Option<i64>,
    currency: Currency,
    origin: String,
    destination: String,
    departure_date: Date,
    return_date: Date,
    airline: Option<String>,
    stops_out: Option<u8>,
    stops_back: Option<u8>,
    booking_url: Option<String>,
    passengers: u8,
    created_at: i64,
    done_urls: String,
    failed_urls: String,
    refused_urls: i64,
    locale: Locale,
    apprise_urls: Option<String>,
    trip_name: Option<String>,
    origins: String,
    destinations: String,
}

impl Pending {
    fn message(&self, notifier: &Notifier) -> message::Message {
        let alert = message::Alert {
            kind: self.kind,
            trip_name: self.trip_name.clone(),
            origins: crate::trips::airport_codes(&self.origins),
            destinations: crate::trips::airport_codes(&self.destinations),
            price: self.price_minor,
            previous: self.previous_minor,
            currency: self.currency,
            origin: self.origin.clone(),
            destination: self.destination.clone(),
            departure_date: self.departure_date,
            return_date: self.return_date,
            airline: self.airline.clone(),
            stops_out: self.stops_out,
            stops_back: self.stops_back,
            trip_link: notifier.trip_link(self.trip_id),
            booking_url: self.booking_url.clone(),
            passengers: self.passengers,
        };
        message::alert(self.locale, &alert)
    }
}

/// Sends the alerts that are due, oldest first, until the Apprise sidecar
/// refuses a connection. Returns when the next pending one is due, if any.
pub async fn deliver(db: &SqlitePool, notifier: &Notifier) -> Result<Option<i64>, sqlx::Error> {
    let now = dates::now();
    let forget_before = now - KEPT_SECS;
    sqlx::query!(
        "DELETE FROM alerts WHERE sent_at < ?1 OR failed_at < ?1",
        forget_before,
    )
    .execute(db)
    .await?;
    for alert in due(db, now).await? {
        let failure = deliver_one(db, notifier, alert).await?;
        if failure == Some(SendError::Unreachable) {
            // Apprise is down: the checks must not wait on it.
            break;
        }
    }
    sqlx::query_scalar!(
        r#"SELECT MIN(next_attempt_at) AS "next?: i64" FROM alerts
        WHERE sent_at IS NULL AND failed_at IS NULL"#,
    )
    .fetch_one(db)
    .await
}

async fn due(db: &SqlitePool, now: i64) -> Result<Vec<Pending>, sqlx::Error> {
    sqlx::query_as!(
        Pending,
        r#"SELECT a.id AS "id!", a.trip_id AS "trip_id!",
            a.kind AS "kind!: AlertKind", a.price_minor AS "price_minor!",
            a.previous_minor AS "previous_minor?", a.currency AS "currency!: Currency",
            a.origin AS "origin!", a.destination AS "destination!",
            a.departure_date AS "departure_date!: Date", a.return_date AS "return_date!: Date",
            a.airline AS "airline?", a.stops_out AS "stops_out?: u8",
            a.stops_back AS "stops_back?: u8", a.booking_url AS "booking_url?",
            a.passengers AS "passengers!: u8", a.created_at AS "created_at!", a.done_urls AS "done_urls!",
            a.failed_urls AS "failed_urls!", a.refused_urls AS "refused_urls!",
            u.locale AS "locale!: Locale",
            u.apprise_urls AS "apprise_urls?", t.name AS "trip_name?",
            t.origins AS "origins!", t.destinations AS "destinations!"
        FROM alerts a JOIN users u ON u.id = a.user_id JOIN trips t ON t.id = a.trip_id
        WHERE a.sent_at IS NULL AND a.failed_at IS NULL AND a.next_attempt_at <= ?1
        ORDER BY a.next_attempt_at, a.id LIMIT ?2"#,
        now,
        BATCH,
    )
    .fetch_all(db)
    .await
}

/// What one round did for an alert.
struct Attempt {
    done_urls: String,
    failed_urls: String,
    refused_urls: i64,
    /// The last failure, unless Apprise refused the URL.
    error: Option<SendError>,
    /// Whether a URL still waits for the alert.
    remaining: bool,
}

/// Sends the alert to each URL that does not have it yet. Returns the last
/// failure.
#[instrument(skip_all, fields(alert_id = alert.id, trip_id = alert.trip_id))]
async fn deliver_one(
    db: &SqlitePool,
    notifier: &Notifier,
    alert: Pending,
) -> Result<Option<SendError>, sqlx::Error> {
    let stored = alert.apprise_urls.as_deref();
    let urls = stored.map(urls::split).unwrap_or_default();
    if urls.is_empty() {
        // The owner removed every URL after the alert was recorded.
        sqlx::query!("DELETE FROM alerts WHERE id = ?1", alert.id)
            .execute(db)
            .await?;
        return Ok(None);
    }
    let attempt = attempt(notifier, &alert, &urls).await;
    finish(db, &alert, &attempt).await?;
    Ok(attempt.error)
}

/// One call per URL still waiting, the ones that failed before last, so a
/// slow one (a mail server that drops packets) does not hold up the others.
/// After an unreachable Apprise, no more calls.
async fn attempt(notifier: &Notifier, alert: &Pending, urls: &[String]) -> Attempt {
    let text = alert.message(notifier);
    let mut done: Vec<String> = alert.done_urls.lines().map(str::to_owned).collect();
    let mut failed: Vec<String> = alert.failed_urls.lines().map(str::to_owned).collect();
    let mut waiting: Vec<(&str, String)> = urls
        .iter()
        .map(|url| (url.as_str(), urls::hash(url)))
        .filter(|(_, hash)| !done.contains(hash))
        .collect();
    waiting.sort_by_key(|(_, hash)| failed.contains(hash));
    let (mut refused_urls, mut error) = (alert.refused_urls, None);
    for (url, hash) in &waiting {
        if error == Some(SendError::Unreachable) {
            break;
        }
        match notifier.apprise.send(url, &text).await {
            Ok(()) => done.push(hash.clone()),
            Err(SendError::Refused) => {
                done.push(hash.clone());
                refused_urls += 1;
            }
            Err(failure) => {
                error = Some(failure);
                if failure == SendError::Failed && !failed.contains(hash) {
                    failed.push(hash.clone());
                }
            }
        }
    }
    failed.retain(|hash| !done.contains(hash));
    let remaining = waiting.iter().any(|(_, hash)| !done.contains(hash));
    Attempt {
        done_urls: done.join("\n"),
        failed_urls: failed.join("\n"),
        refused_urls,
        error,
        remaining,
    }
}

/// Saves a round: sent, retried later, or given up.
async fn finish(db: &SqlitePool, alert: &Pending, attempt: &Attempt) -> Result<(), sqlx::Error> {
    let now = dates::now();
    let age = now - alert.created_at;
    let kind = alert.kind;
    let (mut next_attempt_at, mut sent_at, mut failed_at) = (now, None, None);
    let mut last_error = attempt.error;
    if !attempt.remaining && attempt.refused_urls == 0 {
        info!(?kind, "alert sent");
        sent_at = Some(now);
    } else if !attempt.remaining {
        error!(?kind, "alert not delivered, apprise refused a url");
        (failed_at, last_error) = (Some(now), Some(SendError::Refused));
    } else if age >= MAX_AGE_SECS {
        error!(?kind, error = ?last_error, "alert not delivered, given up");
        failed_at = Some(now);
    } else {
        warn!(?kind, error = ?last_error, "alert not delivered, retrying");
        next_attempt_at = now + age.clamp(MIN_RETRY_SECS, MAX_RETRY_SECS);
    }
    sqlx::query!(
        "UPDATE alerts SET attempts = attempts + 1, done_urls = ?2, refused_urls = ?3,
            last_error = ?4, next_attempt_at = ?5, sent_at = ?6, failed_at = ?7,
            failed_urls = ?8
        WHERE id = ?1",
        alert.id,
        attempt.done_urls,
        attempt.refused_urls,
        last_error,
        next_attempt_at,
        sent_at,
        failed_at,
        attempt.failed_urls,
    )
    .execute(db)
    .await?;
    Ok(())
}
