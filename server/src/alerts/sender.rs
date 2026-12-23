//! The sender: one background task that delivers alerts and weekly
//! summaries, apart from the price checker, so a slow notification URL
//! never holds up a check.

use std::{sync::Arc, time::Duration};

use sqlx::SqlitePool;
use tokio::{sync::watch, task::JoinHandle, time::timeout};
use tracing::{error, info};

use super::{Notifier, Schedule, deliver, digest};
use crate::{
    background::{ERROR_SLEEP, MAX_SLEEP, until},
    dates,
    state::AppState,
};

/// Starts the sender. It stops when `stop` changes; a message cut short is
/// sent again at the next start.
pub fn spawn(
    notifier: Arc<Notifier>,
    state: &AppState,
    mut stop: watch::Receiver<bool>,
) -> JoinHandle<()> {
    let (db, schedule) = (state.db.clone(), Arc::clone(&state.digest));
    tokio::spawn(async move {
        info!("alert sender started");
        let work = async {
            loop {
                let wait = send_due(&db, &notifier, &schedule).await;
                let _ = timeout(wait, notifier.wake.notified()).await;
            }
        };
        tokio::select! {
            _ = stop.changed() => info!("alert sender stopped"),
            () = work => {}
        }
    })
}

/// Sends the alerts and summaries that are due; how long until the next is.
async fn send_due(db: &SqlitePool, notifier: &Notifier, schedule: &Schedule) -> Duration {
    let (alerts, digests) = tokio::join!(
        deliver::deliver(db, notifier),
        digest::run(db, notifier, schedule, dates::now()),
    );
    let alerts = alerts.map_or_else(
        |error| {
            error!(error = %error, "alerts not delivered");
            ERROR_SLEEP
        },
        |next| next.map_or(MAX_SLEEP, until),
    );
    let digests = digests.map_or_else(
        |error| {
            error!(error = %error, "digests not sent");
            ERROR_SLEEP
        },
        until,
    );
    alerts.min(digests)
}
