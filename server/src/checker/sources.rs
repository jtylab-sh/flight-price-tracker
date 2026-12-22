//! A trip's sources: which ones it asks, what it knows for them, and what
//! each one did in its checks.

use std::collections::HashMap;

use sqlx::{SqliteConnection, SqlitePool};

use super::{options, save::DueTrip};
use crate::providers::{Ask, Checked, DatePair, Query, SkipReason, Source, SourceOutcome};

/// What the engine needs to know about a trip besides its search.
pub struct Asked {
    /// The trip's sources in its order; None for the server's default.
    chosen: Option<Vec<Source>>,
    known: Vec<(i64, DatePair)>,
    last_tried: HashMap<Source, i64>,
    last_skipped: HashMap<Source, SkipReason>,
}

impl Asked {
    pub fn ask<'a>(&'a self, query: &'a Query) -> Ask<'a> {
        Ask {
            query,
            chosen: self.chosen.as_deref(),
            known: &self.known,
            last_tried: &self.last_tried,
            last_skipped: &self.last_skipped,
        }
    }
}

pub async fn load(db: &SqlitePool, trip_id: i64) -> Result<Asked, sqlx::Error> {
    let chosen = sqlx::query_scalar!(
        r#"SELECT sources AS "sources?" FROM trips WHERE id = ?1"#,
        trip_id
    )
    .fetch_optional(db)
    .await?
    .flatten();
    // A skip from before the search changed (position cleared) is forgotten.
    let rows = sqlx::query!(
        r#"SELECT source AS "source!: Source", tried_at AS "tried_at?: i64",
            CASE WHEN position IS NOT NULL THEN skipped END AS "skipped?: SkipReason"
        FROM trip_sources WHERE trip_id = ?1"#,
        trip_id,
    )
    .fetch_all(db)
    .await?;
    let mut asked = Asked {
        chosen: chosen.map(|joined| Source::parse_list(&joined)),
        known: options::known(db, trip_id).await?,
        last_tried: HashMap::new(),
        last_skipped: HashMap::new(),
    };
    for row in rows {
        if let Some(at) = row.tried_at {
            asked.last_tried.insert(row.source, at);
        }
        if let Some(reason) = row.skipped {
            asked.last_skipped.insert(row.source, reason);
        }
    }
    Ok(asked)
}

/// Records what each source did in the trip's check, in the transaction
/// that saves the check, unless the trip's search changed meanwhile. A
/// check that asked no source clears the last report.
pub async fn record(
    connection: &mut SqliteConnection,
    trip: &DueTrip,
    checked: &Checked,
    now: i64,
) -> Result<(), sqlx::Error> {
    tried(&mut *connection, trip, checked, now).await?;
    sqlx::query!(
        "UPDATE trip_sources SET position = NULL WHERE trip_id = ?1",
        trip.id
    )
    .execute(&mut *connection)
    .await?;
    for (position, check) in (0_i64..).zip(&checked.report) {
        let held_until = check.hold.map(|hold| hold.until.unix_timestamp());
        sqlx::query!(
            "INSERT INTO trip_sources (trip_id, user_id, source, position, outcome, skipped,
                failure, prices, held_until, left_out, fares_out, fares_back)
            SELECT id, user_id, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12 FROM trips
            WHERE id = ?1 AND search_revision = ?2
            ON CONFLICT (trip_id, source) DO UPDATE SET position = excluded.position,
                outcome = excluded.outcome, skipped = excluded.skipped,
                failure = excluded.failure, prices = excluded.prices,
                held_until = excluded.held_until, left_out = excluded.left_out,
                fares_out = excluded.fares_out, fares_back = excluded.fares_back",
            trip.id,
            trip.search_revision,
            check.source,
            position,
            check.outcome,
            check.skipped,
            check.failure,
            check.prices,
            held_until,
            check.left_out,
            check.fares_out,
            check.fares_back,
        )
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

/// Marks the sources the check asked, even when the trip's search changed
/// meanwhile and its prices are dropped: their calls are spent, so their
/// per-trip interval starts. A new row stays out of the report (no
/// position).
pub async fn tried(
    connection: &mut SqliteConnection,
    trip: &DueTrip,
    checked: &Checked,
    now: i64,
) -> Result<(), sqlx::Error> {
    for &source in &checked.tried {
        let report = checked.report.iter().find(|check| check.source == source);
        let outcome = report.map_or(SourceOutcome::Answered, |check| check.outcome);
        sqlx::query!(
            "INSERT INTO trip_sources (trip_id, user_id, source, outcome, tried_at)
            SELECT id, user_id, ?2, ?3, ?4 FROM trips WHERE id = ?1
            ON CONFLICT (trip_id, source) DO UPDATE SET tried_at = excluded.tried_at",
            trip.id,
            source,
            outcome,
            now,
        )
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}
