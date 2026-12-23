//! Calls per source and UTC day, counted in the database as they are made.
//! A source with a quota gets a call only while its month and today's share
//! of what is left of the month have one; the check and the count are one
//! statement, so concurrent checks and restarts never pass the caps. The
//! texts the model reads (`crate::describe`) are counted here too, under a
//! name that is no source's.

use std::{collections::HashMap, time::Duration};

use sqlx::SqlitePool;
use time::Date;

use super::{Limits, SkipReason, Source};
use crate::dates;

/// Calls made this month and today, per source.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Used {
    pub month: u32,
    pub today: u32,
}

/// Takes one call of `source`'s allowance on `day`, or says which cap is
/// reached. A source without limits always gets it; the call is counted.
pub async fn reserve(
    db: &SqlitePool,
    source: Source,
    limits: Option<Limits>,
    day: Date,
) -> Result<Result<(), SkipReason>, sqlx::Error> {
    let month = dates::month_start(day);
    let Some(limits) = limits else {
        sqlx::query!(
            "INSERT INTO source_usage (source, day, calls) VALUES (?1, ?2, 1)
            ON CONFLICT (source, day) DO UPDATE SET calls = calls + 1",
            source,
            day,
        )
        .execute(db)
        .await?;
        forget_old(db, month).await?;
        return Ok(Ok(()));
    };
    let monthly = i64::from(limits.monthly);
    let days_left = days_left(day);
    // Today's share: what the days before left of the month, spread over
    // the days left, rounded up (as `daily_share`).
    let taken = sqlx::query!(
        "INSERT INTO source_usage (source, day, calls)
        SELECT ?1, ?2, 1
        WHERE (SELECT COALESCE(SUM(calls), 0) FROM source_usage
                WHERE source = ?1 AND day >= ?3 AND day <= ?2) < ?4
            AND (SELECT COALESCE(SUM(calls), 0) FROM source_usage
                WHERE source = ?1 AND day = ?2)
            < (?4 - (SELECT COALESCE(SUM(calls), 0) FROM source_usage
                WHERE source = ?1 AND day >= ?3 AND day < ?2) + ?5 - 1) / ?5
        ON CONFLICT (source, day) DO UPDATE SET calls = calls + 1",
        source,
        day,
        month,
        monthly,
        days_left,
    )
    .execute(db)
    .await?;
    forget_old(db, month).await?;
    if taken.rows_affected() == 1 {
        return Ok(Ok(()));
    }
    let used = used(db, day).await?.remove(&source).unwrap_or_default();
    Ok(Err(if i64::from(used.month) >= monthly {
        SkipReason::MonthlyCap
    } else {
        SkipReason::DailyShare
    }))
}

/// Whether `calls` more calls are within the caps now: they are taken and
/// given back. The checker runs one check at a time, so they are still
/// there when the check makes them.
pub async fn available(
    db: &SqlitePool,
    source: Source,
    limits: Option<Limits>,
    calls: u32,
) -> Result<Result<(), SkipReason>, sqlx::Error> {
    let day = dates::today();
    let mut taken = 0;
    let mut result = Ok(());
    while taken < calls {
        result = reserve(db, source, limits, day).await?;
        if result.is_err() {
            break;
        }
        taken += 1;
    }
    for _ in 0..taken {
        refund(db, source, day).await?;
    }
    Ok(result)
}

/// Counts one text for the model to read on `day` and says how many that
/// makes this month, or None when the month has had `monthly` already. Never
/// given back: a call that failed may have been billed.
pub async fn reserve_reading(
    db: &SqlitePool,
    monthly: u32,
    day: Date,
) -> Result<Option<i64>, sqlx::Error> {
    let month = dates::month_start(day);
    let taken = sqlx::query!(
        "INSERT INTO source_usage (source, day, calls)
        SELECT 'describe', ?1, 1
        WHERE (SELECT COALESCE(SUM(calls), 0) FROM source_usage
            WHERE source = 'describe' AND day >= ?2) < ?3
        ON CONFLICT (source, day) DO UPDATE SET calls = calls + 1",
        day,
        month,
        monthly,
    )
    .execute(db)
    .await?;
    if taken.rows_affected() == 0 {
        return Ok(None);
    }
    forget_old(db, month).await?;
    let readings = sqlx::query_scalar!(
        r#"SELECT SUM(calls) AS "readings!: i64" FROM source_usage
        WHERE source = 'describe' AND day >= ?1"#,
        month,
    )
    .fetch_one(db)
    .await?;
    Ok(Some(readings))
}

/// Gives a call back: the source's answer says it was not billed.
pub async fn refund(db: &SqlitePool, source: Source, day: Date) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE source_usage SET calls = calls - 1
        WHERE source = ?1 AND day = ?2 AND calls > 0",
        source,
        day,
    )
    .execute(db)
    .await?;
    Ok(())
}

/// The calls of `day`'s month and of `day`, per source that made any.
pub async fn used(db: &SqlitePool, day: Date) -> Result<HashMap<Source, Used>, sqlx::Error> {
    let month = dates::month_start(day);
    let rows = sqlx::query!(
        r#"SELECT source AS "source!: Source", SUM(calls) AS "month!: i64",
            SUM(CASE WHEN day = ?2 THEN calls ELSE 0 END) AS "today!: i64"
        FROM source_usage
        WHERE day >= ?1 AND day <= ?2 AND source != 'describe' GROUP BY source"#,
        month,
        day,
    )
    .fetch_all(db)
    .await?;
    let count = |calls: i64| u32::try_from(calls).unwrap_or(u32::MAX);
    Ok(rows
        .into_iter()
        .map(|row| {
            let used = Used {
                month: count(row.month),
                today: count(row.today),
            };
            (row.source, used)
        })
        .collect())
}

/// A day's share of a monthly cap: what the days before left of the month
/// (`used` counts this month and today), spread over the days left,
/// rounded up. So the month's calls last the month, and what a quiet day
/// left goes to the days after it.
pub fn daily_share(monthly: u32, used: Used, day: Date) -> u32 {
    let before = used.month.saturating_sub(used.today);
    let days = u32::try_from(days_left(day)).unwrap_or(1).max(1);
    monthly.saturating_sub(before).div_ceil(days)
}

/// Days from `day` to the end of its month, `day` included.
fn days_left(day: Date) -> i64 {
    let next = dates::next_month(day).unwrap_or(day);
    dates::days_between(day, next).max(1)
}

/// How much longer than its trip interval a source with a quota takes to
/// come back to a trip, so that every trip using it gets its turn within
/// the daily share instead of the first ones checked after midnight taking
/// it all. Zero while the share covers every trip each interval.
pub async fn stretch(
    db: &SqlitePool,
    source: Source,
    (limits, open_jaw): (Limits, bool),
    day: Date,
) -> Result<Duration, sqlx::Error> {
    let used = used(db, day).await?.remove(&source).unwrap_or_default();
    let share = u64::from(daily_share(limits.monthly, used, day));
    let calls = u64::from(trips_using(db, source, open_jaw).await?) * u64::from(limits.per_check);
    if share == 0 || calls == 0 {
        return Ok(Duration::ZERO);
    }
    // Every trip once: `calls` searches, `share` a day.
    let needed = Duration::from_secs((calls * 24 * 3600).div_ceil(share));
    Ok(needed.saturating_sub(limits.trip_interval))
}

/// Trips that may ask `source`: not paused, not over, of a type it prices
/// (`open_jaw`), and with the source in their list or no list (the default).
async fn trips_using(db: &SqlitePool, source: Source, open_jaw: bool) -> Result<u32, sqlx::Error> {
    let name = source.as_str();
    sqlx::query_scalar!(
        r#"SELECT COUNT(*) AS "count!: u32" FROM trips
        WHERE NOT paused AND date(latest_return, -min_stay_days || ' days') >= date('now')
            AND (sources IS NULL OR instr(',' || sources || ',', ',' || ?1 || ',') > 0)
            AND (?2 OR trip_type != 'open_jaw')"#,
        name,
        open_jaw,
    )
    .fetch_one(db)
    .await
}

/// Only this month and the last are ever read.
async fn forget_old(db: &SqlitePool, month: Date) -> Result<(), sqlx::Error> {
    let last_month = dates::add_days(month, -1).map_or(month, dates::month_start);
    sqlx::query!("DELETE FROM source_usage WHERE day < ?1", last_month)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests;
