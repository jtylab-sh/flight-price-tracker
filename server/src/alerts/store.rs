//! Alert and notification URL queries.

use sqlx::{SqliteConnection, SqlitePool};

use super::{AlertKind, apprise::SendError, urls};

/// Records an alert for the trip's cheapest option (at the same price the
/// newer observation, as the trip's screen shows it), inside the transaction
/// that saved the check, in place of the trip's undelivered ones: a later
/// low makes them out of date. Nothing when the trip's owner has no
/// notification URLs: there is nobody to tell, and setting them later must
/// not send a backlog of old lows.
pub async fn record(
    connection: &mut SqliteConnection,
    trip_id: i64,
    kind: AlertKind,
    previous: Option<i64>,
    now: i64,
) -> Result<(), sqlx::Error> {
    drop_pending(&mut *connection, trip_id).await?;
    sqlx::query!(
        "INSERT INTO alerts (trip_id, user_id, kind, price_minor, previous_minor, currency,
            origin, destination, departure_date, return_date, airline, stops_out, stops_back,
            booking_url, created_at, next_attempt_at, passengers)
        SELECT trip_id, user_id, ?2, price_minor, ?3, currency, origin, destination,
            departure_date, return_date, airline, stops_out, stops_back, booking_url, ?4, ?4,
            (SELECT passengers FROM trips WHERE id = ?1)
        FROM trip_options
        WHERE trip_id = ?1 AND EXISTS (
            SELECT 1 FROM users WHERE id = trip_options.user_id AND apprise_urls IS NOT NULL)
        ORDER BY price_minor, observed_at DESC, departure_date, return_date, origin,
            destination, CASE source WHEN 'serpapi' THEN 0 WHEN 'ryanair' THEN 1 ELSE 2 END
        LIMIT 1",
        trip_id,
        kind,
        previous,
        now,
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// Deletes the trip's undelivered alerts, which a newer one replaces. (A new
/// search deletes them too, by a trigger.)
async fn drop_pending(connection: &mut SqliteConnection, trip_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM alerts WHERE trip_id = ?1 AND sent_at IS NULL AND failed_at IS NULL",
        trip_id,
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// When the account's latest finished alert could not be delivered, and
/// why; none when it was delivered or there is none.
pub async fn last_failure(
    db: &SqlitePool,
    user_id: i64,
) -> Result<Option<(i64, SendError)>, sqlx::Error> {
    let latest = sqlx::query!(
        r#"SELECT failed_at, last_error AS "error?: SendError" FROM alerts
        WHERE user_id = ?1 AND (sent_at IS NOT NULL OR failed_at IS NOT NULL)
        ORDER BY COALESCE(sent_at, failed_at) DESC, id DESC LIMIT 1"#,
        user_id,
    )
    .fetch_optional(db)
    .await?;
    Ok(latest.and_then(|row| {
        let failed_at = row.failed_at?;
        Some((failed_at, row.error.unwrap_or(SendError::Failed)))
    }))
}

/// Forgets the account's given up alerts, so Settings stops showing the
/// last one: new URLs or a delivered test make it out of date.
pub async fn clear_failures(db: &SqlitePool, user_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM alerts WHERE user_id = ?1 AND failed_at IS NOT NULL",
        user_id,
    )
    .execute(db)
    .await?;
    Ok(())
}

/// The account's notification URLs; empty when it has none.
pub async fn load_urls(db: &SqlitePool, user_id: i64) -> Result<Vec<String>, sqlx::Error> {
    let stored = sqlx::query_scalar!(
        r#"SELECT apprise_urls AS "urls?" FROM users WHERE id = ?1"#,
        user_id,
    )
    .fetch_optional(db)
    .await?
    .flatten();
    Ok(stored.as_deref().map(urls::split).unwrap_or_default())
}

/// Replaces the account's notification URLs; none removes them.
pub async fn save_urls(db: &SqlitePool, user_id: i64, list: &[String]) -> Result<(), sqlx::Error> {
    let stored = urls::join(list);
    sqlx::query!(
        "UPDATE users SET apprise_urls = ?2 WHERE id = ?1",
        user_id,
        stored,
    )
    .execute(db)
    .await?;
    Ok(())
}
