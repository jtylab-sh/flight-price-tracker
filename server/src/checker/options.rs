//! A trip's options: merged check by check, because sources are sparse.
//! A date missing from one answer is often back in the next. Each source
//! keeps its own option per route and day; reads show the cheapest.

use sqlx::{SqliteConnection, SqlitePool};
use time::Date;

use super::save::DueTrip;
use crate::providers::{DatePair, Quote};

/// Saves the quote as its source's option for its route and departure day.
/// Sources answer with the cheapest itinerary per day, so an option the
/// source gave for that day with another way back is gone: it is replaced.
pub async fn upsert(
    connection: &mut SqliteConnection,
    trip: &DueTrip,
    quote: &Quote,
) -> Result<(), sqlx::Error> {
    let (return_origin, return_destination) = quote.way_back().unzip();
    let ticket = quote.return_ticket.as_ref();
    let return_price = ticket.map(|ticket| ticket.price);
    let return_booking_url = ticket.and_then(|ticket| ticket.booking_url.as_deref());
    sqlx::query!(
        "INSERT INTO trip_options (trip_id, user_id, origin, destination, departure_date,
            return_date, price_minor, currency, airline, flight_number, stops_out, stops_back,
            duration_out_minutes, duration_back_minutes, source, booking_url, observed_at,
            expires_at, return_origin, return_destination, return_price_minor,
            return_booking_url, return_airline, return_flight_number)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18,
            ?19, ?20, ?21, ?22, ?23, ?24)
        ON CONFLICT (trip_id, origin, destination, departure_date, source) DO UPDATE SET
            return_date = excluded.return_date, return_origin = excluded.return_origin,
            return_destination = excluded.return_destination,
            return_price_minor = excluded.return_price_minor,
            return_booking_url = excluded.return_booking_url,
            return_airline = excluded.return_airline,
            return_flight_number = excluded.return_flight_number,
            price_minor = excluded.price_minor, currency = excluded.currency,
            airline = excluded.airline, flight_number = excluded.flight_number,
            stops_out = excluded.stops_out, stops_back = excluded.stops_back,
            duration_out_minutes = excluded.duration_out_minutes,
            duration_back_minutes = excluded.duration_back_minutes,
            booking_url = excluded.booking_url, observed_at = excluded.observed_at,
            expires_at = excluded.expires_at",
        trip.id,
        trip.user_id,
        quote.origin,
        quote.destination,
        quote.departure_date,
        quote.return_date,
        quote.price,
        quote.currency,
        quote.airline,
        quote.flight_number,
        quote.stops_out,
        quote.stops_back,
        quote.duration_out_minutes,
        quote.duration_back_minutes,
        quote.source,
        quote.booking_url,
        quote.observed_at,
        quote.expires_at,
        return_origin,
        return_destination,
        return_price,
        return_booking_url,
        quote.return_airline,
        quote.return_flight_number,
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Drops options that are stale or have left, keeps the cheapest `keep`
/// routes and days (with every source's option for them), and returns the
/// best price left.
pub async fn prune(
    connection: &mut SqliteConnection,
    trip_id: i64,
    keep: u16,
    today: Date,
    now: i64,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query!(
        "DELETE FROM trip_options
        WHERE trip_id = ?1 AND (expires_at < ?2 OR departure_date < ?3)",
        trip_id,
        now,
        today,
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "DELETE FROM trip_options WHERE trip_id = ?1
        AND (origin, destination, departure_date) NOT IN (
            SELECT origin, destination, departure_date FROM trip_options
            WHERE trip_id = ?1 GROUP BY origin, destination, departure_date
            ORDER BY MIN(price_minor), departure_date, origin, destination LIMIT ?2)",
        trip_id,
        keep,
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query_scalar!(
        r#"SELECT MIN(price_minor) AS "best?: i64" FROM trip_options WHERE trip_id = ?1"#,
        trip_id,
    )
    .fetch_one(connection)
    .await
}

/// The trip's options by dates, at their lowest price: what a source with a
/// quota spends its calls on.
pub async fn known(db: &SqlitePool, trip_id: i64) -> Result<Vec<(i64, DatePair)>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT MIN(price_minor) AS "price!: i64", departure_date AS "departure!: Date",
            return_date AS "back?: Date"
        FROM trip_options WHERE trip_id = ?1 GROUP BY departure_date, return_date"#,
        trip_id,
    )
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let dates = DatePair {
                departure: row.departure,
                back: row.back,
            };
            (row.price, dates)
        })
        .collect())
}
