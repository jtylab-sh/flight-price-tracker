//! Checks across sources: a low from any of them is one new low.

use std::time::Duration;

use sqlx::SqlitePool;
use wiremock::MockServer;

use super::{
    check_at, day,
    new_lows::{ada, recorded},
    quote, scalar,
};
use crate::{
    checker::{Checker, save},
    dates,
    providers::{
        CheckFailure, Checked, Engine, Limits, Provider, Quote, Source, SourceCheck,
        testing::{Fake, calls, travelpayouts},
    },
    state::AppState,
    trips::TripSettings,
};

/// A check that found `quotes`, without a source report.
pub(super) fn found(quotes: &[Quote]) -> Checked {
    Checked {
        quotes: quotes.to_vec(),
        ..Checked::default()
    }
}

/// Travelpayouts at 120, and Ryanair refusing or at 85.
fn sources(ryanair_answers: bool) -> Vec<Box<dyn Provider>> {
    let now = dates::now();
    let found = vec![quote(31, 37, 12_000, now)];
    let travelpayouts = Fake::answering(Source::Travelpayouts, found);
    let ryanair = if ryanair_answers {
        let mut low = quote(33, 38, 8_500, now);
        low.source = Source::Ryanair;
        Fake::answering(Source::Ryanair, vec![low])
    } else {
        Fake::failing(Source::Ryanair, CheckFailure::BadAnswer, None)
    };
    vec![Box::new(travelpayouts), Box::new(ryanair)]
}

fn checker(state: &AppState, ryanair_answers: bool) -> Checker {
    let engine = Engine::new(sources(ryanair_answers), state.db.clone());
    Checker::new(engine, state)
}

/// Runs the due check, then marks its alert delivered (now: delivery
/// deletes alerts sent long ago).
async fn check(checker: &mut Checker, db: &SqlitePool) {
    assert_eq!(checker.step().await, Duration::ZERO);
    let delivered = "UPDATE alerts SET sent_at = unixepoch() WHERE sent_at IS NULL";
    sqlx::query(delivered).execute(db).await.unwrap();
    let due = "UPDATE trips SET next_check_at = 0";
    sqlx::query(due).execute(db).await.unwrap();
}

#[tokio::test]
async fn a_low_from_the_second_source_is_one_new_low() {
    let apprise = MockServer::start().await;
    let (_, db, _, notifier) = ada(&apprise).await;
    let settings = TripSettings::default();
    let state = AppState::new(db.clone(), None).with_trips(settings);
    let state = state.with_notifier(notifier);

    check(&mut checker(&state, false), &db).await;
    // Both were asked, the one that failed too.
    let tried = "SELECT COUNT(*) FROM trip_sources WHERE tried_at IS NOT NULL";
    assert_eq!(scalar(&db, tried).await, 2);
    let failed = "SELECT COUNT(*) FROM trip_sources WHERE outcome = 'failed'";
    assert_eq!(scalar(&db, failed).await, 1);
    let mut both = checker(&state, true);
    check(&mut both, &db).await;
    check(&mut both, &db).await;

    let expected: [(String, i64, Option<i64>); 2] = [
        ("first_price".to_owned(), 12_000, None),
        ("new_low".to_owned(), 8_500, Some(12_000)),
    ];
    assert_eq!(recorded(&db).await, expected);
    assert_eq!(scalar(&db, "SELECT lowest_price FROM trips").await, 8_500);
    let lows = "SELECT COUNT(*) FROM price_history WHERE price_minor = 8500";
    assert_eq!(scalar(&db, lows).await, 2);
    assert_eq!(scalar(&db, failed).await, 0);
    // Each source keeps its option; both stay until they are stale.
    assert_eq!(scalar(&db, "SELECT COUNT(*) FROM trip_options").await, 2);
}

#[tokio::test]
async fn a_search_changed_during_the_check_keeps_when_its_sources_were_asked() {
    let server = MockServer::start().await;
    let (_, db) = super::checker(travelpayouts(&server.uri())).await;
    let trip = save::next_due(&db).await.unwrap().unwrap();
    let changed = "UPDATE trips SET search_revision = search_revision + 1";
    sqlx::query(changed).execute(&db).await.unwrap();
    let checked = Checked {
        report: vec![SourceCheck::failed(
            Source::Serpapi,
            CheckFailure::BadAnswer,
        )],
        tried: vec![Source::Serpapi],
        ..Checked::default()
    };

    let saved = save::quotes(&db, &trip, &checked, &check_at(day(0), 7)).await;
    assert_eq!(saved.unwrap(), None);
    let unchecked = "SELECT COUNT(*) FROM trips WHERE last_checked_at IS NULL";
    assert_eq!(scalar(&db, unchecked).await, 1);
    // Its searches were spent: its interval starts, and no report shows.
    let tried = "SELECT COUNT(*) FROM trip_sources WHERE tried_at = 7 AND position IS NULL";
    assert_eq!(scalar(&db, tried).await, 1);
}

#[tokio::test]
async fn a_check_without_a_source_to_ask_clears_the_last_report() {
    // The trip chose only Ryanair, and the server has only SerpApi, which
    // the fallback never adds: nothing is asked.
    let limits = Some(Limits {
        monthly: 250,
        trip_interval: Duration::from_secs(3600),
        per_check: 3,
    });
    let serpapi = Fake {
        limits,
        ..Fake::answering(Source::Serpapi, Vec::new())
    };
    let serpapi_calls = serpapi.counter();
    let (mut only_serpapi, db) = super::checker(Box::new(serpapi)).await;
    let old = "INSERT INTO trip_sources (trip_id, user_id, source, position, outcome, prices)
        VALUES (1, 1, 'ryanair', 0, 'answered', 3)";
    sqlx::query(old).execute(&db).await.unwrap();
    let ryanair = "UPDATE trips SET sources = 'ryanair'";
    sqlx::query(ryanair).execute(&db).await.unwrap();

    assert_eq!(only_serpapi.step().await, Duration::ZERO);
    assert_eq!(calls(&serpapi_calls), 0);
    let shown = "SELECT COUNT(*) FROM trip_sources WHERE position IS NOT NULL";
    assert_eq!(scalar(&db, shown).await, 0);
}
