//! The price checker: one background task that checks due trips one at a
//! time, so a trip is never checked twice at once and each price source
//! sees one caller. Its schedule lives in the database (`next_check_at`), so it
//! picks up where it left off after a restart.

mod due;
mod options;
mod save;
mod schedule;
mod sources;

#[cfg(test)]
mod tests;

use std::{any::Any, panic::AssertUnwindSafe, sync::Arc, time::Duration};

use futures_util::FutureExt;
use sqlx::SqlitePool;
use tokio::{sync::watch, task::JoinHandle, time::sleep};
use tracing::{error, info, instrument, warn};

use crate::{
    alerts::{self, Notifier, Schedule},
    dates,
    providers::{CheckFailure, Checked, Engine, Query, Source},
    state::AppState,
    trips::TripSettings,
};
use save::{Check, DueTrip};

/// The longest nap: a changed clock is noticed within the hour.
const MAX_SLEEP: Duration = Duration::from_secs(3600);
/// The pause after a database error.
const ERROR_SLEEP: Duration = Duration::from_secs(60);

pub struct Checker {
    engine: Engine,
    db: SqlitePool,
    settings: Arc<TripSettings>,
    /// Delivers alerts between checks; none without Apprise.
    notifier: Option<Arc<Notifier>>,
    digest: Arc<Schedule>,
}

/// Starts the checker. It stops when `stop` changes; a check cut short is
/// not saved and runs again at the next start.
pub fn spawn(engine: Engine, state: &AppState, mut stop: watch::Receiver<bool>) -> JoinHandle<()> {
    let mut checker = Checker::new(engine, state);
    let wake = Arc::clone(&state.checker);
    tokio::spawn(async move {
        let sources = Source::join(&checker.engine.sources());
        info!(sources = %sources, "price checker started");
        loop {
            let wait = tokio::select! {
                _ = stop.changed() => break,
                wait = checker.step() => wait,
            };
            tokio::select! {
                _ = stop.changed() => break,
                () = wake.notified() => {}
                () = sleep(wait) => {}
            }
        }
        info!("price checker stopped");
    })
}

impl Checker {
    pub fn new(engine: Engine, state: &AppState) -> Self {
        Self {
            engine,
            db: state.db.clone(),
            settings: Arc::clone(&state.trips),
            notifier: state.notifier.clone(),
            digest: Arc::clone(&state.digest),
        }
    }

    /// Delivers the alerts and digests that are due, then checks the trip
    /// that is due first, if it is due. Returns how long to wait before the
    /// next step; a request that makes a trip due sooner wakes the checker
    /// early.
    pub async fn step(&mut self) -> Duration {
        let next_alert = self.deliver_alerts().await;
        let next_digest = self.send_digests().await;
        self.check_due().await.min(next_alert).min(next_digest)
    }

    /// Records the weekly summarys when they are due and sends them; how long
    /// until the next is due.
    async fn send_digests(&self) -> Duration {
        let Some(notifier) = &self.notifier else {
            return MAX_SLEEP;
        };
        match alerts::send_digests(&self.db, notifier, &self.digest, dates::now()).await {
            Ok(next) => until(next),
            Err(error) => {
                error!(error = %error, "digests not sent");
                ERROR_SLEEP
            }
        }
    }

    /// Sends due alerts; how long until the next one is due.
    async fn deliver_alerts(&self) -> Duration {
        let Some(notifier) = &self.notifier else {
            return MAX_SLEEP;
        };
        match alerts::deliver(&self.db, notifier).await {
            Ok(Some(next)) => until(next),
            Ok(None) => MAX_SLEEP,
            Err(error) => {
                error!(error = %error, "alerts not delivered");
                ERROR_SLEEP
            }
        }
    }

    async fn check_due(&mut self) -> Duration {
        let due = match save::next_due(&self.db).await {
            Ok(Some(trip)) => trip,
            Ok(None) => return MAX_SLEEP,
            Err(error) => {
                error!(error = %error, "price checker cannot read trips");
                return ERROR_SLEEP;
            }
        };
        if due.next_check_at > dates::now() {
            return until(due.next_check_at);
        }
        // A bug in a check must not stop the checker: the trip is marked
        // failed and backs off like any failure, and the rest carry on.
        match AssertUnwindSafe(self.check(&due)).catch_unwind().await {
            Ok(Ok(())) => Duration::ZERO,
            Ok(Err(error)) => {
                error!(error = %error, "price check not saved");
                ERROR_SLEEP
            }
            Err(panic) => {
                let panic = panic_message(&*panic);
                error!(
                    trip_id = due.id,
                    user_id = due.user_id,
                    panic,
                    "price check panicked"
                );
                let nothing = Checked::default();
                if let Err(error) = self.failed(&due, CheckFailure::Internal, &nothing).await {
                    error!(error = %error, "price check not saved");
                }
                ERROR_SLEEP
            }
        }
    }

    #[instrument(skip_all, fields(trip_id = trip.id, user_id = trip.user_id))]
    async fn check(&mut self, trip: &DueTrip) -> Result<(), sqlx::Error> {
        let today = dates::today();
        let checked = match self.ask(trip, &trip.query(today)).await {
            Ok(checked) => checked,
            Err(error) => {
                error!(error = %error, "price check failed");
                let nothing = Checked::default();
                return self.failed(trip, CheckFailure::Internal, &nothing).await;
            }
        };
        if let Some(failure) = checked.failure() {
            warn!(failure = ?failure, "price check failed, no source answered");
            return self.failed(trip, failure, &checked).await;
        }
        let (calls, cached, quotes) = (checked.calls, checked.cached, checked.quotes.len());
        let now = dates::now();
        let check = Check {
            keep: self.settings.cheapest_options,
            today,
            now,
            next_check_at: schedule::after_success(now, self.interval(trip), schedule::random()),
            alerts: self.notifier.is_some(),
        };
        let saved = save::quotes(&self.db, trip, &checked, &check).await?;
        let Some(saved) = saved else {
            info!("trip changed during its check, result dropped");
            return Ok(());
        };
        info!(calls, cached, quotes, best = saved.best, "price check done");
        // Lower than any price found before: recorded as an alert when the
        // owner has notification URLs.
        if let (Some(best), Some(lowest)) = (saved.best, saved.lowest_before)
            && best < lowest
        {
            info!(lowest_before = lowest, best, "new lowest price");
        }
        Ok(())
    }

    /// Asks the trip's sources.
    async fn ask(&mut self, trip: &DueTrip, query: &Query) -> Result<Checked, sqlx::Error> {
        let asked = sources::load(&self.db, trip.id).await?;
        self.engine.check(&asked.ask(query)).await
    }

    /// Records a failed check; the next try backs off.
    async fn failed(
        &self,
        trip: &DueTrip,
        failure: CheckFailure,
        checked: &Checked,
    ) -> Result<(), sqlx::Error> {
        let now = dates::now();
        let failures = trip.failures.saturating_add(1);
        let next = schedule::after_failure(now, failures, self.interval(trip), schedule::random());
        save::failure(&self.db, trip, checked, failure, (now, next)).await
    }

    fn interval(&self, trip: &DueTrip) -> u32 {
        trip.check_interval_minutes
            .unwrap_or(self.settings.default_interval_minutes)
    }
}

/// From now until `at` (Unix seconds), at most `MAX_SLEEP`.
fn until(at: i64) -> Duration {
    let wait = at.saturating_sub(dates::now()).max(0);
    Duration::from_secs(wait.unsigned_abs()).min(MAX_SLEEP)
}

/// The message of a panic, when it has one.
fn panic_message(panic: &(dyn Any + Send)) -> &str {
    panic
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("no message")
}
