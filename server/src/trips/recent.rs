//! What a trip's price history says about its price now: the average of the
//! last weeks, the price a week ago and whether the price now is a hot deal.

use std::collections::HashMap;

use sqlx::SqlitePool;

const DAY_SECS: i64 = 24 * 3600;
/// A hot deal is at least this far under the trip's average, in percent.
/// It becomes a setting of each person later.
const HOT_DEAL_PERCENT: i64 = 25;
/// The average is of the checks of the last so many days.
const AVERAGE_DAYS: i64 = 30;
/// "A week ago", which is also how far back a trip's history must reach
/// before it has an average.
const WEEK_DAYS: i64 = 7;
/// An older price is not "a week ago" any more. Two weeks and a day: a trip
/// checked once a week may have no newer check that is a week old.
const WEEK_AGO_MAX_DAYS: i64 = 15;
/// A price is fresh for so many of the trip's check intervals: one check may
/// fail or come late.
const FRESH_INTERVALS: i64 = 2;

/// A trip's history, summed up. Prices are in minor units of the trip's
/// currency. A new search deletes the history (`restart::start_over`), so
/// it never mixes two searches or two currencies.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RecentPrices {
    /// The prices of the last `AVERAGE_DAYS` added up, and how many.
    sum: i64,
    count: i64,
    /// Seconds since the newest of them.
    age: Option<i64>,
    /// Whether any check is at least `WEEK_DAYS` old.
    reaches_back: bool,
    /// The price of the newest check at least `WEEK_DAYS` and at most
    /// `WEEK_AGO_MAX_DAYS` old.
    pub week_ago: Option<i64>,
}

impl RecentPrices {
    /// The plain mean, rounded to a whole minor unit. None while the history
    /// is shorter than `WEEK_DAYS`, or has no check in the last
    /// `AVERAGE_DAYS`.
    pub fn average(&self) -> Option<i64> {
        (self.reaches_back && self.count > 0).then(|| (self.sum + self.count / 2) / self.count)
    }

    /// Whether the trip has no price from a week ago or before: not the same
    /// as no `week_ago`, which also misses older ones.
    pub fn is_new(&self) -> bool {
        !self.reaches_back
    }

    /// Whether `price` is at least `HOT_DEAL_PERCENT` under the average: the
    /// exact one, compared in whole numbers.
    pub fn is_hot(&self, price: i64) -> bool {
        // Wide enough for any price times any count.
        let [price, sum, count] = [price, self.sum, self.count].map(i128::from);
        let share = i128::from(100 - HOT_DEAL_PERCENT);
        self.average().is_some() && sum > 0 && price * count * 100 <= sum * share
    }

    /// Whether a trip checked every `interval_minutes` found its price
    /// lately, not before many failed checks or a long pause.
    pub fn is_fresh(&self, interval_minutes: u32) -> bool {
        let fresh_for = FRESH_INTERVALS * i64::from(interval_minutes) * 60;
        self.age.is_some_and(|age| age <= fresh_for)
    }
}

/// The recent prices of each of the user's trips at `now`; with `trip_id`,
/// only that trip's.
pub async fn recent(
    db: &SqlitePool,
    user_id: i64,
    trip_id: Option<i64>,
    now: i64,
) -> Result<HashMap<i64, RecentPrices>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT t.id AS "id!", COALESCE(SUM(h.price_minor), 0) AS "sum!: i64",
            COUNT(h.id) AS "count!: i64", MAX(h.checked_at) AS "newest?: i64",
            EXISTS (SELECT 1 FROM price_history o
                WHERE o.trip_id = t.id AND o.checked_at <= ?4) AS "reaches_back!: bool",
            (SELECT w.price_minor FROM price_history w
                WHERE w.trip_id = t.id AND w.checked_at BETWEEN ?5 AND ?4
                ORDER BY w.checked_at DESC, w.id DESC LIMIT 1) AS "week_ago?: i64"
        FROM trips t LEFT JOIN price_history h ON h.trip_id = t.id AND h.checked_at >= ?3
        WHERE t.user_id = ?1 AND (?2 IS NULL OR t.id = ?2)
        GROUP BY t.id"#,
        user_id,
        trip_id,
        now - AVERAGE_DAYS * DAY_SECS,
        now - WEEK_DAYS * DAY_SECS,
        now - WEEK_AGO_MAX_DAYS * DAY_SECS,
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let recent = RecentPrices {
                sum: row.sum,
                count: row.count,
                age: row.newest.map(|newest| now - newest),
                reaches_back: row.reaches_back,
                week_ago: row.week_ago,
            };
            (row.id, recent)
        })
        .collect())
}
