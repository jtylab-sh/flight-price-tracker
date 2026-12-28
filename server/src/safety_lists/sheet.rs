//! The airline rows of an official Excel sheet. The file is someone else's
//! and may be hostile: what each part unpacks to is measured before calamine
//! reads any of it (calamine reads the shared strings whole), and the sheet
//! is read cell by cell into columns A to D of a bounded number of rows,
//! never as a grid sized by the cell addresses the file claims. Anything
//! past those bounds is rejected, not skipped.

use std::io::{self, Cursor, Read};

use calamine::{Data, Reader, Xlsx, open_workbook_from_rs};
use zip::ZipArchive;

use super::{Official, validate::Rejection};

/// The official file has 20 parts, the largest 43 KB unpacked (December
/// 2026); these bounds are fifty times that.
const MAX_PARTS: usize = 100;
const MAX_PART_BYTES: u64 = 2 * 1024 * 1024;
const MAX_UNPACKED_BYTES: u64 = 8 * 1024 * 1024;
/// Sheet rows read; Annex A has about 200.
pub const MAX_ROWS: u32 = 2000;
/// Name, certificate, ICAO designator, state.
const COLUMNS: usize = 4;
/// Bytes of one cell's text; the official names are far shorter. A text
/// in the file once can be the text of every cell, a copy each.
const MAX_CELL_BYTES: usize = 2000;
/// Cell text kept in a rejection, in characters.
const SHOWN_CHARS: usize = 40;

/// An airline row of the sheet.
pub struct Row {
    pub name: String,
    pub designator: Option<String>,
    pub state: String,
}

/// The airline rows of the official sheet, under a header whose columns are
/// the expected ones, in order.
pub fn read_sheet(official: &Official, workbook: &[u8]) -> Result<Vec<Row>, Rejection> {
    check_parts(workbook)?;
    let mut xlsx: Xlsx<_> =
        open_workbook_from_rs(Cursor::new(workbook)).map_err(|_| Rejection::NotWorkbook)?;
    if !xlsx.sheet_names().iter().any(|name| name == official.sheet) {
        return Err(Rejection::NoSheet(official.sheet));
    }
    let grid = grid(&mut xlsx, official.sheet)?;
    let icao = official.columns[2];
    let header = grid
        .iter()
        .position(|cells| cells.iter().any(|cell| cell.to_lowercase().contains(icao)))
        .ok_or(Rejection::NoHeader)?;
    for ((column, found), expected) in ('A'..).zip(&grid[header]).zip(official.columns) {
        if !found.to_lowercase().contains(expected) {
            let found = shown(found);
            return Err(Rejection::Column {
                column,
                found,
                expected,
            });
        }
    }
    let mut rows = Vec::new();
    for (number, cells) in (1..).zip(&grid).skip(header + 1) {
        let [name, _, designator, state] = cells.clone();
        if name.is_empty() && designator.is_empty() && state.is_empty() {
            continue;
        }
        if name.is_empty() || state.is_empty() {
            return Err(Rejection::Incomplete(number));
        }
        let designator = match designator.as_str() {
            "" => None,
            unknown if unknown.eq_ignore_ascii_case("unknown") => None,
            code if code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase()) => {
                Some(designator)
            }
            _ => {
                let found = shown(&designator);
                return Err(Rejection::Designator { row: number, found });
            }
        };
        rows.push(Row {
            name,
            designator,
            state,
        });
    }
    if rows.is_empty() {
        return Err(Rejection::Empty);
    }
    Ok(rows)
}

/// Unpacks every part as far as the bounds allow: the sizes a zip declares
/// can lie, so what is counted is what comes out.
fn check_parts(workbook: &[u8]) -> Result<(), Rejection> {
    let mut archive = ZipArchive::new(Cursor::new(workbook)).map_err(|_| Rejection::NotWorkbook)?;
    if archive.len() > MAX_PARTS {
        return Err(Rejection::TooLarge(format!("{} parts", archive.len())));
    }
    let mut total = 0;
    for index in 0..archive.len() {
        let part = archive
            .by_index(index)
            .map_err(|_| Rejection::NotWorkbook)?;
        let name = part.name().map(|name| shown(&name)).unwrap_or_default();
        let mut bounded = part.take(MAX_PART_BYTES + 1);
        let unpacked =
            io::copy(&mut bounded, &mut io::sink()).map_err(|_| Rejection::NotWorkbook)?;
        if unpacked > MAX_PART_BYTES {
            return Err(Rejection::TooLarge(format!("part {name}")));
        }
        total += unpacked;
        if total > MAX_UNPACKED_BYTES {
            return Err(Rejection::TooLarge("the unpacked file".to_owned()));
        }
    }
    Ok(())
}

/// Columns A to D of the sheet's rows, trimmed, as many rows as the last
/// one with text.
fn grid(xlsx: &mut Xlsx<Cursor<&[u8]>>, sheet: &str) -> Result<Vec<[String; COLUMNS]>, Rejection> {
    let mut reader = xlsx
        .worksheet_cells_reader(sheet)
        .map_err(|_| Rejection::NotWorkbook)?;
    let mut grid: Vec<[String; COLUMNS]> = Vec::new();
    while let Some(cell) = reader.next_cell().map_err(|_| Rejection::NotWorkbook)? {
        let text = Data::from(cell.get_value().clone()).to_string();
        if text.len() > MAX_CELL_BYTES {
            let row = cell.get_position().0.saturating_add(1);
            return Err(Rejection::TooLarge(format!("the text of sheet row {row}")));
        }
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let (row, column) = cell.get_position();
        let outside = Rejection::OutsideSheet {
            row: row.saturating_add(1),
            column: column.saturating_add(1),
        };
        let (Ok(row), Ok(column)) = (usize::try_from(row), usize::try_from(column)) else {
            return Err(outside);
        };
        if row >= MAX_ROWS as usize || column >= COLUMNS {
            return Err(outside);
        }
        if grid.len() <= row {
            grid.resize_with(row + 1, Default::default);
        }
        grid[row][column] = text.to_owned();
    }
    Ok(grid)
}

/// Cell text for a rejection, cut short: it goes to the log and the database.
fn shown(text: &str) -> String {
    match text.char_indices().nth(SHOWN_CHARS) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_owned(),
    }
}
