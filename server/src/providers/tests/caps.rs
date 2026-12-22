//! What a source with a quota spends, and how a failing source is held.

use std::{collections::HashMap, time::Duration};

use super::{
    engine,
    sources::{ask, capped},
};
use crate::{
    airports, dates, db,
    providers::{
        Cause, CheckFailure, Engine, FetchError, Provider, SkipReason, Source, SourceCheck,
        testing::{Fake, calls},
        usage,
    },
};

#[tokio::test]
async fn a_counted_failure_stops_a_capped_source_and_starts_its_interval() {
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
    let failed = SourceCheck::failed(Source::Serpapi, CheckFailure::SourceError);
    assert_eq!(checked.report, [failed]);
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

    // A failure the source says it did not bill is given back, and the
    // other requests go on.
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
    assert_eq!(used[&Source::Serpapi].today, 0);
}

#[tokio::test]
async fn two_unreadable_answers_in_a_row_hold_a_source_for_a_day() {
    let unreadable = FetchError::new(CheckFailure::BadAnswer, "unreadable answer");
    let unreadable = unreadable.caused(Cause::Unreadable);
    // A free source reads its other requests after one unreadable answer; a
    // capped one stops at the first, and meets the second at its next check.
    let ryanair = Fake::refusing(Source::Ryanair, unreadable.clone());
    let serpapi = Fake::refusing(Source::Serpapi, unreadable);
    let serpapi = capped(
        Fake {
            requests: 3,
            ..serpapi
        },
        250,
    );
    let counters = [ryanair.counter(), serpapi.counter()];
    let ryanair = Fake {
        requests: 3,
        ..ryanair
    };
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(ryanair), Box::new(serpapi)];
    let (mut engine, _) = engine(providers).await;
    let sent = || (calls(&counters[0]), calls(&counters[1]));

    let checked = ask(&mut engine, None, &HashMap::new()).await;
    assert_eq!(sent(), (2, 1));
    let ryanair = &checked.report[0];
    let hold = ryanair.hold.unwrap();
    let bad = CheckFailure::BadAnswer;
    assert_eq!((ryanair.failure, hold.reason), (Some(bad), bad));
    let left = hold.until.unix_timestamp() - dates::now();
    assert!((24 * 3600 - 60..=24 * 3600).contains(&left), "{left}");
    assert_eq!(checked.report[1], SourceCheck::failed(Source::Serpapi, bad));

    // Its interval over, SerpApi's second unreadable answer holds it too.
    let checked = ask(&mut engine, None, &HashMap::new()).await;
    assert_eq!(sent(), (2, 2));
    assert!(checked.report.iter().all(|check| check.hold.is_some()));
    // Held for the whole server: the next check sends nothing.
    let checked = ask(&mut engine, None, &HashMap::new()).await;
    assert_eq!(sent(), (2, 2));
    assert_eq!(checked.failure(), Some(bad));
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
