use std::{fmt, path::PathBuf};

use clap::{Parser, Subcommand, ValueEnum};
use url::Url;

mod address;

pub use address::{Address, OptionalUrl, base_url, http_url};
use address::{optional_http_url, public_url};

use crate::{
    alerts::DigestConfig, describe::DescribeConfig, money::Currency, safety_lists::SafetyListId,
    trips,
};

/// Self-hosted flight price tracker.
///
/// Every option is read from the environment variable of the same name.
#[derive(Debug, Parser)]
#[command(version)]
pub struct Config {
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Port the HTTP server listens on.
    #[arg(long, env, default_value_t = 8080)]
    pub port: u16,

    /// SQLite database, created if missing.
    #[arg(long, env, default_value = "sqlite:///data/fpt.db")]
    pub database_url: String,

    /// Directory of the built web app. Without it only the API is served.
    #[arg(long, env, default_value = "/app/web")]
    pub web_dist: PathBuf,

    /// Address people open the app at, for example `https://flights.example.com`.
    /// Requests from this origin pass the cross-origin check even when a
    /// reverse proxy rewrites the `Host` header.
    #[arg(
        long,
        env,
        default_value = "",
        hide_default_value = true,
        value_parser = Address(public_url),
    )]
    pub public_url: OptionalUrl,

    /// Log filter, for example `info` or `info,fpt=debug`.
    #[arg(long, env, default_value = "info")]
    pub log_level: String,

    #[arg(long, env, value_enum, default_value_t = LogFormat::Pretty)]
    pub log_format: LogFormat,

    /// Travelpayouts API token, the price source. Without it no prices are checked.
    #[arg(long, env, hide_env_values = true)]
    pub travelpayouts_token: Option<Secret>,

    /// Where the Travelpayouts API is, for tests and proxies. The token is sent there.
    #[arg(long, env, default_value = "https://api.travelpayouts.com", value_parser = Address(http_url))]
    pub travelpayouts_base_url: Url,

    /// SerpApi key, for Google Flights prices. Without it SerpApi is not asked.
    #[arg(long, env, hide_env_values = true)]
    pub serpapi_key: Option<Secret>,

    /// Where SerpApi is, for tests and proxies. The key is sent there.
    #[arg(long, env, default_value = "https://serpapi.com", value_parser = Address(http_url))]
    pub serpapi_base_url: Url,

    /// SerpApi searches per calendar month (UTC) at most: your plan's (1 to 1000000).
    #[arg(
        long,
        env,
        default_value_t = 250,
        value_parser = clap::value_parser!(u32).range(1..=1_000_000),
    )]
    pub serpapi_monthly_searches: u32,

    /// Hours between two SerpApi searches for one trip, at least (1 to 720).
    #[arg(
        long,
        env,
        default_value_t = 24,
        value_parser = clap::value_parser!(u32).range(1..=720),
    )]
    pub serpapi_trip_interval_hours: u32,

    /// Ask Ryanair's fare finder (true or false). Its terms allow personal,
    /// non-commercial use only, so it is off unless you turn it on.
    #[arg(long, env, value_parser = clap::builder::BoolishValueParser::new())]
    pub ryanair_enabled: bool,

    /// Where Ryanair's fare finder is, for tests and proxies.
    #[arg(long, env, default_value = "https://services-api.ryanair.com", value_parser = Address(http_url))]
    pub ryanair_base_url: Url,

    /// Days between two reads of the official air safety lists (0 to 365).
    /// 0 turns the refresh off: the lists stay as bundled with the release.
    #[arg(long, env, default_value_t = 7, value_parser = clap::value_parser!(u16).range(0..=365))]
    pub safety_list_refresh_days: u16,

    /// Minutes between price checks of trips that do not set their own (60 to 10080).
    #[arg(
        long,
        env,
        default_value_t = trips::DEFAULT_INTERVAL_MINUTES,
        value_parser = clap::value_parser!(u32).range(trips::INTERVAL_BOUNDS),
    )]
    pub check_interval_minutes: u32,

    /// How many of the cheapest options a trip shows (1 to 20).
    #[arg(
        long,
        env,
        default_value_t = trips::DEFAULT_CHEAPEST_OPTIONS,
        value_parser = clap::value_parser!(u16).range(1..=20),
    )]
    pub cheapest_options: u16,

    /// Currency of trips that do not choose one.
    #[arg(long, env, value_enum, ignore_case = true, default_value_t = Currency::Eur)]
    pub default_currency: Currency,

    /// Where the Apprise API is, for example `http://apprise:8000`. Unset or
    /// empty: no alerts are sent.
    #[arg(
        long,
        env,
        default_value = "",
        hide_default_value = true,
        value_parser = Address(optional_http_url),
    )]
    pub apprise_url: OptionalUrl,

    #[command(flatten)]
    pub digest: DigestConfig,

    #[command(flatten)]
    pub describe: DescribeConfig,
}

/// A secret from the environment. It never shows in `Debug` output, so a
/// logged config cannot leak it.
#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    /// The secret of a setting, when it is set and not blank.
    pub fn given(setting: Option<&Self>) -> Option<&str> {
        let secret = setting?.0.trim();
        (!secret.is_empty()).then_some(secret)
    }
}

impl From<String> for Secret {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

/// Without a command the server starts.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Exit 0 if the running server answers on `/api/health`.
    Healthcheck,
    /// Print the OpenAPI description to stdout.
    Openapi,
    /// Read an official safety list, check it as a refresh does and print
    /// it as the bundled copy, `data/safety-lists/<list>.tsv`.
    SafetyListSeed { list: SafetyListId },
    /// Set a new password for an account and end its sessions. The password
    /// is read from stdin; from a terminal a random one is made and printed.
    ResetPassword { username: String },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum LogFormat {
    Pretty,
    Json,
}

#[cfg(test)]
mod tests;
