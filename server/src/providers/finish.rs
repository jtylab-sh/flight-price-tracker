//! A source's options and report once its requests are done.

use std::{collections::BTreeMap, time::Duration};

use time::Date;
use tracing::{info, warn};

use super::{
    CheckFailure, FetchError, Provider, Query, Quote, SkipReason, Source, SourceCheck,
    pacing::Stop,
    pairing,
    run::{Gathered, Ran},
};

/// The source's cheapest option per route and day inside the query, its
/// one-way fares paired. `stretch` is how much longer than its usual
/// interval the source takes to come back to the trip: its prices are kept
/// that much longer too.
pub fn finish(
    provider: &dyn Provider,
    query: &Query,
    gathered: Gathered,
    stretch: Duration,
) -> Ran {
    let mut quotes = gathered.quotes;
    for mut quote in pairing::round_trips(&gathered.legs, query) {
        quote.booking_url = provider.round_trip_url(&quote);
        quotes.push(quote);
    }
    let extra = i64::try_from(stretch.as_secs()).unwrap_or(i64::MAX);
    let accepted = quotes.into_iter().filter(|quote| query.accepts(quote));
    let mut quotes = cheapest_per_day(accepted);
    for quote in &mut quotes {
        quote.expires_at = quote.expires_at.saturating_add(extra);
    }
    let source = provider.source();
    let report = report(
        source,
        gathered.answered,
        quotes.len(),
        &gathered.refused,
        gathered.stop,
    );
    Ran {
        quotes,
        report,
        calls: gathered.calls,
        cached: gathered.cached,
    }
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
    let mut cheapest: BTreeMap<(String, String, Date), Quote> = BTreeMap::new();
    for quote in quotes {
        let key = (
            quote.origin.clone(),
            quote.destination.clone(),
            quote.departure_date,
        );
        let better =
            |kept: &Quote| (quote.price, quote.return_date) < (kept.price, kept.return_date);
        if cheapest.get(&key).is_none_or(better) {
            cheapest.insert(key, quote);
        }
    }
    cheapest.into_values().collect()
}
