//! One source's part of a check: whether it is asked, its requests from the
//! cache or sent, and what it did.

use std::{collections::HashSet, time::Duration};

use sqlx::SqlitePool;

use super::{
    Answer, Ask, Capabilities, DatePair, FetchError, Leg, Limits, Query, Quote, SkipReason, Source,
    SourceCheck, SourceOutcome, cache, finish, holds,
    pacing::{Paced, Stop},
    usage,
};
use crate::dates;

/// The longest an answer without prices is reused when other requests of
/// its group had prices.
const EMPTY_IN_PRICED_GROUP: Duration = Duration::from_secs(24 * 3600);

/// A source's options for the trip and what it did.
pub struct Ran {
    /// Its cheapest option per route and departure day, inside the query.
    pub quotes: Vec<Quote>,
    pub report: SourceCheck,
    pub calls: u32,
    pub cached: u32,
}

impl Ran {
    fn not_asked(report: SourceCheck) -> Self {
        Self {
            quotes: Vec::new(),
            report,
            calls: 0,
            cached: 0,
        }
    }

    /// Whether the source was asked for the trip, answered or not: its
    /// per-trip interval starts again.
    pub fn tried(&self) -> bool {
        self.calls > 0 || self.cached > 0
    }
}

/// What a source's requests gave.
#[derive(Default)]
pub struct Gathered {
    pub quotes: Vec<Quote>,
    pub legs: Vec<Leg>,
    pub answered: usize,
    pub refused: Vec<FetchError>,
    pub stop: Option<Stop>,
    pub calls: u32,
    pub cached: u32,
}

pub async fn run(
    paced: &mut Paced,
    db: &SqlitePool,
    ask: &Ask<'_>,
    promising: &[DatePair],
) -> Result<Ran, sqlx::Error> {
    let source = paced.source();
    let limits = paced.provider().capabilities().limits;
    let stretch = match limits {
        Some(limits) => usage::stretch(db, source, limits, dates::today()).await?,
        None => Duration::ZERO,
    };
    if let Some(reason) = not_asked(ask, source, limits, stretch) {
        return Ok(Ran::not_asked(SourceCheck::skipped(source, reason)));
    }
    if let Some(hold) = holds::current(db, source).await? {
        return Ok(Ran::not_asked(SourceCheck::held(source, hold)));
    }
    let gathered = gather(paced, db, ask.query, promising).await?;
    let mut ran = finish::finish(paced.provider(), ask.query, gathered, stretch);
    if ran.report.outcome == SourceOutcome::Failed {
        ran.report.hold = holds::current(db, source).await?;
    }
    Ok(ran)
}

/// Why the source is not asked for this trip now: it does not quote the
/// trip's currency, or it was asked less than its per-trip interval ago.
fn not_asked(
    ask: &Ask<'_>,
    source: Source,
    limits: Option<Limits>,
    stretch: Duration,
) -> Option<SkipReason> {
    if ask.last_skipped.get(&source) == Some(&SkipReason::Currency) {
        return Some(SkipReason::Currency);
    }
    let interval = limits?.trip_interval.saturating_add(stretch);
    let interval = i64::try_from(interval.as_secs()).unwrap_or(i64::MAX);
    let last = ask.last_tried.get(&source)?;
    (dates::now() < last.saturating_add(interval)).then_some(SkipReason::TripInterval)
}

/// Every request's answer, until a failure that ends the source's check.
/// A request the source refuses gives nothing and the others go on.
async fn gather(
    paced: &mut Paced,
    db: &SqlitePool,
    query: &Query,
    promising: &[DatePair],
) -> Result<Gathered, sqlx::Error> {
    let provider = paced.provider();
    let capabilities = provider.capabilities();
    let requests = provider.plan(query, promising);
    let groups: Vec<String> = requests
        .iter()
        .map(|request| provider.group(request))
        .collect();
    let mut gathered = Gathered::default();
    let (mut priced, mut empty) = (HashSet::new(), Vec::new());
    for (request, group) in requests.iter().zip(&groups) {
        let key = &request.cache_key;
        let answer = match cache::fresh(db, key).await? {
            Some(answer) => {
                gathered.cached += 1;
                answer
            }
            None => match paced.call(db, request, &mut gathered.calls).await {
                Ok(answer) if answer.is_empty() => {
                    empty.push((key, group));
                    answer
                }
                Ok(answer) => {
                    cache::store(db, key, &answer, capabilities.fresh_for).await?;
                    answer
                }
                Err(Stop::Database(error)) => return Err(error),
                Err(Stop::Refused(error)) => {
                    gathered.refused.push(error);
                    continue;
                }
                Err(stop) => {
                    gathered.stop = Some(stop);
                    break;
                }
            },
        };
        if !answer.is_empty() {
            priced.insert(group);
        }
        gathered.answered += 1;
        gathered.quotes.extend(answer.quotes);
        gathered.legs.extend(answer.legs);
    }
    for (key, group) in empty {
        let reuse = empty_reuse(capabilities, priced.contains(group));
        cache::store(db, key, &Answer::default(), reuse).await?;
    }
    Ok(gathered)
}

/// How long an answer without prices is reused: `no_data_for` when its
/// whole group had none (a route the source does not fly), a day at most
/// when the group had prices (a month not on sale yet, or sold out).
fn empty_reuse(capabilities: Capabilities, group_priced: bool) -> Duration {
    let no_data_for = if group_priced {
        capabilities.no_data_for.min(EMPTY_IN_PRICED_GROUP)
    } else {
        capabilities.no_data_for
    };
    capabilities.fresh_for.max(no_data_for)
}
