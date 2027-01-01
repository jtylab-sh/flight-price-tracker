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

/// A trip's history, summed up. Prices are in minor units of the trip's
/// currency. A new search deletes the history (`restart::start_over`), so
/// it never mixes two searches or two currencies.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RecentPrices {
    /// The prices of the last `AVERAGE_DAYS` added up, and how many.
    sum: i64,
    count: i64,
    /// The price of the newest check at least `WEEK_DAYS` old.
    pub week_ago: Option<i64>,
}

impl RecentPrices {
    /// The plain mean, rounded to a whole minor unit. None while the history
    /// is shorter than `WEEK_DAYS`, or has no check in the last
    /// `AVERAGE_DAYS`.
    pub fn average(&self) -> Option<i64> {
        self.week_ago?;
        (self.count > 0).then(|| (self.sum + self.count / 2) / self.count)
    }

    /// Whether `price` is at least `HOT_DEAL_PERCENT` under the average: the
    /// exact one, compared in whole numbers.
    pub fn is_hot(&self, price: i64) -> bool {
        // Wide enough for any price times any count.
        let [price, sum, count] = [price, self.sum, self.count].map(i128::from);
        let share = i128::from(100 - HOT_DEAL_PERCENT);
        self.average().is_some() && sum > 0 && price * count * 100 <= sum * share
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
            COUNT(h.id) AS "count!: i64",
            (SELECT w.price_minor FROM price_history w
                WHERE w.trip_id = t.id AND w.checked_at <= ?4
                ORDER BY w.checked_at DESC, w.id DESC LIMIT 1) AS "week_ago?: i64"
        FROM trips t LEFT JOIN price_history h ON h.trip_id = t.id AND h.checked_at >= ?3
        WHERE t.user_id = ?1 AND (?2 IS NULL OR t.id = ?2)
        GROUP BY t.id"#,
        user_id,
        trip_id,
        now - AVERAGE_DAYS * DAY_SECS,
        now - WEEK_DAYS * DAY_SECS,
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let recent = RecentPrices {
                sum: row.sum,
                count: row.count,
                week_ago: row.week_ago,
            };
            (row.id, recent)
        })
        .collect())
}
