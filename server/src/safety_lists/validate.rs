//! The only way into the stored lists: what was downloaded is checked here
//! and becomes a `List`, or a `Rejection` that names the failed check. The
//! official page and file are someone else's and will change shape one day;
//! anything that does not look like the list we know is rejected, never
//! guessed at.

use time::Date;

use super::{
    List, Listed, Official, page,
    sheet::{MAX_ROWS, Row, read_sheet},
};
use crate::airlines;

/// A list may shrink to 70% or grow to 150% of the stored one between two
/// reads; past that the file is misread, not changed. The share of rows
/// with an ICAO designator may move by 20 points.
const SHRINK: (u64, u64) = (7, 10);
const GROWTH: (u64, u64) = (3, 2);
const SHARE_DRIFT: f64 = 0.2;

/// The official page and the Excel file it links, as downloaded.
pub struct Downloaded {
    pub page: String,
    pub workbook: Vec<u8>,
}

/// Why a refresh was not used: the check that failed.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Rejection {
    #[error("download failed: {0}")]
    Download(String),
    #[error("no Excel file linked on the official page")]
    NoLink,
    #[error("no date next to the Excel link")]
    NoDate,
    #[error("the file's date {0} is in the future")]
    FutureDate(Date),
    #[error("the file's date {found} is older than the stored list's {stored}")]
    OlderDate { found: Date, stored: Date },
    #[error("the file is not an Excel workbook")]
    NotWorkbook,
    #[error("{0} unpacks past the size limit")]
    TooLarge(String),
    #[error(
        "a cell at row {row}, column {column} is outside columns A to D and rows 1 to {MAX_ROWS}"
    )]
    OutsideSheet { row: u32, column: u32 },
    #[error("the file could not be read: {0}")]
    Unreadable(String),
    #[error("no sheet named {0:?}")]
    NoSheet(&'static str),
    #[error("no header row with an ICAO column")]
    NoHeader,
    #[error("header column {column} is {found:?}, expected it to name {expected:?}")]
    Column {
        column: char,
        found: String,
        expected: &'static str,
    },
    #[error("no airline rows under the header")]
    Empty,
    #[error("sheet row {0} has no name or no state")]
    Incomplete(u32),
    #[error("sheet row {row} has the designator {found:?}")]
    Designator { row: u32, found: String },
    #[error("{what} went from {stored} to {found}")]
    Size {
        what: &'static str,
        stored: u64,
        found: u64,
    },
    #[error("the share of rows with a designator went from {stored:.2} to {found:.2}")]
    Share { stored: f64, found: f64 },
    #[error("{0} is not on the list")]
    Landmark(&'static str),
}

/// The list in `downloaded`, if it passes every check against the stored
/// one and today's date.
pub fn validate(
    official: &Official,
    downloaded: &Downloaded,
    stored: &List,
    today: Date,
) -> Result<List, Rejection> {
    let rows = read_sheet(official, &downloaded.workbook)?;
    let designated: Vec<&str> = rows
        .iter()
        .filter_map(|row| row.designator.as_deref())
        .collect();
    let (count, with_designator) = (rows.len() as u64, designated.len() as u64);
    within("airline rows", stored.rows.into(), count)?;
    let share = |part: u64, whole: u64| part as f64 / whole.max(1) as f64;
    let (was, now) = (
        share(stored.designated.into(), stored.rows.into()),
        share(with_designator, count),
    );
    if (now - was).abs() > SHARE_DRIFT {
        return Err(Rejection::Share {
            stored: was,
            found: now,
        });
    }
    if let Some(&missing) = official
        .landmarks
        .iter()
        .find(|&&icao| !designated.contains(&icao))
    {
        return Err(Rejection::Landmark(missing));
    }
    let airlines = to_airlines(&rows);
    within(
        "airlines",
        stored.airlines.len() as u64,
        airlines.len() as u64,
    )?;
    let date = page::date(official, &downloaded.page)?;
    if date > today {
        return Err(Rejection::FutureDate(date));
    }
    if date < stored.date {
        return Err(Rejection::OlderDate {
            found: date,
            stored: stored.date,
        });
    }
    Ok(List {
        date,
        rows: u32::try_from(count).unwrap_or(u32::MAX),
        designated: u32::try_from(with_designator).unwrap_or(u32::MAX),
        airlines,
    })
}

fn within(what: &'static str, stored: u64, found: u64) -> Result<(), Rejection> {
    let low = found * SHRINK.1 < stored * SHRINK.0;
    let high = found * GROWTH.1 > stored * GROWTH.0;
    if low || high {
        return Err(Rejection::Size {
            what,
            stored,
            found,
        });
    }
    Ok(())
}

/// Each IATA code whose holder today has a listed designator, sorted, each
/// once: codes from the airline table, so every one is known. A designator
/// whose code went to another airline maps to nothing.
fn to_airlines(rows: &[Row]) -> Vec<Listed> {
    let mut airlines: Vec<Listed> = rows
        .iter()
        .flat_map(|row| {
            let codes = row.designator.as_deref().map(airlines::codes_of);
            codes.into_iter().flatten().map(|code| Listed {
                code: code.to_owned(),
                name: row.name.clone(),
                state: row.state.clone(),
            })
        })
        .collect();
    airlines.sort_by(|a, b| a.code.cmp(&b.code));
    airlines.dedup_by(|a, b| a.code == b.code);
    airlines
}
