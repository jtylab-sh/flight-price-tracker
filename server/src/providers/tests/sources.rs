//! More than one source: order, fallback and what passes one over.

use std::{collections::HashMap, sync::Arc, time::Duration};

use time::macros::date;

use super::{engine, new_trip};
use crate::{
    dates,
    providers::{
        Ask, CheckFailure, Checked, Engine, Limits, Provider, SkipReason, Source, SourceCheck,
        testing::{Fake, calls, madeira, pair, quote},
    },
    testing::away_from_midnight,
};

/// A check of the Madeira trip, its sources last asked at `last_tried`.
pub(super) async fn ask(
    engine: &mut Engine,
    chosen: Option<&[Source]>,
    last_tried: &HashMap<Source, i64>,
) -> Checked {
    let ask = Ask {
        chosen: chosen.map(<[Source]>::to_vec),
        last_tried: last_tried.clone(),
        ..new_trip(&madeira())
    };
    engine.check(&ask).await.unwrap()
}

pub(super) fn capped(fake: Fake, monthly: u32) -> Fake {
    let trip_interval = Duration::from_secs(24 * 3600);
    Fake {
        limits: Some(Limits {
            monthly,
            trip_interval,
            per_check: 3,
        }),
        ..fake
    }
}

/// A source's part of the report, its hold only as whether it has one.
type Outcome = (Source, Option<SkipReason>, Option<CheckFailure>, bool);

fn outcomes(checked: &Checked) -> Vec<Outcome> {
    let outcome = |check: &SourceCheck| {
        let held = check.hold.is_some();
        (check.source, check.skipped, check.failure, held)
    };
    checked.report.iter().map(outcome).collect()
}

#[tokio::test]
async fn sources_go_in_the_trips_order_and_tell_the_next_what_they_found() {
    let (out, back) = (date!(2027 - 02 - 04), date!(2027 - 02 - 11));
    let (later, later_back) = (date!(2027 - 02 - 09), date!(2027 - 02 - 16));
    let found = vec![quote(Source::Serpapi, out, back, 13_000)];
    let serpapi = Fake::answering(Source::Serpapi, found);
    let found = vec![
        quote(Source::Travelpayouts, out, back, 12_000),
        quote(Source::Travelpayouts, later, later_back, 9_000),
    ];
    let travelpayouts = Fake::answering(Source::Travelpayouts, found);
    let (told, serpapi_calls) = (Arc::clone(&serpapi.promising), serpapi.counter());
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(travelpayouts), Box::new(serpapi)];
    let (mut engine, _) = engine(providers).await;
    assert_eq!(engine.sources(), [Source::Serpapi, Source::Travelpayouts]);

    // Travelpayouts first: SerpApi hears of its round trips, cheapest first.
    let order = [Source::Travelpayouts, Source::Serpapi];
    let checked = ask(&mut engine, Some(&order[..]), &HashMap::new()).await;
    let asked: Vec<Source> = checked.report.iter().map(|check| check.source).collect();
    assert_eq!(asked, order);
    let expected = [pair(later, later_back), pair(out, back)];
    assert_eq!(*told.lock().unwrap(), expected);
    // Each source keeps its own options; reads show the cheapest.
    assert_eq!(checked.quotes.len(), 3);

    // Only the trip's sources are asked; one the server lacks is passed over.
    let chosen = [Source::Ryanair, Source::Travelpayouts];
    let checked = ask(&mut engine, Some(&chosen[..]), &HashMap::new()).await;
    let answered = SourceCheck::answered(Source::Travelpayouts, 2);
    assert_eq!(checked.report, [answered]);
    assert_eq!(calls(&serpapi_calls), 1);
    // None of them configured: the server's sources without a quota.
    let ryanair = [Source::Ryanair];
    let checked = ask(&mut engine, Some(&ryanair[..]), &HashMap::new()).await;
    assert_eq!(checked.report.len(), 2);
}

#[tokio::test]
async fn free_sources_go_first_and_a_capped_one_is_asked_only_when_chosen() {
    let serpapi = capped(Fake::answering(Source::Serpapi, Vec::new()), 250);
    let travelpayouts = Fake::answering(Source::Travelpayouts, Vec::new());
    let serpapi_calls = serpapi.counter();
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(serpapi), Box::new(travelpayouts)];
    let (mut engine, _) = engine(providers).await;
    let asked = |checked: &Checked| -> Vec<Source> {
        checked.report.iter().map(|check| check.source).collect()
    };

    // SerpApi first in the trip's order, asked last: it hears what the
    // free source found.
    let both = [Source::Serpapi, Source::Travelpayouts];
    let checked = ask(&mut engine, Some(&both[..]), &HashMap::new()).await;
    assert_eq!(asked(&checked), [Source::Travelpayouts, Source::Serpapi]);
    let checked = ask(&mut engine, None, &HashMap::new()).await;
    assert_eq!(asked(&checked), [Source::Travelpayouts, Source::Serpapi]);
    // Only Ryanair chosen, and it is off: the fallback never adds SerpApi.
    let ryanair = [Source::Ryanair];
    let checked = ask(&mut engine, Some(&ryanair[..]), &HashMap::new()).await;
    assert_eq!(asked(&checked), [Source::Travelpayouts]);
    assert_eq!(calls(&serpapi_calls), 2);
}

#[tokio::test]
async fn a_capped_limited_or_down_source_is_passed_over() {
    away_from_midnight(async || {
        let found = vec![quote(
            Source::Travelpayouts,
            date!(2027 - 02 - 04),
            date!(2027 - 02 - 11),
            12_000,
        )];
        let serpapi = capped(Fake::answering(Source::Serpapi, Vec::new()), 250);
        let hour = Some(Duration::from_secs(3600));
        let ryanair = Fake::failing(Source::Ryanair, CheckFailure::RateLimited, hour);
        let travelpayouts = Fake::answering(Source::Travelpayouts, found);
        let (serpapi_calls, ryanair_calls) = (serpapi.counter(), ryanair.counter());
        let providers: Vec<Box<dyn Provider>> = vec![
            Box::new(serpapi),
            Box::new(ryanair),
            Box::new(travelpayouts),
        ];
        let (mut engine, db) = engine(providers).await;
        // SerpApi's searches for the month are used up.
        let today = dates::today();
        sqlx::query("INSERT INTO source_usage (source, day, calls) VALUES ('serpapi', ?1, 250)")
            .bind(today)
            .execute(&db)
            .await
            .unwrap();

        // Free sources first; Ryanair asked for an hour: held for the server.
        let checked = ask(&mut engine, None, &HashMap::new()).await;
        let limited = (Source::Ryanair, None, Some(CheckFailure::RateLimited), true);
        let expected = [
            limited,
            (Source::Travelpayouts, None, None, false),
            (Source::Serpapi, Some(SkipReason::MonthlyCap), None, false),
        ];
        assert_eq!(outcomes(&checked), expected);
        assert_eq!(checked.failure(), None);
        assert_eq!((calls(&serpapi_calls), calls(&ryanair_calls)), (0, 1));

        // A new month for the cap, but SerpApi was asked for this trip an hour
        // ago; Ryanair is still held, so it is not called again.
        sqlx::query("DELETE FROM source_usage")
            .execute(&db)
            .await
            .unwrap();
        let tried = HashMap::from([(Source::Serpapi, dates::now() - 3600)]);
        let checked = ask(&mut engine, None, &tried).await;
        let interval = (Source::Serpapi, Some(SkipReason::TripInterval), None, false);
        assert_eq!(outcomes(&checked), [limited, expected[1], interval]);
        assert_eq!((calls(&serpapi_calls), calls(&ryanair_calls)), (0, 1));
    })
    .await;
}

#[tokio::test]
async fn a_check_fails_only_when_no_source_answers() {
    let now = Some(Duration::ZERO);
    let ryanair = Fake::failing(Source::Ryanair, CheckFailure::SourceError, now);
    let refused = Fake::failing(Source::Travelpayouts, CheckFailure::TokenRefused, None);
    let ryanair_calls = ryanair.counter();
    let providers: Vec<Box<dyn Provider>> = vec![Box::new(refused), Box::new(ryanair)];
    let (mut engine, _) = engine(providers).await;

    let checked = ask(&mut engine, None, &HashMap::new()).await;
    // The first failure in order is the check's; errors of its own are retried.
    assert_eq!(checked.failure(), Some(CheckFailure::SourceError));
    assert_eq!(calls(&ryanair_calls), 3);
    // Until it answers, the next trips ask it once each.
    let checked = ask(&mut engine, None, &HashMap::new()).await;
    assert_eq!(checked.failure(), Some(CheckFailure::SourceError));
    assert_eq!(calls(&ryanair_calls), 4);

    // Every source skipped for its caps is no new data, not a failure.
    let serpapi = capped(Fake::answering(Source::Serpapi, Vec::new()), 250);
    let (mut only_serpapi, _) = super::engine(vec![Box::new(serpapi)]).await;
    let tried = HashMap::from([(Source::Serpapi, dates::now())]);
    let checked = ask(&mut only_serpapi, None, &tried).await;
    assert_eq!(checked.failure(), None);
    assert!(checked.quotes.is_empty());
}
