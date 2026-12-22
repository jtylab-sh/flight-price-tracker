//! Which sources this server asks, from its configuration, and what the API
//! says about each one.

use std::time::Duration;

use serde::Serialize;
use sqlx::SqlitePool;
use time::{Date, OffsetDateTime, Time};
use utoipa::ToSchema;

use super::{
    Capabilities, Explorer, Hold, Provider, Source, holds,
    ryanair::{self, Ryanair},
    serpapi::{self, Serpapi},
    travelpayouts::{self, Travelpayouts},
    usage,
};
use crate::{
    config::{Config, Secret},
    dates,
    error::BoxError,
};

/// The configured sources, and every source as configured.
pub struct Setup {
    pub providers: Vec<Box<dyn Provider>>,
    /// Every source, freshest first.
    pub sources: Vec<SourceSetup>,
    /// Explore's prices; None without Travelpayouts.
    pub explorer: Option<Explorer>,
}

/// One source as configured.
#[derive(Debug, Clone)]
pub struct SourceSetup {
    pub source: Source,
    /// Why it is off; None when the server asks it.
    pub off: Option<SourceOff>,
    /// The environment variable that turns it on.
    pub setting: &'static str,
    pub capabilities: Capabilities,
}

/// Why a source is off: `no_key` (its key or token is not set) or
/// `not_enabled` (it needs no key but is off until the admin turns it on:
/// Ryanair, whose terms allow personal, non-commercial use of its website
/// only, so each admin decides whether their server asks it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SourceOff {
    /// Its key or token is not set.
    NoKey,
    /// It needs no key but is off until the admin turns it on: Ryanair,
    /// whose terms allow personal, non-commercial use of its website only.
    /// Each admin decides whether their server asks it.
    NotEnabled,
}

/// A source as `GET /api/server` shows it.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    pub source: Source,
    /// Whether this server asks it.
    pub configured: bool,
    /// Why it is off; null when configured.
    #[schema(required = true)]
    pub off: Option<SourceOff>,
    /// The environment variable that turns it on.
    pub setting: String,
    /// Hours one of its prices is kept without the source offering it again;
    /// for a source with a quota, as much longer as its trip interval is
    /// stretched.
    pub stale_after_hours: u64,
    /// Calls per calendar month (UTC) at most; null for a source without a quota.
    #[schema(required = true)]
    pub monthly_cap: Option<u32>,
    /// Calls per UTC day at most: what the days before left of the monthly
    /// cap, spread over the days left in the month. Null for users who are
    /// not the admin: with the cap and the date it tells the month's calls.
    #[schema(required = true)]
    pub daily_share: Option<u32>,
    /// Hours between two checks of one trip that ask it, at least: the
    /// configured interval, stretched while the daily share cannot give
    /// every trip that uses the source its turn.
    #[schema(required = true)]
    pub trip_interval_hours: Option<u64>,
    /// Calls this server sent it this month (UTC), retries included; null
    /// for users who are not the admin.
    #[schema(required = true)]
    pub calls_this_month: Option<u32>,
    /// Calls this server sent it today (UTC); null for users who are not
    /// the admin.
    #[schema(required = true)]
    pub calls_today: Option<u32>,
    /// The source is held for the whole server: not called until then.
    #[schema(required = true)]
    pub hold: Option<Hold>,
    /// When the monthly count starts over: the first of next month, 00:00 UTC.
    #[serde(with = "time::serde::rfc3339")]
    pub resets_at: OffsetDateTime,
}

/// The sources the configuration turns on.
pub fn configured(config: &Config) -> Result<Setup, BoxError> {
    let hours = u64::from(config.serpapi_trip_interval_hours);
    let trip_interval = Duration::from_secs(hours * 3600);
    let searches = serpapi::capabilities(config.serpapi_monthly_searches, trip_interval);
    let serpapi_key = secret(config.serpapi_key.as_ref());
    let travelpayouts_token = secret(config.travelpayouts_token.as_ref());
    let mut providers: Vec<Box<dyn Provider>> = Vec::new();
    let mut explorer = None;
    if let Some(key) = serpapi_key {
        let base_url = &config.serpapi_base_url;
        providers.push(Box::new(Serpapi::new(key, base_url, searches)?));
    }
    if config.ryanair_enabled {
        providers.push(Box::new(Ryanair::new(&config.ryanair_base_url)?));
    }
    if let Some(token) = travelpayouts_token {
        let base_url = &config.travelpayouts_base_url;
        providers.push(Box::new(Travelpayouts::new(token, base_url)?));
        explorer = Some(Explorer::new(token, base_url)?);
    }
    let off = |on: bool, why: SourceOff| (!on).then_some(why);
    let sources = vec![
        SourceSetup {
            source: Source::Serpapi,
            off: off(serpapi_key.is_some(), SourceOff::NoKey),
            setting: "SERPAPI_KEY",
            capabilities: searches,
        },
        SourceSetup {
            source: Source::Ryanair,
            off: off(config.ryanair_enabled, SourceOff::NotEnabled),
            setting: "RYANAIR_ENABLED",
            capabilities: ryanair::CAPABILITIES,
        },
        SourceSetup {
            source: Source::Travelpayouts,
            off: off(travelpayouts_token.is_some(), SourceOff::NoKey),
            setting: "TRAVELPAYOUTS_TOKEN",
            capabilities: travelpayouts::CAPABILITIES,
        },
    ];
    Ok(Setup {
        providers,
        sources,
        explorer,
    })
}

/// A secret that is set and not blank.
fn secret(value: Option<&Secret>) -> Option<&str> {
    value
        .map(|secret| secret.expose().trim())
        .filter(|secret| !secret.is_empty())
}

/// Every source with its use on `today` (UTC); the call counts only for
/// the admin.
pub async fn describe(
    sources: &[SourceSetup],
    db: &SqlitePool,
    today: Date,
    admin: bool,
) -> Result<Vec<SourceInfo>, sqlx::Error> {
    let mut used = usage::used(db, today).await?;
    let mut holds = holds::all(db).await?;
    let next = dates::next_month(today).unwrap_or(today);
    let resets_at = OffsetDateTime::new_utc(next, Time::MIDNIGHT);
    let mut infos = Vec::new();
    for setup in sources {
        let (source, capabilities) = (setup.source, setup.capabilities);
        let calls = used.remove(&source).unwrap_or_default();
        let limits = capabilities.limits;
        let stretch = match limits {
            Some(limits) => {
                let caps = (limits, capabilities.open_jaw);
                usage::stretch(db, source, caps, today).await?
            }
            None => Duration::ZERO,
        };
        let share = |monthly| usage::daily_share(monthly, calls, today);
        infos.push(SourceInfo {
            source,
            configured: setup.off.is_none(),
            off: setup.off,
            setting: setup.setting.to_owned(),
            stale_after_hours: hours(capabilities.stale_after.saturating_add(stretch)),
            monthly_cap: limits.map(|limits| limits.monthly),
            daily_share: limits.filter(|_| admin).map(|limits| share(limits.monthly)),
            trip_interval_hours: limits
                .map(|limits| hours(limits.trip_interval.saturating_add(stretch))),
            calls_this_month: admin.then_some(calls.month),
            calls_today: admin.then_some(calls.today),
            hold: holds.remove(&source),
            resets_at,
        });
    }
    Ok(infos)
}

/// Whole hours, rounded up.
fn hours(duration: Duration) -> u64 {
    duration.as_secs().div_ceil(3600)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::providers::testing::madeira;

    #[test]
    fn the_default_addresses_are_the_real_endpoints() {
        let args = ["fpt", "--serpapi-key=test-key", "--ryanair-enabled"];
        let setup = configured(&Config::try_parse_from(args).unwrap()).unwrap();
        let first_url = |source: Source| {
            let provider = setup.providers.iter().find(|p| p.source() == source);
            provider.unwrap().plan(&madeira(), &[])[0].url.to_string()
        };
        let serpapi = first_url(Source::Serpapi);
        let search = "https://serpapi.com/search.json?";
        assert!(serpapi.starts_with(search), "{serpapi}");
        let ryanair = first_url(Source::Ryanair);
        let fares = "https://services-api.ryanair.com/farfnd/v4/oneWayFares/";
        assert!(ryanair.starts_with(fares), "{ryanair}");
    }
}
