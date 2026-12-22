//! The price sources by name, and what each did in a check.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::{CheckFailure, Hold};

/// A price source. Declared freshest first: that is the default order of a
/// trip's sources, and between two options at the same price the one from
/// the fresher source wins.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    ToSchema,
    sqlx::Type,
)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum Source {
    /// Google Flights through SerpApi: live prices of every airline, with a
    /// monthly quota of searches.
    Serpapi,
    /// Ryanair's fare finder: Ryanair flights only, prices a few hours old.
    Ryanair,
    /// The Aviasales data API: prices Aviasales users found in the last 48 hours.
    Travelpayouts,
}

impl Source {
    /// Every source, freshest first.
    pub const ALL: [Self; 3] = [Self::Serpapi, Self::Ryanair, Self::Travelpayouts];

    /// The name stored in the database and written in logs.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Serpapi => "serpapi",
            Self::Ryanair => "ryanair",
            Self::Travelpayouts => "travelpayouts",
        }
    }

    /// Sources stored as names joined by commas; unknown names are left out.
    pub fn parse_list(joined: &str) -> Vec<Self> {
        joined
            .split(',')
            .filter_map(|name| Self::ALL.into_iter().find(|source| source.as_str() == name))
            .collect()
    }

    /// Names joined by commas, as stored.
    pub fn join(sources: &[Self]) -> String {
        let names: Vec<&str> = sources.iter().map(|source| source.as_str()).collect();
        names.join(",")
    }
}

/// What a source did in a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum SourceOutcome {
    /// It answered, perhaps with no prices for these routes and dates.
    Answered,
    /// It was not asked; `skipped` says why.
    Skipped,
    /// It was asked and failed; `failure` says why.
    Failed,
}

/// Why a source was not asked: `monthly_cap` and `daily_share` (its calls
/// are used up), `trip_interval` (it was asked for this trip less than its
/// per-trip interval ago), `currency` (it does not quote the trip's
/// currency; asked again when the search changes) or `no_dates` (no dates
/// fit the trip's stay range and weekdays).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(rename_all = "snake_case")]
pub enum SkipReason {
    /// The calls of this month are used up; the count starts over on the
    /// first of the next month (UTC).
    MonthlyCap,
    /// Today's share of the monthly calls is used up (UTC day).
    DailyShare,
    /// The source was asked for this trip less than its per-trip interval
    /// ago (stretched when the daily share cannot give every trip its turn).
    TripInterval,
    /// The source does not quote the trip's currency (Ryanair answers some
    /// currencies in another one). Asked again when the search changes.
    Currency,
    /// No dates in the trip's window fit its stay range and weekdays, or
    /// the source had none left to ask for.
    NoDates,
}

/// What one source did in a trip's check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SourceCheck {
    pub source: Source,
    pub outcome: SourceOutcome,
    #[schema(required = true)]
    pub skipped: Option<SkipReason>,
    #[schema(required = true)]
    pub failure: Option<CheckFailure>,
    /// The source is held for the whole server: not called until then.
    #[schema(required = true)]
    pub hold: Option<Hold>,
    /// Options it gave for the trip; 0 when it has no prices for these
    /// routes and dates (Ryanair on a route it does not fly).
    pub prices: u32,
    /// Routes and departure days it had prices for in the search, none of
    /// which passed the trip's filters or its owner's blocked airlines: with
    /// `prices`, why a trip can have no price.
    pub left_out: u32,
    /// For a trip made of one-way fares: the routes and days with a fare
    /// that passed the trip's filters on the way out, within the window. With
    /// no `prices`, it tells which half of the trip was found ("found the way
    /// out, nothing back yet"). 0 when the source prices the whole trip as
    /// one fare.
    pub fares_out: u32,
    /// The same on the way back; always 0 for a one-way trip.
    pub fares_back: u32,
}

impl SourceCheck {
    pub fn answered(source: Source, prices: usize) -> Self {
        Self {
            source,
            outcome: SourceOutcome::Answered,
            skipped: None,
            failure: None,
            hold: None,
            prices: u32::try_from(prices).unwrap_or(u32::MAX),
            left_out: 0,
            fares_out: 0,
            fares_back: 0,
        }
    }

    pub fn skipped(source: Source, reason: SkipReason) -> Self {
        Self {
            source,
            outcome: SourceOutcome::Skipped,
            skipped: Some(reason),
            failure: None,
            hold: None,
            prices: 0,
            left_out: 0,
            fares_out: 0,
            fares_back: 0,
        }
    }

    pub fn failed(source: Source, failure: CheckFailure) -> Self {
        Self {
            source,
            outcome: SourceOutcome::Failed,
            skipped: None,
            failure: Some(failure),
            hold: None,
            prices: 0,
            left_out: 0,
            fares_out: 0,
            fares_back: 0,
        }
    }

    /// Not asked: the source is held for the whole server.
    pub fn held(source: Source, hold: Hold) -> Self {
        Self {
            hold: Some(hold),
            ..Self::failed(source, hold.reason)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_and_unknown_ones_are_dropped() {
        let joined = Source::join(&[Source::Ryanair, Source::Serpapi]);
        assert_eq!(joined, "ryanair,serpapi");
        assert_eq!(
            Source::parse_list("ryanair,kiwi,serpapi"),
            [Source::Ryanair, Source::Serpapi]
        );
        let json = serde_json::to_string(&Source::Travelpayouts).unwrap();
        assert_eq!(json, "\"travelpayouts\"");
        assert!(Source::Serpapi < Source::Travelpayouts, "freshest first");
    }
}
