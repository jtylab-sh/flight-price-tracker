//! What an account's digest says: its active trips (not paused, not over)
//! with the weekly summary on, each with its best price now, the best price a week ago from the price
//! history, and its lowest. Only reads what the checker stored.

use sqlx::SqlitePool;

use crate::{
    alerts::{
        Notifier,
        message::{self, Message, TripSummary},
    },
    auth::Locale,
    dates,
    money::Currency,
    trips,
};

const WEEK_SECS: i64 = 7 * 24 * 3600;

struct ActiveTrip {
    id: i64,
    name: Option<String>,
    origins: String,
    destinations: String,
    currency: Currency,
    passengers: u8,
    lowest_price: Option<i64>,
    week_ago: Option<i64>,
}

/// The account's digest at `now`, in its language; none when no active
/// trip has the digest on.
pub async fn digest(
    db: &SqlitePool,
    notifier: &Notifier,
    user_id: i64,
    locale: Locale,
    now: i64,
) -> Result<Option<Message>, sqlx::Error> {
    let today = dates::instant(now).date();
    // Over: the same rule as `trips::is_over`, in SQL. A week ago: the last
    // check at or before it.
    let active = sqlx::query_as!(
        ActiveTrip,
        r#"SELECT t.id AS "id!", t.name AS "name?", t.origins AS "origins!",
            t.destinations AS "destinations!", t.currency AS "currency!: Currency",
            t.passengers AS "passengers!: u8", t.lowest_price AS "lowest_price?",
            (SELECT h.price_minor FROM price_history h
                WHERE h.trip_id = t.id AND h.checked_at <= ?2
                ORDER BY h.checked_at DESC, h.id DESC LIMIT 1) AS "week_ago?: i64"
        FROM trips t
        WHERE t.user_id = ?1 AND t.weekly_digest AND NOT t.paused
            AND date(t.latest_return, -t.min_stay_days || ' days') >= ?3
        ORDER BY t.id"#,
        user_id,
        now - WEEK_SECS,
        today,
    )
    .fetch_all(db)
    .await?;
    if active.is_empty() {
        return Ok(None);
    }
    let mut best = trips::best_prices(db, user_id, today).await?;
    let summaries: Vec<TripSummary> = active
        .into_iter()
        .map(|trip| {
            let (origins, destinations) = (
                trips::airport_codes(&trip.origins),
                trips::airport_codes(&trip.destinations),
            );
            let best = best.remove(&trip.id);
            let two_tickets = best
                .as_ref()
                .is_some_and(|best| best.return_ticket.is_some());
            TripSummary {
                title: message::trip_title(trip.name.as_deref(), &origins, &destinations),
                best: best.map(|option| {
                    (
                        option.price.amount,
                        option.departure_date,
                        option.return_date,
                    )
                }),
                two_tickets,
                week_ago: trip.week_ago,
                lowest: trip.lowest_price,
                currency: trip.currency,
                passengers: trip.passengers,
                trip_link: notifier.trip_link(trip.id),
            }
        })
        .collect();
    Ok(Some(message::digest(locale, &summaries)))
}
