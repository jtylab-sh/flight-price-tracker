//! The checker's queries. They run for every user's trips: the checker is
//! the server's own task, not a request.

use sqlx::{SqliteConnection, SqlitePool};
use time::Date;

use super::{options, sources};
use crate::{
    alerts::{self, AlertKind},
    money::Currency,
    providers::{CheckFailure, Checked, Filters, Query, Weekdays},
    safety_lists, trips,
};

/// History points kept per trip, the newest.
const HISTORY_KEPT: i64 = 1000;

/// A trip to check.
pub struct DueTrip {
    pub id: i64,
    pub user_id: i64,
    pub origins: String,
    pub destinations: String,
    pub earliest_departure: Date,
    pub latest_return: Date,
    pub min_stay_days: u16,
    pub max_stay_days: u16,
    pub currency: Currency,
    pub check_interval_minutes: Option<u32>,
    pub max_stops: Option<u8>,
    pub max_travel_minutes: Option<u32>,
    pub departure_weekdays: u8,
    pub return_weekdays: u8,
    pub passengers: u8,
    /// The owner's blocked airlines, joined by commas.
    pub blocked_airlines: Option<String>,
    /// The airlines on the safety lists the owner turned on, as stored now,
    /// joined by commas.
    pub listed_airlines: Option<String>,
    pub search_revision: i64,
    pub failures: u32,
    pub next_check_at: i64,
}

impl DueTrip {
    /// What to ask the sources: the part of the window not yet past.
    pub fn query(&self, today: Date) -> Query {
        Query {
            origins: trips::airport_codes(&self.origins),
            destinations: trips::airport_codes(&self.destinations),
            earliest_departure: self.earliest_departure.max(today),
            latest_return: self.latest_return,
            min_stay_days: self.min_stay_days,
            max_stay_days: self.max_stay_days,
            currency: self.currency,
            filters: Filters {
                max_stops: self.max_stops,
                max_travel_minutes: self.max_travel_minutes,
                departure_weekdays: Weekdays(self.departure_weekdays),
                return_weekdays: Weekdays(self.return_weekdays),
                blocked_airlines: safety_lists::left_out(
                    &trips::airline_codes(self.blocked_airlines.as_deref()),
                    trips::airline_codes(self.listed_airlines.as_deref()),
                ),
            },
            passengers: self.passengers,
        }
    }
}

/// When and how a check that worked is saved.
pub struct Check {
    /// How many of the cheapest options stay.
    pub keep: u16,
    pub today: Date,
    pub now: i64,
    pub next_check_at: i64,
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

/// The unpaused trip that is due first. A trip that is over is never due:
/// the same rule as `trips::is_over`, in SQL.
pub async fn next_due(db: &SqlitePool) -> Result<Option<DueTrip>, sqlx::Error> {
    sqlx::query_as!(
        DueTrip,
        r#"SELECT t.id AS "id!", t.user_id AS "user_id!", t.origins AS "origins!",
            t.destinations AS "destinations!", t.earliest_departure AS "earliest_departure!: Date",
            t.latest_return AS "latest_return!: Date", t.min_stay_days AS "min_stay_days!: u16",
            t.max_stay_days AS "max_stay_days!: u16", t.currency AS "currency!: Currency",
            t.check_interval_minutes AS "check_interval_minutes?: u32",
            t.max_stops AS "max_stops?: u8", t.max_travel_minutes AS "max_travel_minutes?: u32",
            t.departure_weekdays AS "departure_weekdays!: u8",
            t.return_weekdays AS "return_weekdays!: u8", t.passengers AS "passengers!: u8",
            u.blocked_airlines AS "blocked_airlines?",
            (SELECT group_concat(json_extract(j.value, '$.code'))
                FROM safety_lists s, json_each(s.airlines) j
                WHERE instr(',' || u.safety_lists || ',', ',' || s.id || ',') > 0
            ) AS "listed_airlines?: String",
            t.search_revision AS "search_revision!", t.failures AS "failures!: u32",
            t.next_check_at AS "next_check_at!"
        FROM trips t JOIN users u ON u.id = t.user_id
        WHERE NOT t.paused AND date(t.latest_return, -t.min_stay_days || ' days') >= date('now')
        ORDER BY t.next_check_at, t.id LIMIT 1"#,
    )
    .fetch_optional(db)
    .await
}

/// Merges a check's quotes into the trip's options: the ones returned are
/// updated or added, the ones not returned stay until they are stale, the
/// ones whose departure day has passed are dropped, and the cheapest `keep`
/// remain. Then a history point records the best option, the lowest price
/// follows it, a new lowest price records its alert and what each source
/// did is recorded, all in one transaction: a source with a quota is never
/// marked asked without its prices. None when the trip's search changed or
/// the trip was deleted during the check: the quotes answer a question
/// nobody asks now, and only when each source was asked is kept.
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
        next_check_at,
        alerts: record_alerts,
    } = check;
    let mut transaction = db.begin().await?;
    let before = sqlx::query!(
        r#"UPDATE trips
        SET last_checked_at = ?3, last_error = NULL, failures = 0, next_check_at = ?4
        WHERE id = ?1 AND search_revision = ?2
        RETURNING lowest_price AS "lowest?: i64", quiet_restart AS "quiet!: bool""#,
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
    let alert = alerts::kind(lowest_before, best).filter(|kind| record_alerts && !quiet(kind));
    if let Some(kind) = alert {
        alerts::record(&mut transaction, trip.id, kind, lowest_before, now).await?;
    }
    transaction.commit().await?;
    Ok(Some(Saved {
        lowest_before,
        best,
    }))
}

/// Records a failed check and what each source did. The trip's options
/// stay: they are the last prices known.
pub async fn failure(
    db: &SqlitePool,
    trip: &DueTrip,
    checked: &Checked,
    failure: CheckFailure,
    times: (i64, i64),
) -> Result<(), sqlx::Error> {
    let (now, next_check_at) = times;
    let mut transaction = db.begin().await?;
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

/// One point per check, only the newest kept; the lowest price follows, and
/// a quiet restart is over.
async fn add_history(
    connection: &mut SqliteConnection,
    trip: &DueTrip,
    now: i64,
    best: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO price_history (trip_id, user_id, checked_at, price_minor, currency, airline)
        VALUES (?1, ?2, ?3, ?4, ?5, (SELECT airline FROM trip_options
            WHERE trip_id = ?1 AND price_minor = ?4 ORDER BY airline IS NULL LIMIT 1))",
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
