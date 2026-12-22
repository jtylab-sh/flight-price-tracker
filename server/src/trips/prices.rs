//! The prices the checker stored for a user's trips.

use std::collections::HashMap;

use sqlx::SqlitePool;
use time::Date;

use super::model::{HistoryPoint, PriceOption};
use crate::{
    airlines, dates,
    money::{Currency, Money},
};

/// The options of the user's trips that have not left by `today`, cheapest
/// first; with `trip_id`, only that trip's.
pub async fn options(
    db: &SqlitePool,
    user_id: i64,
    trip_id: Option<i64>,
    today: Date,
) -> Result<Vec<(i64, PriceOption)>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT trip_id AS "trip_id!", origin AS "origin!", destination AS "destination!",
            departure_date AS "departure_date!: Date", return_date AS "return_date!: Date",
            price_minor AS "price_minor!", currency AS "currency!: Currency",
            airline AS "airline?", flight_number AS "flight_number?",
            stops_out AS "stops_out?: u8", stops_back AS "stops_back?: u8",
            duration_out_minutes AS "duration_out_minutes?: u32",
            duration_back_minutes AS "duration_back_minutes?: u32",
            source AS "source!", booking_url AS "booking_url?", observed_at AS "observed_at!"
        FROM trip_options
        WHERE user_id = ?1 AND (?2 IS NULL OR trip_id = ?2) AND departure_date >= ?3
        ORDER BY trip_id, price_minor, departure_date, return_date, origin, destination"#,
        user_id,
        trip_id,
        today,
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let airline_name = row.airline.as_deref().and_then(airlines::name);
            let option = PriceOption {
                origin: row.origin,
                destination: row.destination,
                departure_date: row.departure_date,
                return_date: row.return_date,
                price: Money {
                    amount: row.price_minor,
                    currency: row.currency,
                },
                airline: row.airline,
                airline_name: airline_name.map(str::to_owned),
                flight_number: row.flight_number,
                stops_out: row.stops_out,
                stops_back: row.stops_back,
                duration_out_minutes: row.duration_out_minutes,
                duration_back_minutes: row.duration_back_minutes,
                source: row.source,
                booking_url: row.booking_url,
                observed_at: dates::instant(row.observed_at),
            };
            (row.trip_id, option)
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
