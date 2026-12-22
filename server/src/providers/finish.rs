//! A source's options and report once its requests are done.

use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use time::Date;
use tracing::{info, warn};

use super::{
    CheckFailure, FetchError, Leg, Provider, Query, Quote, SkipReason, Source, SourceCheck,
    pacing::Stop,
    pairing,
    run::{Gathered, Ran},
};

/// The source's cheapest option per route and day inside the query that
/// passes the trip's filters, its one-way fares paired. `stretch` is how
/// much longer than its usual interval the source takes to come back to the
/// trip: its prices are kept that much longer too.
pub fn finish(
    provider: &dyn Provider,
    query: &Query,
    gathered: Gathered,
    stretch: Duration,
) -> Ran {
    let (passed, all) = round_trips(provider, query, &gathered);
    let extra = i64::try_from(stretch.as_secs()).unwrap_or(i64::MAX);
    let mut quotes = cheapest_per_day(passed.into_iter());
    for quote in &mut quotes {
        quote.expires_at = quote.expires_at.saturating_add(extra);
    }
    let kept: BTreeSet<Day> = quotes.iter().map(day).collect();
    let left_out = all.iter().map(day).filter(|key| !kept.contains(key));
    let left_out = left_out.collect::<BTreeSet<Day>>().len();
    let source = provider.source();
    let mut report = report(
        source,
        gathered.answered,
        quotes.len(),
        &gathered.refused,
        gathered.stop,
    );
    report.left_out = u32::try_from(left_out).unwrap_or(u32::MAX);
    Ran {
        quotes,
        report,
        calls: gathered.calls,
        cached: gathered.cached,
    }
}

/// The source's round trips inside the query: those that pass the trip's
/// filters, and all of them. One-way fares are filtered before they are
/// paired, and paired within the travel time, so an outbound fare gets the
/// cheapest return that passes.
fn round_trips(
    provider: &dyn Provider,
    query: &Query,
    gathered: &Gathered,
) -> (Vec<Quote>, Vec<Quote>) {
    let (filters, vouched) = (&query.filters, provider.vouches());
    let outbound = |leg: &Leg| query.origins.contains(&leg.origin);
    let passing_legs: Vec<Leg> = gathered
        .legs
        .iter()
        .filter(|&leg| filters.leg_passes(leg, outbound(leg), vouched))
        .cloned()
        .collect();
    let mut passed: Vec<Quote> = gathered.quotes.clone();
    passed.retain(|quote| filters.passes(quote, vouched));
    let max_minutes = filters.max_travel_minutes;
    for mut quote in pairing::round_trips(&passing_legs, query, max_minutes) {
        quote.booking_url = provider.round_trip_url(&quote);
        passed.push(quote);
    }
    passed.retain(|quote| query.accepts(quote));
    let mut all = gathered.quotes.clone();
    all.extend(pairing::round_trips(&gathered.legs, query, None));
    all.retain(|quote| query.accepts(quote));
    (passed, all)
}

type Day = (String, String, Date);

fn day(quote: &Quote) -> Day {
    (
        quote.origin.clone(),
        quote.destination.clone(),
        quote.departure_date,
    )
}

/// What the source did. Answers it gave count even when a later request
/// failed: their prices are used.
fn report(
    source: Source,
    answered: usize,
    prices: usize,
    refused: &[FetchError],
    stop: Option<Stop>,
) -> SourceCheck {
    let provider = source.as_str();
    if let Some(error) = refused.first() {
        let failed = refused.len();
        warn!(provider, failed, error = %error, "price requests without a usable answer");
    }
    match stop {
        Some(Stop::Skipped(SkipReason::Currency)) => {
            warn!(provider, "price source does not quote the trip's currency");
            SourceCheck::skipped(source, SkipReason::Currency)
        }
        Some(Stop::Skipped(reason)) if answered == 0 => {
            info!(provider, reason = ?reason, "price source skipped, a cap is reached");
            SourceCheck::skipped(source, reason)
        }
        Some(Stop::Failed(error)) if answered == 0 => {
            let failure = error.failure;
            warn!(provider, failure = ?failure, error = %error, "price source failed");
            SourceCheck::failed(source, failure)
        }
        Some(_) => {
            warn!(
                provider,
                "price source stopped early, its answers so far are used"
            );
            SourceCheck::answered(source, prices)
        }
        None if answered == 0 && !refused.is_empty() => {
            SourceCheck::failed(source, CheckFailure::BadAnswer)
        }
        None => SourceCheck::answered(source, prices),
    }
}

/// The cheapest option per route and departure day; between two at the
/// same price, the earlier return. Airports of a city answer for each
/// other and requests overlap, so a day can come more than once.
fn cheapest_per_day(quotes: impl Iterator<Item = Quote>) -> Vec<Quote> {
    let mut cheapest: BTreeMap<Day, Quote> = BTreeMap::new();
    for quote in quotes {
        let key = day(&quote);
        let better =
            |kept: &Quote| (quote.price, quote.return_date) < (kept.price, kept.return_date);
        if cheapest.get(&key).is_none_or(better) {
            cheapest.insert(key, quote);
        }
    }
    cheapest.into_values().collect()
}
