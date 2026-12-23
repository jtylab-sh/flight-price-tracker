//! The checker's queries. They run for every user's trips: the checker is
//! the server's own task, not a request.

use sqlx::{SqliteConnection, SqlitePool};
use time::Date;

pub use super::due::{DueTrip, next_due};
use super::{options, schedule, sources};
use crate::{
    alerts::{self, AlertKind},
    db::begin_write,
    providers::{CheckFailure, Checked},
};

/// History points kept per trip, the newest.
const HISTORY_KEPT: i64 = 1000;

/// When and how a check that worked is saved.
pub struct Check {
    /// How many of the cheapest options stay.
    pub keep: u16,
    pub today: Date,
    pub now: i64,
    /// For a trip without an interval of its own.
    pub default_interval_minutes: u32,
    /// Whether a new lowest price records an alert: false without Apprise.
    pub alerts: bool,
}

/// The prices a check leaves, for the log.
#[derive(Debug, PartialEq)]
pub struct Saved {
    /// The lowest price of every check since the search last changed,
    /// before this one.
    pub lowest_before: Option<i64>,
    /// The cheapest option now.
    pub best: Option<i64>,
}

/// Merges a check's quotes into the trip's options: the ones returned are
/// updated or added, the ones not returned stay until they are stale, the
/// ones whose departure day has passed are dropped, and the cheapest `keep`
/// remain. Then a history point records the best option, the lowest price
/// follows it, a new lowest price records its alert and what each source
/// did is recorded, all in one transaction: a source with a quota is never
/// marked asked without its prices. A trip paused during the check keeps its
/// prices, which may have cost a search, but sends no alert. None when the
/// trip's search changed or the trip was deleted during the check: the quotes
/// answer a question nobody asks now, and only when each source was asked is
/// kept.
pub async fn quotes(
    db: &SqlitePool,
    trip: &DueTrip,
    checked: &Checked,
    check: &Check,
) -> Result<Option<Saved>, sqlx::Error> {
    let &Check {
        keep,
        today,
        now,
        default_interval_minutes,
        alerts: record_alerts,
    } = check;
    let mut transaction = begin_write(db).await?;
    let interval = interval(&mut transaction, trip.id, default_interval_minutes).await?;
    let next_check_at = schedule::after_success(now, interval, schedule::random());
    let before = sqlx::query!(
        r#"UPDATE trips
        SET last_checked_at = ?3, last_error = NULL, failures = 0, next_check_at = ?4
        WHERE id = ?1 AND search_revision = ?2
        RETURNING lowest_price AS "lowest?: i64", quiet_restart AS "quiet!: bool",
            paused AS "paused!: bool""#,
        trip.id,
        trip.search_revision,
        now,
        next_check_at,
    )
    .fetch_optional(&mut *transaction)
    .await?;
    let Some(before) = before else {
        // The prices are dropped, but the calls were spent.
        sources::tried(&mut transaction, trip, checked, now).await?;
        transaction.commit().await?;
        return Ok(None);
    };
    for quote in &checked.quotes {
        options::upsert(&mut transaction, trip, quote).await?;
    }
    sources::record(&mut transaction, trip, checked, now).await?;
    let best = options::prune(&mut transaction, trip.id, keep, today, now).await?;
    if let Some(best) = best {
        add_history(&mut transaction, trip, now, best).await?;
    }
    let lowest_before = before.lowest;
    // A restart for a new list of blocked airlines starts without a word.
    let quiet = |kind: &AlertKind| before.quiet && *kind == AlertKind::FirstPrice;
    let alert = alerts::kind(lowest_before, best)
        .filter(|kind| record_alerts && !before.paused && !quiet(kind));
    if let Some(kind) = alert {
        alerts::record(&mut transaction, trip.id, kind, lowest_before, now).await?;
    }
    transaction.commit().await?;
    Ok(Some(Saved {
        lowest_before,
        best,
    }))
}

/// Records a failed check and what each source did; the next try backs off.
/// The trip's options stay: they are the last prices known.
pub async fn failure(
    db: &SqlitePool,
    trip: &DueTrip,
    checked: &Checked,
    failure: CheckFailure,
    now: i64,
    default_interval_minutes: u32,
) -> Result<(), sqlx::Error> {
    let mut transaction = begin_write(db).await?;
    let interval = interval(&mut transaction, trip.id, default_interval_minutes).await?;
    let failures = trip.failures.saturating_add(1);
    let next_check_at = schedule::after_failure(now, failures, interval, schedule::random());
    sources::record(&mut transaction, trip, checked, now).await?;
    sqlx::query!(
        "UPDATE trips SET last_checked_at = ?3, last_error = ?4, failures = failures + 1,
            next_check_at = ?5
        WHERE id = ?1 AND search_revision = ?2",
        trip.id,
        trip.search_revision,
        now,
        failure,
        next_check_at,
    )
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await
}

/// The trip's check interval as it is now, not as it was when the check
/// began: its owner may have changed it meanwhile.
async fn interval(
    connection: &mut SqliteConnection,
    trip_id: i64,
    default_minutes: u32,
) -> Result<u32, sqlx::Error> {
    let own = sqlx::query_scalar!(
        r#"SELECT check_interval_minutes AS "minutes?: u32" FROM trips WHERE id = ?1"#,
        trip_id,
    )
    .fetch_optional(connection)
    .await?;
    Ok(own.flatten().unwrap_or(default_minutes))
}

/// One point per check, only the newest kept; the lowest price follows, and
/// a quiet restart is over.
async fn add_history(
    connection: &mut SqliteConnection,
    trip: &DueTrip,
    now: i64,
    best: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO price_history (trip_id, user_id, checked_at, price_minor, currency, airline,
            return_airline)
        SELECT ?1, ?2, ?3, ?4, ?5, best.airline, best.return_airline
        FROM (SELECT 1) LEFT JOIN (SELECT airline, return_airline FROM trip_options
            WHERE trip_id = ?1 AND price_minor = ?4 ORDER BY airline IS NULL LIMIT 1) best",
        trip.id,
        trip.user_id,
        now,
        best,
        trip.currency,
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "UPDATE trips SET lowest_price = MIN(COALESCE(lowest_price, ?2), ?2),
            quiet_restart = FALSE
        WHERE id = ?1",
        trip.id,
        best,
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "DELETE FROM price_history WHERE trip_id = ?1 AND id NOT IN (
            SELECT id FROM price_history WHERE trip_id = ?1 ORDER BY checked_at DESC, id DESC
            LIMIT ?2)",
        trip.id,
        HISTORY_KEPT,
    )
    .execute(connection)
    .await?;
    Ok(())
}
