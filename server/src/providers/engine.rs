//! The engine: asks a trip's sources in order and gathers their options.
//! Each source keeps its own: the trip shows the cheapest of them all, the
//! newer observation first at the same price (see `trips::prices`). A source
//! that is capped, held, rate limited or down is passed over; the check
//! works when any source answers. Sources without a quota are asked first,
//! so the ones with a quota spend it on what they found.

use std::collections::HashMap;

use sqlx::SqlitePool;

use super::{
    CheckFailure, DatePair, Provider, Query, Quote, SkipReason, Source, SourceCheck, SourceOutcome,
    TripType, pacing::Paced, run,
};

/// Answers checks from the configured sources. Owns the request cache, the
/// pacing of calls (one at a time per source, a gap between them), retries,
/// caps and call counts.
pub struct Engine {
    /// Freshest first.
    sources: Vec<Paced>,
    db: SqlitePool,
}

/// What a check asks.
pub struct Ask<'a> {
    pub query: &'a Query,
    /// The trip's sources in its order; None for the server's default.
    pub chosen: Option<&'a [Source]>,
    /// Trips the trip already knows: price and dates.
    pub known: &'a [(i64, DatePair)],
    /// When each source was last asked for the trip, in Unix seconds.
    pub last_tried: &'a HashMap<Source, i64>,
    /// Why each source was skipped in the trip's last check, if it was.
    pub last_skipped: &'a HashMap<Source, SkipReason>,
}

/// The options a check found and what each source did.
#[derive(Debug, Default)]
pub struct Checked {
    /// Each source's cheapest option per route and departure day.
    pub quotes: Vec<Quote>,
    /// The sources in the order they were asked.
    pub report: Vec<SourceCheck>,
    /// Calls sent, retries included.
    pub calls: u32,
    /// Requests answered from the cache.
    pub cached: u32,
    /// The sources asked, answered or not: their per-trip interval starts.
    pub tried: Vec<Source>,
}

impl Checked {
    /// Why the check failed: no source answered and one failed (the first
    /// failure in order). None when a source answered, and when every
    /// source was skipped for its caps: that is no new data, not a failure.
    pub fn failure(&self) -> Option<CheckFailure> {
        let answered = self
            .report
            .iter()
            .any(|check| check.outcome == SourceOutcome::Answered);
        if answered {
            return None;
        }
        self.report.iter().find_map(|check| check.failure)
    }
}

impl Engine {
    pub fn new(mut providers: Vec<Box<dyn Provider>>, db: SqlitePool) -> Self {
        providers.sort_by_key(|provider| provider.source());
        providers.dedup_by_key(|provider| provider.source());
        let sources = providers.into_iter().map(Paced::new).collect();
        Self { sources, db }
    }

    /// The configured sources, freshest first: the default order.
    pub fn sources(&self) -> Vec<Source> {
        self.sources.iter().map(Paced::source).collect()
    }

    /// Asks the trip's sources in order. Each one is told the cheapest trips
    /// known so far, the ones found by the sources before it included,
    /// so a source with a quota can spend it where prices are low.
    pub async fn check(&mut self, ask: &Ask<'_>) -> Result<Checked, sqlx::Error> {
        let mut checked = Checked::default();
        let mut found = ask.known.to_vec();
        for source in self.order(ask.chosen, ask.query.trip_type) {
            let Some(paced) = self
                .sources
                .iter_mut()
                .find(|paced| paced.source() == source)
            else {
                continue;
            };
            let promising = promising(&found, ask.query);
            let ran = run::run(paced, &self.db, ask, &promising).await?;
            found.extend(ran.quotes.iter().map(|quote| (quote.price, quote.dates())));
            if ran.tried() {
                checked.tried.push(source);
            }
            checked.calls += ran.calls;
            checked.cached += ran.cached;
            checked.report.push(ran.report);
            checked.quotes.extend(ran.quotes);
        }
        Ok(checked)
    }

    /// The trip's sources that are configured and price its type, in its
    /// order, those without a quota first. When it chose none of them, the
    /// others without a quota: a source that costs is asked only for trips
    /// that chose it, or that take the default.
    fn order(&self, chosen: Option<&[Source]>, trip_type: TripType) -> Vec<Source> {
        let able: Vec<&Paced> = self
            .sources
            .iter()
            .filter(|paced| {
                trip_type != TripType::OpenJaw || paced.provider().capabilities().open_jaw
            })
            .collect();
        let mut order: Vec<&Paced> = Vec::new();
        for source in chosen.unwrap_or_default() {
            let paced = able.iter().copied().find(|paced| paced.source() == *source);
            if let Some(paced) = paced
                && !order.iter().any(|kept| kept.source() == *source)
            {
                order.push(paced);
            }
        }
        if order.is_empty() {
            let free = |paced: &&Paced| chosen.is_none() || !paced.capped();
            order = able.into_iter().filter(free).collect();
        }
        order.sort_by_key(|paced| paced.capped());
        order.into_iter().map(Paced::source).collect()
    }
}

/// The dates of known trips that fit the query, cheapest first, each once.
pub(super) fn promising(found: &[(i64, DatePair)], query: &Query) -> Vec<DatePair> {
    let mut found: Vec<(i64, DatePair)> = found
        .iter()
        .copied()
        .filter(|(_, dates)| query.fits_dates(*dates))
        .collect();
    found.sort_unstable();
    let mut pairs: Vec<DatePair> = Vec::new();
    for (_, dates) in found {
        if !pairs.contains(&dates) {
            pairs.push(dates);
        }
    }
    pairs
}
