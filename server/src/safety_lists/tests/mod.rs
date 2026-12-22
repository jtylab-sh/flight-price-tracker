//! Small Excel files and pages written here, and a database holding a
//! small list to hold them against.

mod lists;
mod odd_files;
mod refreshes;
mod restarts;

use std::io::Write;

use sqlx::SqlitePool;
use time::macros::date;
use zip::{ZipWriter, write::SimpleFileOptions};

use super::{
    List, Listed, SafetyListId, refresh, store,
    validate::{Downloaded, Rejection},
};
use crate::db;

const ID: SafetyListId = SafetyListId::Eu;
const HEADER: [&str; 4] = [
    "Name of the legal entity of the air carrier as indicated on its AOC",
    "Air Operator Certificate ('AOC') Number",
    "ICAO three letter designator",
    "State of the Operator",
];
const PAGE: &str = r#"<a href="/document/download/x_en?filename=air-safety-list.xlsx">
    <div class="ecl-file__title">EU air safety list (Excel)</div></a>
    <ul><li class="meta">General publications</li><li class="meta">11 December 2026</li></ul>"#;

/// The airline rows of a good file: four with a designator, of which the
/// landmarks, one unknown and one for every carrier of a state.
fn good_rows() -> Vec<[&'static str; 4]> {
    vec![
        ["AEROFLOT", "1", "AFL", "Russia"],
        ["IRAQI AIRWAYS ", "1", "IAW", "Iraq"],
        ["NEPAL AIRLINES", "2", "RNA", "Nepal"],
        ["AIR ZIMBABWE (PVT)", "3", "AZW", "Zimbabwe "],
        ["AIR EXPRESS ALGERIA", "4", "Unknown", "Algeria"],
        [
            "All air carriers certified by Afghanistan",
            "",
            "",
            "Afghanistan",
        ],
    ]
}

/// An Excel file with one sheet: a title, the header, then the rows.
fn workbook(sheet: &str, header: [&str; 4], rows: &[[&str; 4]]) -> Vec<u8> {
    package(sheet, &sheet_data(header, rows), None)
}

/// The sheet's XML rows: a title, the header, then the rows.
fn sheet_data(header: [&str; 4], rows: &[[&str; 4]]) -> String {
    let title = ["ANNEX A", "", "", ""];
    let lines = [&[title, ["", "", "", ""], header][..], rows].concat();
    let mut cells = String::new();
    for (number, line) in (1..).zip(&lines) {
        cells += &format!("<row r=\"{number}\">");
        for (column, text) in ['A', 'B', 'C', 'D'].iter().zip(line) {
            cells +=
                &format!("<c r=\"{column}{number}\" t=\"inlineStr\"><is><t>{text}</t></is></c>");
        }
        cells += "</row>";
    }
    cells
}

/// An Excel file with one sheet holding `cells`, and a shared strings part.
fn package(sheet: &str, cells: &str, shared_strings: Option<&str>) -> Vec<u8> {
    let main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let rels = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let package = "http://schemas.openxmlformats.org/package/2006/relationships";
    let files = [
        (
            "_rels/.rels",
            format!(
                "<Relationships xmlns=\"{package}\"><Relationship Id=\"rId1\" \
                Type=\"{rels}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>"
            ),
        ),
        (
            "xl/workbook.xml",
            format!(
                "<workbook xmlns=\"{main}\" xmlns:r=\"{rels}\"><sheets>\
                <sheet name=\"{sheet}\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>"
            ),
        ),
        (
            "xl/_rels/workbook.xml.rels",
            format!(
                "<Relationships xmlns=\"{package}\">\
                <Relationship Id=\"rId1\" Type=\"{rels}/worksheet\" Target=\"worksheets/sheet1.xml\"/>\
                </Relationships>"
            ),
        ),
        (
            "xl/worksheets/sheet1.xml",
            format!("<worksheet xmlns=\"{main}\"><sheetData>{cells}</sheetData></worksheet>"),
        ),
    ];
    let shared = shared_strings.map(|text| ("xl/sharedStrings.xml", text.to_owned()));
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, text) in files.into_iter().chain(shared) {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn download(workbook: Vec<u8>) -> Result<Downloaded, Rejection> {
    Ok(Downloaded {
        page: PAGE.to_owned(),
        workbook,
    })
}

/// A database whose list is a small one, like the good file's but older.
async fn database() -> SqlitePool {
    let db = db::connect("sqlite::memory:").await.unwrap();
    let listed = |code: &str| Listed {
        code: code.to_owned(),
        name: "x".to_owned(),
        state: "y".to_owned(),
    };
    let list = List {
        date: date!(2026 - 12 - 01),
        rows: 6,
        designated: 4,
        airlines: ["IA", "RA", "SU", "UM"].map(listed).to_vec(),
    };
    store::replace(&db, ID, &list, true, 1000).await.unwrap();
    db
}

type Raw = (String, i64, i64, String, i64, Option<i64>);

/// The stored row, as stored, apart from how refreshes failed.
async fn raw(db: &SqlitePool) -> Raw {
    sqlx::query_as(
        "SELECT list_date, sheet_rows, designated_rows, airlines, changed_at, checked_at
        FROM safety_lists WHERE id = 'eu'",
    )
    .fetch_one(db)
    .await
    .unwrap()
}

/// Applies a refresh that must be rejected for `expected`; the stored list
/// stays byte for byte, the failure is recorded.
async fn rejected(downloaded: Result<Downloaded, Rejection>, expected: fn(&Rejection) -> bool) {
    let db = database().await;
    let before = raw(&db).await;
    let today = date!(2026 - 12 - 22);
    let rejection = refresh::apply(&db, ID, downloaded, today, 2000)
        .await
        .unwrap()
        .unwrap_err();
    assert!(expected(&rejection), "{rejection}");
    assert_eq!(raw(&db).await, before);
    let stored = &store::load(&db).await.unwrap()[0];
    assert_eq!(
        (stored.checked_at, stored.failed_at),
        (Some(1000), Some(2000))
    );
}
