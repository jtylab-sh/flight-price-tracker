//! Checks across sources: a low from any of them is one new low.

use std::{sync::Arc, time::Duration};

use axum::http::StatusCode;
use serde_json::json;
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
        Cause, CheckFailure, Checked, Engine, FetchError, Limits, Provider, Quote, Source,
        SourceCheck,
        testing::{Fake, calls, pair, travelpayouts},
    },
    state::AppState,
    testing::{run, send},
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

/// `fake` with a quota, asked for a trip once a day.
fn capped(fake: Fake) -> Fake {
    let limits = Limits {
        monthly: 250,
        trip_interval: Duration::from_secs(24 * 3600),
        per_check: 3,
    };
    Fake {
        limits: Some(limits),
        ..fake
    }
}

/// Makes the trip due and checks it, then marks its alert delivered (now:
/// delivery deletes alerts sent long ago).
async fn check(checker: &mut Checker, db: &SqlitePool) {
    run(db, "UPDATE trips SET next_check_at = 0").await;
    assert_eq!(checker.step().await, Duration::ZERO);
    let delivered = "UPDATE alerts SET sent_at = unixepoch() WHERE sent_at IS NULL";
    sqlx::query(delivered).execute(db).await.unwrap();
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
    let serpapi = capped(Fake::answering(Source::Serpapi, Vec::new()));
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

#[tokio::test]
async fn a_source_with_a_quota_is_asked_once_per_interval_across_checks() {
    // Its searches cost money, and a trip is checked several times a day.
    let serpapi = capped(Fake::answering(Source::Serpapi, Vec::new()));
    let serpapi_calls = serpapi.counter();
    let (mut checker, db) = super::checker(Box::new(serpapi)).await;

    check(&mut checker, &db).await;
    assert_eq!(calls(&serpapi_calls), 1);
    // Without its cached answer only the interval keeps it from a search.
    run(&db, "DELETE FROM price_cache").await;
    check(&mut checker, &db).await;
    assert_eq!(calls(&serpapi_calls), 1);
    let skipped = "SELECT COUNT(*) FROM trip_sources WHERE skipped = 'trip_interval'";
    assert_eq!(scalar(&db, skipped).await, 1);
}

#[tokio::test]
async fn a_source_without_the_trips_currency_is_not_asked_at_the_next_check() {
    let error = FetchError::new(CheckFailure::BadAnswer, "fares in another currency");
    let ryanair = Fake::refusing(Source::Ryanair, error.caused(Cause::Currency));
    let ryanair_calls = ryanair.counter();
    let (mut checker, db) = super::checker(Box::new(ryanair)).await;

    check(&mut checker, &db).await;
    assert_eq!(calls(&ryanair_calls), 1);
    check(&mut checker, &db).await;
    assert_eq!(calls(&ryanair_calls), 1);
    // The trip still says why it has no prices from it.
    let skipped = "SELECT COUNT(*) FROM trip_sources WHERE skipped = 'currency'";
    assert_eq!(scalar(&db, skipped).await, 1);
}

#[tokio::test]
async fn a_source_skipped_for_the_currency_is_asked_once_the_search_changes() {
    let (app, db, ada, _) = ada(&MockServer::start().await).await;
    let error = FetchError::new(CheckFailure::BadAnswer, "fares in another currency");
    let ryanair = Fake::refusing(Source::Ryanair, error.caused(Cause::Currency));
    let ryanair_calls = ryanair.counter();
    let engine = Engine::new(vec![Box::new(ryanair)], db.clone());
    let mut checker = Checker::new(engine, &AppState::new(db.clone(), None));

    check(&mut checker, &db).await;
    check(&mut checker, &db).await;
    assert_eq!(calls(&ryanair_calls), 1);
    // The skip was about the euro: it may well have fares in pounds.
    let pounds = json!({ "currency": "GBP" });
    let changed = send(&app, "PATCH", "/api/trips/1", &ada, pounds).await;
    assert_eq!(changed.status(), StatusCode::OK);
    check(&mut checker, &db).await;
    assert_eq!(calls(&ryanair_calls), 2);
}

#[tokio::test]
async fn a_source_is_told_the_dates_the_last_check_found_cheapest_first() {
    // A source with few searches spends them on these dates.
    let now = dates::now();
    let found = vec![quote(33, 38, 16_200, now), quote(35, 41, 14_200, now)];
    let source = Fake::answering(Source::Travelpayouts, found);
    let told = Arc::clone(&source.promising);
    let (mut checker, db) = super::checker(Box::new(source)).await;

    check(&mut checker, &db).await;
    assert_eq!(*told.lock().unwrap(), []);
    run(&db, "DELETE FROM price_cache").await;
    check(&mut checker, &db).await;
    let cheapest_first = [pair(day(35), day(41)), pair(day(33), day(38))];
    assert_eq!(*told.lock().unwrap(), cheapest_first);
}
