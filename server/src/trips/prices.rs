//! The prices the checker stored for a user's trips.

use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
};

use sqlx::SqlitePool;
use time::Date;

use super::{
    model::{HistoryPoint, PriceOption},
    option::ReturnTicket,
};
use crate::{
    airlines, dates,
    money::{Currency, Money},
    providers::{CheckFailure, Hold, SkipReason, Source, SourceCheck, SourceOutcome},
};

/// The options of the user's trips that have not left by `today`, cheapest
/// first, one per route and departure day; with `trip_id`, only that trip's.
pub async fn options(
    db: &SqlitePool,
    user_id: i64,
    trip_id: Option<i64>,
    today: Date,
) -> Result<Vec<(i64, PriceOption)>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT trip_id AS "trip_id!", origin AS "origin!", destination AS "destination!",
            departure_date AS "departure_date!: Date", return_date AS "return_date?: Date",
            return_origin AS "return_origin?", return_destination AS "return_destination?",
            price_minor AS "price_minor!", currency AS "currency!: Currency",
            airline AS "airline?", flight_number AS "flight_number?",
            stops_out AS "stops_out?: u8", stops_back AS "stops_back?: u8",
            duration_out_minutes AS "duration_out_minutes?: u32",
            duration_back_minutes AS "duration_back_minutes?: u32",
            source AS "source!: Source", booking_url AS "booking_url?",
            return_price_minor AS "return_price_minor?", return_booking_url AS "return_booking_url?",
            return_airline AS "return_airline?", return_flight_number AS "return_flight_number?",
            observed_at AS "observed_at!"
        FROM trip_options
        WHERE user_id = ?1 AND (?2 IS NULL OR trip_id = ?2) AND departure_date >= ?3
        ORDER BY trip_id, price_minor, departure_date, return_date, origin, destination"#,
        user_id,
        trip_id,
        today,
    )
    .fetch_all(db)
    .await?;
    let options = rows
        .into_iter()
        .map(|row| {
            let name = |code: &Option<String>| code.as_deref().and_then(airlines::name);
            let names = (name(&row.airline), name(&row.return_airline));
            let option = PriceOption {
                origin: row.origin,
                destination: row.destination,
                departure_date: row.departure_date,
                return_date: row.return_date,
                return_origin: row.return_origin,
                return_destination: row.return_destination,
                price: Money {
                    amount: row.price_minor,
                    currency: row.currency,
                },
                airline: row.airline,
                airline_name: names.0.map(str::to_owned),
                flight_number: row.flight_number,
                return_airline: row.return_airline,
                return_airline_name: names.1.map(str::to_owned),
                return_flight_number: row.return_flight_number,
                stops_out: row.stops_out,
                stops_back: row.stops_back,
                duration_out_minutes: row.duration_out_minutes,
                duration_back_minutes: row.duration_back_minutes,
                source: row.source,
                booking_url: row.booking_url,
                return_ticket: ReturnTicket::new(
                    row.return_price_minor,
                    row.currency,
                    row.return_booking_url,
                ),
                observed_at: dates::instant(row.observed_at),
            };
            (row.trip_id, option)
        })
        .collect();
    Ok(best_per_day(options))
}

/// Each source keeps its own option per route and day: the trip shows the
/// cheapest, at the same price the newer observation, then the fresher
/// source's. The same order as the alert's (`alerts::store::record`), so
/// both name the same option.
fn best_per_day(mut options: Vec<(i64, PriceOption)>) -> Vec<(i64, PriceOption)> {
    options.sort_by_key(|(trip_id, option)| {
        let route = (option.origin.clone(), option.destination.clone());
        let dates = (option.departure_date, option.return_date);
        let newer = Reverse(option.observed_at);
        (
            *trip_id,
            option.price.amount,
            newer,
            dates,
            route,
            option.source,
        )
    });
    // Sorted, so the first of each route and day is its best.
    let mut seen = HashSet::new();
    options.retain(|(trip_id, option)| {
        let route = (option.origin.clone(), option.destination.clone());
        seen.insert((*trip_id, route, option.departure_date))
    });
    options
}

/// What each source did in the trip's last check, in the order asked.
pub async fn sources(
    db: &SqlitePool,
    user_id: i64,
    trip_id: i64,
) -> Result<Vec<SourceCheck>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT source AS "source!: Source", outcome AS "outcome!: SourceOutcome",
            skipped AS "skipped?: SkipReason", failure AS "failure?: CheckFailure",
            prices AS "prices!: u32", held_until AS "held_until?: i64",
            left_out AS "left_out!: u32", fares_out AS "fares_out!: u32",
            fares_back AS "fares_back!: u32"
        FROM trip_sources WHERE user_id = ?1 AND trip_id = ?2 AND position IS NOT NULL
        ORDER BY position"#,
        user_id,
        trip_id,
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| SourceCheck {
            source: row.source,
            outcome: row.outcome,
            skipped: row.skipped,
            failure: row.failure,
            hold: row
                .held_until
                .zip(row.failure)
                .map(|(until, reason)| Hold::new(until, reason)),
            prices: row.prices,
            left_out: row.left_out,
            fares_out: row.fares_out,
            fares_back: row.fares_back,
        })
        .collect())
}

/// The cheapest option of each of the user's trips that has not left.
pub async fn best(
    db: &SqlitePool,
    user_id: i64,
    today: Date,
) -> Result<HashMap<i64, PriceOption>, sqlx::Error> {
    let mut best = HashMap::new();
    for (trip_id, option) in options(db, user_id, None, today).await? {
        best.entry(trip_id).or_insert(option);
    }
    Ok(best)
}

/// The trip's best price per check, oldest first. The checker keeps it short.
pub async fn history(
    db: &SqlitePool,
    user_id: i64,
    trip_id: i64,
) -> Result<Vec<HistoryPoint>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT checked_at AS "checked_at!", price_minor AS "price_minor!",
            currency AS "currency!: Currency"
        FROM price_history WHERE user_id = ?1 AND trip_id = ?2 ORDER BY checked_at, id"#,
        user_id,
        trip_id,
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| HistoryPoint {
            checked_at: dates::instant(row.checked_at),
            price: Money {
                amount: row.price_minor,
                currency: row.currency,
            },
        })
        .collect())
}
