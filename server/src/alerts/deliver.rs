//! Delivery: the sender goes through the alerts that are due, one Apprise
//! call per URL, and remembers (by hash) which URLs have the alert, so a
//! retry goes only to the ones that failed. Retries wait as long as the
//! alert is old, from a minute up to an hour; a day after it was recorded,
//! an alert still not delivered is given up and shown in Settings. Each URL
//! gets it at least once: an answer lost on the way (a restart, a timeout)
//! repeats that one message.

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use futures_util::future::join_all;
use sqlx::SqlitePool;
use time::Date;
use tracing::{error, info, instrument, warn};

use super::{
    AlertKind, Notifier,
    apprise::SendError,
    message,
    round::{self, Attempt, KEPT_SECS, Outcome, Progress},
    urls,
};
use crate::{auth::Locale, dates, money::Currency};

/// How long an account's alerts go out one after another in a round; the
/// rest wait for the next. A round ends when its slowest account does, so
/// this and one call's timeout are the longest it keeps the others waiting.
/// Short in tests.
const ROUND: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });

/// A pending alert with what its message needs.
struct Pending {
    id: i64,
    trip_id: i64,
    user_id: i64,
    kind: AlertKind,
    price_minor: i64,
    previous_minor: Option<i64>,
    currency: Currency,
    origin: String,
    destination: String,
    departure_date: Date,
    return_date: Option<Date>,
    return_origin: Option<String>,
    return_destination: Option<String>,
    airline: Option<String>,
    return_airline: Option<String>,
    stops_out: Option<u8>,
    stops_back: Option<u8>,
    booking_url: Option<String>,
    return_price_minor: Option<i64>,
    return_booking_url: Option<String>,
    passengers: u8,
    created_at: i64,
    done_urls: String,
    refused_urls: i64,
    last_error: Option<SendError>,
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
            return_origin: self.return_origin.clone(),
            return_destination: self.return_destination.clone(),
            airline: self.airline.clone(),
            return_airline: self.return_airline.clone(),
            stops_out: self.stops_out,
            stops_back: self.stops_back,
            trip_link: notifier.trip_link(self.trip_id),
            booking_url: self.booking_url.clone(),
            return_price: self.return_price_minor,
            return_booking_url: self.return_booking_url.clone(),
            passengers: self.passengers,
        };
        message::alert(self.locale, &alert)
    }
}

/// Sends the alerts that are due, each account's one after another, oldest
/// first, and the accounts side by side. Returns when the next pending one
/// is due, if any.
pub async fn deliver(db: &SqlitePool, notifier: &Notifier) -> Result<Option<i64>, sqlx::Error> {
    let now = dates::now();
    let forget_before = now - KEPT_SECS;
    sqlx::query!(
        "DELETE FROM alerts WHERE sent_at < ?1 OR failed_at < ?1",
        forget_before,
    )
    .execute(db)
    .await?;
    let mut accounts: BTreeMap<i64, Vec<Pending>> = BTreeMap::new();
    for alert in due(db, now).await? {
        accounts.entry(alert.user_id).or_default().push(alert);
    }
    let started = Instant::now();
    let rounds = accounts.into_values().map(|alerts| async move {
        for alert in alerts {
            deliver_one(db, notifier, alert).await?;
            if started.elapsed() > ROUND {
                break;
            }
        }
        Ok(())
    });
    join_all(rounds)
        .await
        .into_iter()
        .collect::<Result<(), sqlx::Error>>()?;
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
        r#"SELECT a.id AS "id!", a.trip_id AS "trip_id!", a.user_id AS "user_id!",
            a.kind AS "kind!: AlertKind", a.price_minor AS "price_minor!",
            a.previous_minor AS "previous_minor?", a.currency AS "currency!: Currency",
            a.origin AS "origin!", a.destination AS "destination!",
            a.departure_date AS "departure_date!: Date", a.return_date AS "return_date?: Date",
            a.return_origin AS "return_origin?", a.return_destination AS "return_destination?",
            a.airline AS "airline?", a.stops_out AS "stops_out?: u8",
            a.stops_back AS "stops_back?: u8", a.booking_url AS "booking_url?",
            a.return_price_minor AS "return_price_minor?", a.return_airline AS "return_airline?",
            a.return_booking_url AS "return_booking_url?",
            a.passengers AS "passengers!: u8", a.created_at AS "created_at!", a.done_urls AS "done_urls!",
            a.refused_urls AS "refused_urls!", a.last_error AS "last_error?: SendError",
            u.locale AS "locale!: Locale",
            u.apprise_urls AS "apprise_urls?", t.name AS "trip_name?",
            t.origins AS "origins!", t.destinations AS "destinations!"
        FROM alerts a JOIN users u ON u.id = a.user_id JOIN trips t ON t.id = a.trip_id
        WHERE a.sent_at IS NULL AND a.failed_at IS NULL AND a.next_attempt_at <= ?1
        ORDER BY a.next_attempt_at, a.id"#,
        now,
    )
    .fetch_all(db)
    .await
}

/// Sends the alert to each URL that does not have it yet.
#[instrument(skip_all, fields(alert_id = alert.id, trip_id = alert.trip_id))]
async fn deliver_one(
    db: &SqlitePool,
    notifier: &Notifier,
    alert: Pending,
) -> Result<(), sqlx::Error> {
    let stored = alert.apprise_urls.as_deref();
    let urls = stored.map(urls::split).unwrap_or_default();
    if urls.is_empty() {
        // The owner removed every URL after the alert was recorded.
        sqlx::query!("DELETE FROM alerts WHERE id = ?1", alert.id)
            .execute(db)
            .await?;
        return Ok(());
    }
    let progress = Progress {
        created_at: alert.created_at,
        done_urls: &alert.done_urls,
        refused_urls: alert.refused_urls,
        last_error: alert.last_error,
    };
    let text = alert.message(notifier);
    let attempt = round::attempt(notifier, &text, &progress, &urls, dates::now()).await;
    finish(db, &alert, &attempt).await
}

/// Saves a round: sent, retried later, or given up.
async fn finish(db: &SqlitePool, alert: &Pending, attempt: &Attempt) -> Result<(), sqlx::Error> {
    let ending = attempt.ending(dates::now(), alert.created_at);
    let (kind, error) = (alert.kind, ending.last_error);
    match ending.outcome {
        Outcome::Sent => info!(?kind, "alert sent"),
        Outcome::Refused => error!(?kind, "alert not delivered, apprise refused a url"),
        Outcome::GivenUp => error!(?kind, ?error, "alert not delivered, given up"),
        Outcome::Retry => warn!(?kind, ?error, "alert not delivered, retrying"),
    }
    sqlx::query!(
        "UPDATE alerts SET attempts = attempts + 1, done_urls = ?2, refused_urls = ?3,
            last_error = ?4, next_attempt_at = ?5, sent_at = ?6, failed_at = ?7
        WHERE id = ?1",
        alert.id,
        attempt.done_urls,
        attempt.refused_urls,
        ending.last_error,
        ending.next_attempt_at,
        ending.sent_at,
        ending.failed_at,
    )
    .execute(db)
    .await?;
    Ok(())
}
