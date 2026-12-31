//! What a server spends at most.

use std::time::Duration;

use axum::http::{StatusCode, header};
use futures_util::future::join_all;
use time::{OffsetDateTime, Time};
use tokio::time::sleep;

use super::*;
use crate::{
    dates,
    testing::{TempDb, away_from_midnight, body_json, scalar},
};

/// Checks that no reading is left and says in how many seconds one is.
async fn used_up(answer: Response) -> u64 {
    assert_eq!(answer.status(), StatusCode::TOO_MANY_REQUESTS);
    let wait = answer.headers()[header::RETRY_AFTER].to_str().unwrap();
    let wait = wait.parse().unwrap();
    assert_eq!(body_json(answer).await["code"], "readings_used");
    wait
}

async fn readings(db: &SqlitePool) -> i64 {
    let sum = "SELECT COALESCE(SUM(calls), 0) FROM source_usage WHERE source = 'describe'";
    scalar(db, sum).await
}

#[tokio::test]
async fn a_person_has_so_many_readings_a_day_and_failed_ones_count() {
    let provider = provider(ResponseTemplate::new(529)).await;
    let (app, db, cookie) = ada(&provider, &["--describe-per-person", "2"]).await;
    for _ in 0..2 {
        let failed = describe(&app, &cookie, MADEIRA).await;
        assert_eq!(failed.status(), StatusCode::SERVICE_UNAVAILABLE);
    }
    let wait = used_up(describe(&app, &cookie, MADEIRA).await).await;
    assert!((86_300..=86_400).contains(&wait), "{wait}");
    assert_eq!(calls(&provider).await, 2);
    // A press that sends nothing takes nothing of the month.
    assert_eq!(readings(&db).await, 2);
    let bob = signed_in(&app, &db, "bob").await;
    let bobs = describe(&app, &bob, MADEIRA).await;
    assert_eq!(bobs.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(calls(&provider).await, 3);
}

#[tokio::test]
async fn everybody_shares_the_month_and_a_restart_does_not_forget_it() {
    away_from_midnight(async || {
        let provider = provider(read(&madeira())).await;
        let two_a_month = ["--describe-per-month", "2"];
        let (app, db, cookie) = ada(&provider, &two_a_month).await;
        let bob = signed_in(&app, &db, "bob").await;
        for person in [&cookie, &bob] {
            let answer = describe(&app, person, MADEIRA).await;
            assert_eq!(answer.status(), StatusCode::OK);
        }
        let restarted = app_on(&db, &settings(&provider.uri(), &two_a_month));
        for app in [app, restarted] {
            let wait = used_up(describe(&app, &cookie, MADEIRA).await).await;
            let now = OffsetDateTime::now_utc();
            let next = dates::next_month(now.date()).unwrap();
            let left = OffsetDateTime::new_utc(next, Time::MIDNIGHT) - now;
            assert!(
                left.whole_seconds().abs_diff(wait.cast_signed()) < 60,
                "{wait}"
            );
        }
        assert_eq!(calls(&provider).await, 2);
    })
    .await;
}

#[tokio::test]
async fn many_at_once_cannot_all_take_the_last_reading() {
    away_from_midnight(async || {
        let provider = provider(read(&madeira())).await;
        let file = TempDb::new("describe-last-reading");
        let db = db::connect(&file.url()).await.unwrap();
        let one_a_month = settings(&provider.uri(), &["--describe-per-month", "1"]);
        let app = app_on(&db, &one_a_month);
        let ada = signed_in(&app, &db, "ada").await;
        let answers = join_all((0..10).map(|_| describe(&app, &ada, MADEIRA))).await;
        let read = answers
            .iter()
            .filter(|answer| answer.status() == StatusCode::OK);
        assert_eq!(read.count(), 1);
        assert_eq!(calls(&provider).await, 1);
        db.close().await;
    })
    .await;
}

#[tokio::test]
async fn a_reading_nobody_waits_for_counts() {
    let slow = read(&madeira()).set_delay(Duration::from_secs(10));
    let provider = provider(slow).await;
    // A file, as on a server: a request cut short may close its connection,
    // and an in-memory database would be gone with it.
    let file = TempDb::new("describe-gone");
    let db = db::connect(&file.url()).await.unwrap();
    let one_a_day = settings(&provider.uri(), &["--describe-per-person", "1"]);
    let app = app_on(&db, &one_a_day);
    let ada = signed_in(&app, &db, "ada").await;
    let asked = async {
        while calls(&provider).await == 0 {
            sleep(Duration::from_millis(5)).await;
        }
    };
    // Dropped halfway, as when the browser's tab is closed.
    tokio::select! {
        biased;
        () = asked => {}
        _ = describe(&app, &ada, MADEIRA) => panic!("nobody answered"),
    }
    assert_eq!(readings(&db).await, 1);
    used_up(describe(&app, &ada, MADEIRA).await).await;
    db.close().await;
}

#[tokio::test]
async fn readings_are_not_counted_as_a_price_sources_calls() {
    let provider = provider(read(&madeira())).await;
    let (app, _, cookie) = ada(&provider, &[]).await;
    let read = describe(&app, &cookie, MADEIRA).await;
    assert_eq!(read.status(), StatusCode::OK);
    let server = send(&app, "GET", "/api/server", &cookie, Value::Null).await;
    assert_eq!(server.status(), StatusCode::OK);
    assert_eq!(body_json(server).await["maxDescriptionLength"], 500);
}
