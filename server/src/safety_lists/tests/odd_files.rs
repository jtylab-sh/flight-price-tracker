//! Files shaped oddly or on purpose: far cells, huge parts, a second table,
//! repeated airlines, blank rows, sudden growth.

use time::macros::date;

use super::{HEADER, ID, database, download, good_rows, package, rejected, sheet_data, workbook};
use crate::safety_lists::{refresh, validate::Rejection};

#[tokio::test]
async fn a_cell_far_outside_the_table_is_rejected_without_a_huge_grid() {
    // About 1.5 KB that a grid from A1 to CV500000 would make gigabytes of.
    let far = r#"<row r="500000"><c r="CV500000" t="inlineStr"><is><t>x</t></is></c></row>"#;
    let file = package("Annex A", &(sheet_data(HEADER, &good_rows()) + far), None);
    let outside = |r: &Rejection| {
        *r == Rejection::OutsideSheet {
            row: 500_000,
            column: 100,
        }
    };
    rejected(download(file), outside).await;
    // A cell in column E of a row of the table is past the bounds too.
    let beside = r#"<row r="9"><c r="E9" t="inlineStr"><is><t>x</t></is></c></row>"#;
    let file = package(
        "Annex A",
        &(sheet_data(HEADER, &good_rows()) + beside),
        None,
    );
    rejected(download(file), |r| {
        matches!(r, Rejection::OutsideSheet { column: 5, .. })
    })
    .await;
}

#[tokio::test]
async fn a_part_that_unpacks_too_large_is_rejected_before_it_is_read() {
    // One shared string of 3 MB zips to a few kilobytes.
    let huge = format!("<sst><si><t>{}</t></si></sst>", "a".repeat(3 * 1024 * 1024));
    let file = package("Annex A", &sheet_data(HEADER, &good_rows()), Some(&huge));
    let too_large = |r: &Rejection| *r == Rejection::TooLarge("part xl/sharedStrings.xml".into());
    rejected(download(file), too_large).await;
}

#[tokio::test]
async fn a_long_text_that_cells_share_is_rejected_at_the_first_cell() {
    // Within the size limits once in the file, but a copy for each cell
    // that points to it would not be.
    let shared = |length: usize| format!("<sst><si><t>{}</t></si></sst>", "a".repeat(length));
    let cells = |rows: std::ops::Range<u32>| -> String {
        rows.map(|row| format!(r#"<row r="{row}"><c r="A{row}" t="s"><v>0</v></c></row>"#))
            .collect()
    };
    let table = sheet_data(HEADER, &good_rows());
    let long = shared(1024 * 1024);
    let file = package("Annex A", &(table.clone() + &cells(10..14)), Some(&long));
    let too_large = |r: &Rejection| *r == Rejection::TooLarge("the text of sheet row 10".into());
    rejected(download(file), too_large).await;
    // Blank text is measured before it is trimmed away.
    let blank = long
        .replace('a', " ")
        .replace("<t>", "<t xml:space=\"preserve\">");
    let file = package("Annex A", &(table.clone() + &cells(10..14)), Some(&blank));
    rejected(download(file), too_large).await;
    // A text as long as an official one may be is read: only its row is wrong.
    let file = package("Annex A", &(table + &cells(10..11)), Some(&shared(2000)));
    rejected(download(file), |r| *r == Rejection::Incomplete(10)).await;
}

#[tokio::test]
async fn a_second_table_under_the_first_is_rejected() {
    let mut rows = good_rows();
    rows.push(["", "", "", ""]);
    rows.push(HEADER);
    rows.push(["SOME AIRLINE", "9", "SAL", "Somewhere"]);
    let file = workbook("Annex A", HEADER, &rows);
    rejected(download(file), |r| {
        matches!(r, Rejection::Designator { row: 11, .. })
    })
    .await;
}

#[tokio::test]
async fn a_row_without_a_name_is_rejected() {
    let mut rows = good_rows();
    rows[1][0] = "";
    let file = workbook("Annex A", HEADER, &rows);
    rejected(download(file), |r| *r == Rejection::Incomplete(5)).await;
}

#[tokio::test]
async fn too_many_new_airlines_at_once_are_rejected() {
    let mut rows = good_rows();
    rows.push(["RYANAIR", "5", "RYR", "Ireland"]);
    rows.push(["LUFTHANSA", "6", "DLH", "Germany"]);
    rows.push(["TAP AIR PORTUGAL", "7", "TAP", "Portugal"]);
    let file = workbook("Annex A", HEADER, &rows);
    let airlines = |r: &Rejection| {
        matches!(
            r,
            Rejection::Size {
                what: "airlines",
                found: 7,
                ..
            }
        )
    };
    rejected(download(file), airlines).await;
}

#[tokio::test]
async fn blank_rows_are_skipped_and_a_repeated_airline_counts_once() {
    let db = database().await;
    let mut rows = good_rows();
    rows.insert(2, ["", "", "", ""]);
    rows.push(["AEROFLOT, AGAIN", "8", "AFL", "Russia"]);
    let file = workbook("Annex A", HEADER, &rows);
    let today = date!(2026 - 12 - 22);
    let (list, _) = refresh::apply(&db, ID, download(file), today, 2000)
        .await
        .unwrap()
        .unwrap();
    let codes: Vec<&str> = list.airlines.iter().map(|a| a.code.as_str()).collect();
    assert_eq!(codes, ["IA", "RA", "SU", "UM"]);
    assert_eq!((list.rows, list.designated), (7, 5));
}
