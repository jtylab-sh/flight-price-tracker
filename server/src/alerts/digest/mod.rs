//! The weekly summary: at one weekday and hour, the same for every account,
//! a message through the account's notification URLs with the state of its
//! active trips. The checker loop records it when it is due, one row per
//! account and week (so a restart never sends a week's twice), and delivers
//! it like an alert. "Send it now" sends the same message without recording
//! it.

mod deliver;
pub(super) mod handlers;
mod schedule;
mod store;
mod summary;

#[cfg(test)]
mod tests;

use sqlx::SqlitePool;
use tracing::info;

pub use schedule::Schedule;
use schedule::Zone;
pub(super) use store::clear_failures;

use super::{Notifier, round::KEPT_SECS};
use crate::providers::Weekday;

/// The digest's settings.
#[derive(Debug, clap::Args)]
pub struct DigestConfig {
    /// Day of the weekly summary, in the server's time zone.
    #[arg(long, env, value_enum, ignore_case = true, default_value_t = Weekday::Monday)]
    pub digest_weekday: Weekday,

    /// Hour of the weekly summary, 0 to 23, in the server's time zone.
    #[arg(long, env, default_value_t = 8, value_parser = clap::value_parser!(u8).range(0..=23))]
    pub digest_hour: u8,

    /// The server's time zone: a zone name such as `Europe/Rome`, a POSIX
    /// TZ string or the path of a zone file. Unset or empty: UTC. Read when
    /// the server starts, and one that cannot be read stops it; the other
    /// commands do not need it.
    #[arg(long = "tz", env = "TZ")]
    pub time_zone: Option<String>,
}

impl DigestConfig {
    /// When the summary goes out, or why `TZ` cannot be read.
    pub fn schedule(&self) -> Result<Schedule, String> {
        Ok(Schedule {
            weekday: self.digest_weekday,
            hour: self.digest_hour,
            zone: Zone::parse(self.time_zone.as_deref().unwrap_or_default())?,
        })
    }
}

/// Records the digests due at `now` and sends the pending ones. Returns
/// when to come back: the next digest time, or a retry before it.
pub async fn run(
    db: &SqlitePool,
    notifier: &Notifier,
    schedule: &Schedule,
    now: i64,
) -> Result<i64, sqlx::Error> {
    store::forget(db, now - KEPT_SECS).await?;
    if let Some(due_at) = schedule.due(now) {
        record(db, notifier, due_at, now).await?;
    }
    let retry = deliver::deliver(db, notifier, now).await?;
    // Never None in practice: `now` is a real clock reading.
    let next = schedule
        .around(now)
        .map_or(now + KEPT_SECS, |(_, next)| next);
    Ok(retry.map_or(next, |retry| retry.min(next)))
}

/// Records the digest of `due_at` for each account that gets it and has an
/// active trip. One without stays due and is looked at again, so a trip
/// added within the day still gets its digest.
// ponytail: those accounts are read again at every step of the checker for
// a day; remember them in memory if that ever shows.
async fn record(
    db: &SqlitePool,
    notifier: &Notifier,
    due_at: i64,
    now: i64,
) -> Result<(), sqlx::Error> {
    for account in store::due_accounts(db, due_at).await? {
        let text = summary::digest(db, notifier, account.id, account.locale, now).await?;
        if let Some(text) = text {
            store::record(db, account.id, due_at, &text, now).await?;
            info!(user_id = account.id, due_at, "weekly summary recorded");
        }
    }
    Ok(())
}
