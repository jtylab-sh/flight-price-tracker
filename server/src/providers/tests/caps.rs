//! What a source with a quota spends, and how a failing source is held.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use sqlx::SqlitePool;
use time::macros::date;

use super::{
    engine,
    sources::{ask, capped},
};
use crate::{
    dates, db,
    providers::{
        CheckFailure, FetchError, Hold, SkipReason, Source, SourceCheck, holds, pacing,
        testing::{Fake, calls},
        usage,
    },
    testing::{TempDb, assert_about, away_from_midnight, holds_to_the_second, run},
};

#[tokio::test]
async fn a_billed_failure_stops_a_capped_source_and_starts_its_interval() {
    away_from_midnight(async || {
        let soon = Some(Duration::ZERO);
        let down = Fake::failing(Source::Serpapi, CheckFailure::SourceError, soon);
        let serpapi = capped(
            Fake {
                requests: 3,
                ..down
            },
            250,
        );
        let serpapi_calls = serpapi.counter();
        let (mut engine, db) = engine(vec![Box::new(serpapi)]).await;

        // A free source retries an error of the source's; this one may have
        // been billed for it, so it stops at once.
        let checked = ask(&mut engine, None, &HashMap::new()).await;
        assert_eq!(checked.failure(), Some(CheckFailure::SourceError));
        assert_eq!(calls(&serpapi_calls), 1);
        let used = usage::used(&db, dates::today()).await.unwrap();
        assert_eq!(used[&Source::Serpapi].today, 1);
        // It was asked, so its interval starts, though it never answered.
        assert_eq!(checked.tried, [Source::Serpapi]);
        let tried = HashMap::from([(Source::Serpapi, dates::now())]);
        let checked = ask(&mut engine, None, &tried).await;
        let interval = SourceCheck::skipped(Source::Serpapi, SkipReason::TripInterval);
        assert_eq!(checked.report, [interval]);
        assert_eq!(calls(&serpapi_calls), 1);

        // After a refusal the source says it did not bill, the other requests
        // go on. Nobody confirmed its word, so each one counts.
        let error = FetchError {
            free: true,
            ..FetchError::new(CheckFailure::BadAnswer, "no flights")
        };
        let free = capped(Fake::refusing(Source::Serpapi, error), 250);
        let free_calls = free.counter();
        let (mut engine, db) = super::engine(vec![Box::new(Fake {
            requests: 3,
            ..free
        })])
        .await;
        let checked = ask(&mut engine, None, &HashMap::new()).await;
        assert_eq!(checked.failure(), Some(CheckFailure::BadAnswer));
        assert_eq!(calls(&free_calls), 3);
        let used = usage::used(&db, dates::today()).await.unwrap();
        assert_eq!(used[&Source::Serpapi].today, 3);
    })
    .await;
}

#[tokio::test]
async fn failed_calls_alone_use_up_a_cap() {
    away_from_midnight(async || {
        let failure = CheckFailure::SourceError;
        let error = FetchError {
            free: true,
            ..FetchError::new(failure, "down")
        };
        let serpapi = capped(Fake::refusing(Source::Serpapi, error), 1);
        let sent = serpapi.counter();
        let (mut engine, _) = engine(vec![Box::new(serpapi)]).await;
        let checked = ask(&mut engine, None, &HashMap::new()).await;
        assert_eq!((checked.failure(), calls(&sent)), (Some(failure), 1));
        let checked = ask(&mut engine, None, &HashMap::new()).await;
        let used_up = SourceCheck::skipped(Source::Serpapi, SkipReason::MonthlyCap);
        assert_eq!((checked.report, calls(&sent)), (vec![used_up], 1));
    })
    .await;
}

#[tokio::test]
async fn a_check_stops_when_its_cap_runs_out_in_the_middle() {
    away_from_midnight(async || {
        let serpapi = Fake {
            requests: 3,
            ..Fake::answering(Source::Serpapi, Vec::new())
        };
        let serpapi = capped(serpapi, 1);
        let sent = serpapi.counter();
        let (mut engine, _) = engine(vec![Box::new(serpapi)]).await;
        ask(&mut engine, None, &HashMap::new()).await;
        assert_eq!(calls(&sent), 1);
    })
    .await;
}

#[tokio::test]
async fn a_capped_source_is_paid_twice_for_answers_we_cannot_read() {
    let bad = CheckFailure::BadAnswer;
    let unreadable = FetchError::new(bad, "unreadable answer");
    let serpapi = Fake {
        requests: 3,
        ..Fake::refusing(Source::Serpapi, unreadable)
    };
    let serpapi = capped(serpapi, 250);
    let sent = serpapi.counter();
    let (mut engine, _) = engine(vec![Box::new(serpapi)]).await;

    // A check stops at the first; the second in a row holds the source.
    let checked = ask(&mut engine, None, &HashMap::new()).await;
    assert_eq!(calls(&sent), 1);
    assert_eq!(checked.report, [SourceCheck::failed(Source::Serpapi, bad)]);
    let checked = ask(&mut engine, None, &HashMap::new()).await;
    assert_eq!(calls(&sent), 2);
    let hold = checked.report[0].hold.unwrap();
    assert_eq!(hold.reason, bad);
    assert_about(hold.until.unix_timestamp() - dates::now(), 24 * 3600);
    let checked = ask(&mut engine, None, &HashMap::new()).await;
    assert_eq!((checked.failure(), calls(&sent)), (Some(bad), 2));
}

#[tokio::test]
async fn a_hold_lasts_as_long_as_asked_to_the_second() {
    let db = db::connect("sqlite::memory:").await.unwrap();
    let (source, limited) = (Source::Serpapi, CheckFailure::RateLimited);
    let exact = holds_to_the_second(async |now| {
        run(&db, "DELETE FROM source_holds").await;
        let hour = Duration::from_secs(3600);
        pacing::hold(&db, source, hour, limited).await.unwrap();
        let hold = holds::current(&db, source).await.unwrap();
        hold == Some(Hold::new(now + 3600, limited))
    });
    assert!(exact.await);
}

#[tokio::test]
async fn the_next_trip_waits_as_long_as_the_source_asked() {
    let wait = Duration::from_secs(1);
    let limited = Fake::failing(Source::Serpapi, CheckFailure::RateLimited, Some(wait));
    let (mut engine, _) = engine(vec![Box::new(capped(limited, 250))]).await;
    ask(&mut engine, None, &HashMap::new()).await;
    let asked = Instant::now();
    let checked = ask(&mut engine, None, &HashMap::new()).await;
    assert_eq!(checked.calls, 1);
    assert!(asked.elapsed() > wait / 2, "{:?}", asked.elapsed());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn caps_hold_under_concurrent_checks_and_restarts() {
    let file = TempDb::new("caps");
    let limits = capped(Fake::answering(Source::Serpapi, Vec::new()), 15).limits;
    // A check that wants 8 calls: how many it gets, and why no more.
    let check = async |db: &SqlitePool, day| {
        for taken in 0..8 {
            if let Err(reason) = usage::reserve(db, Source::Serpapi, limits, day)
                .await
                .unwrap()
            {
                return (taken, Some(reason));
            }
        }
        (8, None)
    };
    // Two servers on one database, a check each at once, every day: the
    // month's 15 calls are one a day over its last 15 days.
    let one = db::connect(&file.url()).await.unwrap();
    let two = db::connect(&file.url()).await.unwrap();
    let last = date!(2027 - 01 - 31);
    for (day, month) in (17..=31).zip(1..) {
        let day = last.replace_day(day).unwrap();
        let (a, b) = tokio::join!(check(&one, day), check(&two, day));
        assert_eq!(a.0 + b.0, 1, "{day}: {a:?} {b:?}");
        let used = usage::used(&one, day).await.unwrap()[&Source::Serpapi];
        assert_eq!((used.month, used.today), (month, 1), "{day}");
    }
    one.close().await;
    two.close().await;
    // After a restart the count is still there.
    let restarted = db::connect(&file.url()).await.unwrap();
    let no_more = (0, Some(SkipReason::DailyShare));
    let yesterday = date!(2027 - 01 - 30);
    assert_eq!(check(&restarted, yesterday).await, no_more);
    let used_up = (0, Some(SkipReason::MonthlyCap));
    assert_eq!(check(&restarted, last).await, used_up);
    restarted.close().await;
}
