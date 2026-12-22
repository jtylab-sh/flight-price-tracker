//! Restarts of a trip's prices: a new search, or airlines a safety list
//! added.

use sqlx::SqliteConnection;

/// A new search: the revision moves on (a check running meanwhile is not
/// saved), the lowest price and the last check are forgotten, its prices
/// are deleted and what its sources did no longer shows. When each source
/// was last asked stays, so an edit does not restart the interval of a
/// source with a quota: it answers for the new search when its interval
/// allows. `quiet` for a restart its owner did not ask of this trip: a
/// trip that had a price then records no alert for its next first price.
pub async fn start_over(
    connection: &mut SqliteConnection,
    id: i64,
    quiet: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE trips SET search_revision = search_revision + 1, last_checked_at = NULL,
            last_error = NULL, failures = 0, lowest_price = NULL,
            quiet_restart = ?2 AND (quiet_restart OR lowest_price IS NOT NULL)
        WHERE id = ?1",
        id,
        quiet,
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!("DELETE FROM trip_options WHERE trip_id = ?1", id)
        .execute(&mut *connection)
        .await?;
    sqlx::query!("DELETE FROM price_history WHERE trip_id = ?1", id)
        .execute(&mut *connection)
        .await?;
    sqlx::query!(
        "UPDATE trip_sources SET position = NULL WHERE trip_id = ?1",
        id
    )
    .execute(connection)
    .await?;
    Ok(())
}

/// After a safety list adds `airlines` (a JSON array of IATA codes, upper
/// case), a gentler step than `start_over`: no price history is deleted.
/// The trip drops its stored options of those airlines, out or back (a
/// cache the next check rebuilds), and its lowest price becomes the lowest
/// of its history not set by them (a point with no airline counts); with none left it
/// starts quietly, as after `start_over(.., true)`. The revision moves on,
/// so a check under way with the old list is not saved, and an unpaused
/// trip is due at `now`.
pub async fn forget_airlines(
    connection: &mut SqliteConnection,
    id: i64,
    airlines: &str,
    now: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM trip_options WHERE trip_id = ?1
            AND (upper(airline) IN (SELECT value FROM json_each(?2))
                OR upper(return_airline) IN (SELECT value FROM json_each(?2)))",
        id,
        airlines,
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "WITH kept AS (SELECT MIN(price_minor) AS lowest FROM price_history WHERE trip_id = ?1
            AND (airline IS NULL OR upper(airline) NOT IN (SELECT value FROM json_each(?2)))
            AND (return_airline IS NULL
                OR upper(return_airline) NOT IN (SELECT value FROM json_each(?2))))
        UPDATE trips SET search_revision = search_revision + 1,
            next_check_at = CASE WHEN paused THEN next_check_at ELSE MIN(next_check_at, ?3) END,
            lowest_price = (SELECT lowest FROM kept),
            quiet_restart = quiet_restart
                OR ((SELECT lowest FROM kept) IS NULL AND lowest_price IS NOT NULL)
        WHERE id = ?1",
        id,
        airlines,
        now,
    )
    .execute(connection)
    .await?;
    Ok(())
}
