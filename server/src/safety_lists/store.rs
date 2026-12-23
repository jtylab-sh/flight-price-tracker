//! The lists as stored, one row per list in `safety_lists`.

use sqlx::SqlitePool;
use time::Date;

use super::{List, Listed, SafetyListId, seed as bundled};
use crate::{dates, db::begin_write, error::BoxError, trips};

/// A list as stored, with how its refreshes went.
#[derive(Debug, Clone, PartialEq)]
pub struct Stored {
    pub id: SafetyListId,
    pub list: List,
    /// The last refresh that was used; None before the first one.
    pub checked_at: Option<i64>,
    /// The last refresh started, whatever became of it.
    pub attempted_at: Option<i64>,
    /// The first refresh that could not be used since then.
    pub failed_at: Option<i64>,
}

/// Stores the bundled copy of every list the database does not have yet,
/// and replaces an older stored one (from an older release) the way a
/// refresh does (`replace`): with the refresh off, this is how a list
/// changes.
pub async fn seed(db: &SqlitePool) -> Result<(), BoxError> {
    let now = dates::now();
    let stored = load(db).await?;
    for id in SafetyListId::ALL {
        let list = bundled::bundled(id.official())?;
        match stored.iter().find(|stored| stored.id == id) {
            Some(stored) if stored.list.date < list.date => {
                replace(db, id, &list, false, now).await?;
            }
            Some(_) => {}
            None => {
                let (key, airlines) = (id.key(), serde_json::to_string(&list.airlines)?);
                sqlx::query!(
                    "INSERT INTO safety_lists
                        (id, list_date, sheet_rows, designated_rows, airlines, changed_at)
                    VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    key,
                    list.date,
                    list.rows,
                    list.designated,
                    airlines,
                    now,
                )
                .execute(db)
                .await?;
            }
        }
    }
    Ok(())
}

/// Every list the server knows, in the order of `SafetyListId::ALL`.
pub async fn load(db: &SqlitePool) -> Result<Vec<Stored>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT id AS "id!", list_date AS "date: Date", sheet_rows AS "rows: u32",
            designated_rows AS "designated: u32", airlines, checked_at, attempted_at,
            failed_at
        FROM safety_lists"#,
    )
    .fetch_all(db)
    .await?;
    let mut lists = Vec::new();
    for id in SafetyListId::ALL {
        let Some(row) = rows.iter().find(|row| row.id == id.key()) else {
            continue;
        };
        let airlines: Vec<Listed> = serde_json::from_str(&row.airlines)
            .map_err(|error| sqlx::Error::Decode(Box::new(error)))?;
        lists.push(Stored {
            id,
            list: List {
                date: row.date,
                rows: row.rows,
                designated: row.designated,
                airlines,
            },
            checked_at: row.checked_at,
            attempted_at: row.attempted_at,
            failed_at: row.failed_at,
        });
    }
    Ok(lists)
}

/// The IATA codes on these lists.
pub fn codes(lists: &[Stored], ids: &[SafetyListId]) -> Vec<String> {
    let on = lists.iter().filter(|stored| ids.contains(&stored.id));
    on.flat_map(|stored| {
        stored
            .list
            .airlines
            .iter()
            .map(|airline| airline.code.clone())
    })
    .collect()
}

/// Replaces a list with one that passed every check (`refreshed`, which
/// records the check) or a newer bundled one, and makes the trips it
/// concerns forget the airlines it adds (`trips::forget_airlines`), in one
/// transaction: how many trips. An airline that leaves the list changes no
/// trip: a cheaper fare on it is a real new low.
pub async fn replace(
    db: &SqlitePool,
    id: SafetyListId,
    list: &List,
    refreshed: bool,
    now: i64,
) -> Result<usize, BoxError> {
    let key = id.key();
    let airlines = serde_json::to_string(&list.airlines)?;
    let mut transaction = begin_write(db).await?;
    let was = sqlx::query_scalar!("SELECT airlines FROM safety_lists WHERE id = ?1", key)
        .fetch_optional(&mut *transaction)
        .await?;
    let was: Vec<Listed> = match was {
        Some(was) => serde_json::from_str(&was)?,
        None => Vec::new(),
    };
    let added: Vec<&str> = list
        .airlines
        .iter()
        .map(|airline| airline.code.as_str())
        .filter(|code| !was.iter().any(|old| old.code == *code))
        .collect();
    sqlx::query!(
        "UPDATE safety_lists SET list_date = ?2, sheet_rows = ?3, designated_rows = ?4,
            changed_at = CASE WHEN airlines = ?5 THEN changed_at ELSE ?6 END, airlines = ?5,
            checked_at = CASE WHEN ?7 THEN ?6 ELSE checked_at END,
            failed_at = CASE WHEN ?7 THEN NULL ELSE failed_at END,
            failure = CASE WHEN ?7 THEN NULL ELSE failure END
        WHERE id = ?1",
        key,
        list.date,
        list.rows,
        list.designated,
        airlines,
        now,
        refreshed,
    )
    .execute(&mut *transaction)
    .await?;
    let mut concerned = Vec::new();
    if !added.is_empty() {
        let added = serde_json::to_string(&added)?;
        // Trips of accounts with the list on, not over (the checker's rule),
        // with an added airline in their history or kept options, out or
        // back, in any case. A history row whose source named no airline
        // has none, and a lowest price whose history points were pruned has
        // none either: for those only the kept options tell.
        concerned = sqlx::query_scalar!(
            r#"SELECT id AS "id!" FROM trips
            WHERE date(latest_return, -min_stay_days || ' days') >= date(?3, 'unixepoch')
                AND user_id IN (SELECT id FROM users
                    WHERE instr(',' || safety_lists || ',', ',' || ?1 || ',') > 0)
                AND (id IN (SELECT trip_id FROM price_history
                        WHERE upper(airline) IN (SELECT value FROM json_each(?2))
                            OR upper(return_airline) IN (SELECT value FROM json_each(?2)))
                    OR id IN (SELECT trip_id FROM trip_options
                        WHERE upper(airline) IN (SELECT value FROM json_each(?2))
                            OR upper(return_airline) IN (SELECT value FROM json_each(?2))))"#,
            key,
            added,
            now,
        )
        .fetch_all(&mut *transaction)
        .await?;
        for trip in &concerned {
            trips::forget_airlines(&mut transaction, *trip, &added, now).await?;
        }
    }
    transaction.commit().await?;
    Ok(concerned.len())
}

/// Records that a refresh starts, before anything is downloaded.
pub async fn attempted(db: &SqlitePool, id: SafetyListId, now: i64) -> Result<(), sqlx::Error> {
    let key = id.key();
    sqlx::query!(
        "UPDATE safety_lists SET attempted_at = ?2 WHERE id = ?1",
        key,
        now
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Records a refresh that could not be used; the list stays as it is.
pub async fn failed(
    db: &SqlitePool,
    id: SafetyListId,
    reason: &str,
    now: i64,
) -> Result<(), sqlx::Error> {
    let key = id.key();
    sqlx::query!(
        "UPDATE safety_lists SET failed_at = COALESCE(failed_at, ?2), failure = ?3 WHERE id = ?1",
        key,
        now,
        reason,
    )
    .execute(db)
    .await?;
    Ok(())
}
