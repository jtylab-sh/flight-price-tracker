//! The refresh: one test per check that rejects a file, each showing the
//! stored list stays as it was.

use time::macros::date;

use super::{HEADER, ID, PAGE, database, download, good_rows, rejected, workbook};
use crate::safety_lists::{
    refresh, store,
    validate::{Downloaded, Rejection},
};

#[tokio::test]
async fn a_good_file_replaces_the_list() {
    let db = database().await;
    let file = workbook("Annex A", HEADER, &good_rows());
    let today = date!(2026 - 12 - 22);
    let (list, restarted) = refresh::apply(&db, ID, download(file), today, 2000)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(restarted, 0);
    let codes: Vec<&str> = list.airlines.iter().map(|a| a.code.as_str()).collect();
    assert_eq!(codes, ["IA", "RA", "SU", "UM"]);
    assert_eq!(
        (list.date, list.rows, list.designated),
        (date!(2026 - 12 - 11), 6, 4)
    );
    // Names and states as the list prints them, trimmed.
    assert_eq!(list.airlines[0].name, "IRAQI AIRWAYS");
    assert_eq!(list.airlines[3].state, "Zimbabwe");
    let stored = &store::load(&db).await.unwrap()[0];
    assert_eq!(stored.list, list);
    assert_eq!((stored.checked_at, stored.failed_at), (Some(2000), None));
}

#[tokio::test]
async fn a_failed_download_keeps_the_list() {
    let failed = Err(Rejection::Download("answered 503".to_owned()));
    rejected(failed, |r| matches!(r, Rejection::Download(_))).await;
}

#[tokio::test]
async fn a_file_that_is_not_a_workbook_is_rejected() {
    let html = download(b"<html>moved</html>".to_vec());
    rejected(html, |r| *r == Rejection::NotWorkbook).await;
}

#[tokio::test]
async fn a_missing_sheet_is_rejected() {
    let file = workbook("Annex 1", HEADER, &good_rows());
    rejected(download(file), |r| matches!(r, Rejection::NoSheet(_))).await;
}

#[tokio::test]
async fn a_renamed_or_reordered_header_is_rejected() {
    let renamed = [HEADER[0], HEADER[1], "Designator", HEADER[3]];
    let file = workbook("Annex A", renamed, &good_rows());
    rejected(download(file), |r| *r == Rejection::NoHeader).await;
    let reordered = [HEADER[0], HEADER[2], HEADER[1], HEADER[3]];
    let file = workbook("Annex A", reordered, &good_rows());
    rejected(download(file), |r| {
        matches!(r, Rejection::Column { column: 'B', .. })
    })
    .await;
}

#[tokio::test]
async fn an_empty_sheet_is_rejected() {
    let file = workbook("Annex A", HEADER, &[]);
    rejected(download(file), |r| *r == Rejection::Empty).await;
}

#[tokio::test]
async fn a_row_without_a_state_is_rejected() {
    let mut rows = good_rows();
    rows[4][3] = "";
    let file = workbook("Annex A", HEADER, &rows);
    rejected(download(file), |r| *r == Rejection::Incomplete(8)).await;
}

#[tokio::test]
async fn garbage_designators_are_rejected() {
    for garbage in ["afl", "AF1", "AFLX", "N/A"] {
        let mut rows = good_rows();
        rows[3][2] = garbage;
        let file = workbook("Annex A", HEADER, &rows);
        rejected(download(file), |r| {
            matches!(r, Rejection::Designator { row: 7, .. })
        })
        .await;
    }
}

#[tokio::test]
async fn a_list_shrunk_or_grown_past_the_limit_is_rejected() {
    let file = workbook("Annex A", HEADER, &good_rows()[..3]);
    rejected(download(file), |r| {
        matches!(r, Rejection::Size { found: 3, .. })
    })
    .await;
    let mut rows = good_rows();
    rows.extend([["MORE", "", "Unknown", "Somewhere"]; 4]);
    let file = workbook("Annex A", HEADER, &rows);
    rejected(download(file), |r| {
        matches!(r, Rejection::Size { found: 10, .. })
    })
    .await;
}

#[tokio::test]
async fn a_sudden_change_in_designated_rows_is_rejected() {
    let mut rows = good_rows();
    rows[3][2] = "Unknown";
    rows.push(["TWO", "", "", "Somewhere"]);
    let file = workbook("Annex A", HEADER, &rows);
    rejected(download(file), |r| matches!(r, Rejection::Share { .. })).await;
}

#[tokio::test]
async fn a_missing_landmark_is_rejected() {
    let mut rows = good_rows();
    rows[0][2] = "Unknown";
    let file = workbook("Annex A", HEADER, &rows);
    rejected(download(file), |r| *r == Rejection::Landmark("AFL")).await;
}

#[tokio::test]
async fn a_date_in_the_future_or_older_than_the_stored_one_is_rejected() {
    let dated = |date| {
        Ok(Downloaded {
            page: PAGE.replace("11 December 2026", date),
            workbook: workbook("Annex A", HEADER, &good_rows()),
        })
    };
    let future = dated("30 December 2026");
    rejected(future, |r| matches!(r, Rejection::FutureDate(_))).await;
    let older = dated("30 November 2026");
    rejected(older, |r| matches!(r, Rejection::OlderDate { .. })).await;
    rejected(dated("soon"), |r| *r == Rejection::NoDate).await;
}
