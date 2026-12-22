//! The bundled lists, seeding, the refresh schedule, the page's link and
//! what an account leaves out.

use std::time::Duration;

use time::macros::date;

use super::{ID, PAGE};
use crate::{
    db,
    safety_lists::{
        List, SafetyListId,
        page::{date as page_date, excel_link},
        refresh, seed, store,
        validate::Rejection,
    },
};

#[test]
fn the_excel_link_must_stay_on_the_official_site() {
    let official = ID.official();
    let (link, _) = excel_link(official, PAGE).unwrap();
    assert_eq!(
        link.as_str(),
        "https://transport.ec.europa.eu/document/download/x_en?filename=air-safety-list.xlsx"
    );
    let elsewhere = PAGE.replace("/document", "https://example.com/document");
    assert_eq!(excel_link(official, &elsewhere), Err(Rejection::NoLink));
    assert_eq!(
        excel_link(official, "<p>no file</p>"),
        Err(Rejection::NoLink)
    );
}

#[test]
fn the_date_is_the_one_beside_the_linked_file() {
    let official = ID.official();
    // A mention of an .xlsx file before the link changes nothing.
    let mentioned = format!("<p>The list.xlsx is below. 1 March 2020</p>{PAGE}");
    assert_eq!(page_date(official, &mentioned), Ok(date!(2026 - 12 - 11)));
    // With two files, the first is used, with its own date.
    let second = PAGE
        .replace("air-safety-list", "older-list")
        .replace("11 December 2026", "2 May 2025");
    let (link, _) = excel_link(official, &format!("{PAGE}{second}")).unwrap();
    assert!(link.as_str().ends_with("air-safety-list.xlsx"));
    assert_eq!(
        page_date(official, &format!("{PAGE}{second}")),
        Ok(date!(2026 - 12 - 11))
    );
    assert_eq!(
        page_date(official, &format!("{second}{PAGE}")),
        Ok(date!(2025 - 05 - 02))
    );
}

#[tokio::test]
async fn the_bundled_list_is_seeded_once_and_replaced_only_by_a_newer_one() {
    let db = db::connect("sqlite::memory:").await.unwrap();
    let bundled = seed::bundled(ID.official()).unwrap();
    let stored = &store::load(&db).await.unwrap()[0];
    assert_eq!((&stored.list, stored.checked_at), (&bundled, None));
    // A newer list stays when the server starts again.
    let newer = List {
        date: date!(2099 - 01 - 01),
        ..bundled.clone()
    };
    store::replace(&db, ID, &newer, true, 1000).await.unwrap();
    store::seed(&db).await.unwrap();
    assert_eq!(store::load(&db).await.unwrap()[0].list, newer);
    // An older one is replaced by a newer release's copy.
    let older = List {
        date: date!(2020 - 01 - 01),
        ..bundled.clone()
    };
    store::replace(&db, ID, &older, true, 1000).await.unwrap();
    store::seed(&db).await.unwrap();
    assert_eq!(store::load(&db).await.unwrap()[0].list, bundled);
}

#[test]
fn the_bundled_list_is_sound() {
    let list = seed::bundled(ID.official()).unwrap();
    assert!(list.airlines.len() > 10 && list.designated <= list.rows);
    assert!(
        list.airlines
            .windows(2)
            .all(|pair| pair[0].code < pair[1].code)
    );
    let codes: Vec<&str> = list.airlines.iter().map(|a| a.code.as_str()).collect();
    for code in &codes {
        assert!(crate::airlines::name(code).is_some(), "{code}");
    }
    // The landmarks' codes; Ryanair and Lufthansa are not banned.
    for code in ["SU", "IA", "RA"] {
        assert!(codes.contains(&code), "{code}");
    }
    assert!(!codes.contains(&"FR") && !codes.contains(&"LH"));
}

#[test]
fn the_refresh_waits_for_the_list_refreshed_longest_ago() {
    let db_list = seed::bundled(ID.official()).unwrap();
    let stored = |checked_at| store::Stored {
        id: ID,
        list: db_list.clone(),
        checked_at,
        attempted_at: None,
        failed_at: None,
    };
    let week = Duration::from_secs(7 * 86_400);
    let due = |lists: &[store::Stored]| refresh::due_in(lists, week, 100_000);
    assert_eq!(due(&[stored(None)]), Duration::ZERO);
    assert_eq!(due(&[stored(Some(100_000))]), week);
    let checked_long_ago = stored(Some(100_000 - 8 * 86_400));
    assert_eq!(
        due(&[stored(Some(100_000)), checked_long_ago]),
        Duration::ZERO
    );
    // A refresh started but never finished (it may have ended the process)
    // waits out the interval too.
    let attempted = store::Stored {
        attempted_at: Some(100_000),
        ..stored(None)
    };
    assert_eq!(due(&[attempted]), week);
}

#[test]
fn an_account_leaves_out_its_own_airlines_and_its_lists() {
    let stored = vec![store::Stored {
        id: ID,
        list: seed::bundled(ID.official()).unwrap(),
        checked_at: None,
        attempted_at: None,
        failed_at: None,
    }];
    let listed = store::codes(&stored, &[ID]);
    assert!(listed.contains(&"SU".to_owned()));
    assert!(store::codes(&stored, &[]).is_empty());
    let own = ["FR".to_owned(), "SU".to_owned()];
    let left_out = crate::safety_lists::left_out(&own, listed.clone());
    assert_eq!(left_out.len(), listed.len() + 1);
    assert!(left_out.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(crate::safety_lists::stored(Some("eu,moon")), [ID]);
    assert_eq!(crate::safety_lists::joined(&[]), None);
    assert_eq!(
        crate::safety_lists::joined(&SafetyListId::ALL).as_deref(),
        Some("eu")
    );
}
