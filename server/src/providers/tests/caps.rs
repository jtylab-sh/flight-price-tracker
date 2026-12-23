//! What a source with a quota spends, and how a failing source is held.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use super::{
    engine,
    sources::{ask, capped},
};
use crate::{
    airports, dates, db,
    providers::{
        CheckFailure, Engine, FetchError, SkipReason, Source, SourceCheck,
        testing::{Fake, calls},
        usage,
    },
};

#[tokio::test]
async fn a_billed_failure_stops_a_capped_source_and_starts_its_interval() {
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
}

#[tokio::test]
async fn failed_calls_alone_use_up_a_cap() {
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
    let left = hold.until.unix_timestamp() - dates::now();
    assert_eq!(hold.reason, bad);
    assert!((24 * 3600 - 60..=24 * 3600).contains(&left), "{left}");
    let checked = ask(&mut engine, None, &HashMap::new()).await;
    assert_eq!((checked.failure(), calls(&sent)), (Some(bad), 2));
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
    airports::init().unwrap();
    let path = std::env::temp_dir().join(format!("fpt-caps-{}.db", std::process::id()));
    let url = format!("sqlite://{}", path.display());
    let fake = |key: &str| {
        let fake = Fake {
            requests: 8,
            key: key.to_owned(),
            ..Fake::answering(Source::Serpapi, Vec::new())
        };
        capped(fake, 15)
    };
    let (first, second, restarted) = (fake("first"), fake("second"), fake("restarted"));
    let counters = [first.counter(), second.counter(), restarted.counter()];
    // Two servers on one database: two checks at once, each wanting 8 calls
    // (today's share is 15 at most, on the month's last day).
    let db = db::connect(&url).await.unwrap();
    let mut one = Engine::new(vec![Box::new(first)], db.clone());
    let mut two = Engine::new(vec![Box::new(second)], db::connect(&url).await.unwrap());
    let none = HashMap::new();
    let (a, b) = tokio::join!(ask(&mut one, None, &none), ask(&mut two, None, &none));
    let today = dates::today();
    let share = usage::daily_share(15, usage::Used::default(), today);
    let total = calls(&counters[0]) + calls(&counters[1]);
    assert_eq!(total, share, "{a:?} {b:?}");
    let used = usage::used(&db, today).await.unwrap()[&Source::Serpapi];
    assert_eq!((used.month, used.today), (share, share));
    // After a restart the count is still there.
    let mut three = Engine::new(vec![Box::new(restarted)], db.clone());
    let checked = ask(&mut three, None, &none).await;
    let reason = if share == 15 {
        SkipReason::MonthlyCap
    } else {
        SkipReason::DailyShare
    };
    assert_eq!(
        checked.report,
        [SourceCheck::skipped(Source::Serpapi, reason)]
    );
    assert_eq!(calls(&counters[2]), 0);
    db.close().await;
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
    }
}
