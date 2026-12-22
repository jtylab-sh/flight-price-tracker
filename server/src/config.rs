use std::{fmt, path::PathBuf};

use clap::{Parser, Subcommand, ValueEnum};
use url::Url;

use crate::{alerts::DigestConfig, money::Currency, safety_lists::SafetyListId, trips};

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
    #[arg(long, env)]
    pub public_url: Option<Url>,

    /// Log filter, for example `info` or `info,fpt=debug`.
    #[arg(long, env, default_value = "info")]
    pub log_level: String,

    #[arg(long, env, value_enum, default_value_t = LogFormat::Pretty)]
    pub log_format: LogFormat,

    /// Travelpayouts API token, the price source. Without it no prices are checked.
    #[arg(long, env, hide_env_values = true)]
    pub travelpayouts_token: Option<Secret>,

    /// Where the Travelpayouts API is, for tests and proxies. The token is sent there.
    #[arg(long, env, default_value = "https://api.travelpayouts.com", value_parser = http_url)]
    pub travelpayouts_base_url: Url,

    /// SerpApi key, for Google Flights prices. Without it SerpApi is not asked.
    #[arg(long, env, hide_env_values = true)]
    pub serpapi_key: Option<Secret>,

    /// Where SerpApi is, for tests and proxies. The key is sent there.
    #[arg(long, env, default_value = "https://serpapi.com", value_parser = http_url)]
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
    #[arg(long, env, default_value = "https://services-api.ryanair.com", value_parser = http_url)]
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
        value_parser = optional_http_url,
    )]
    pub apprise_url: OptionalUrl,

    #[command(flatten)]
    pub digest: DigestConfig,
}

/// `url` as a base that paths join onto. A proxy may serve an API under a
/// path, and `Url::join` replaces a last segment that has no trailing slash.
pub fn base_url(url: &Url) -> Url {
    let mut url = url.clone();
    if !url.path().ends_with('/') {
        let path = format!("{}/", url.path());
        url.set_path(&path);
    }
    url
}

/// A URL that may be left empty.
#[derive(Debug, Clone)]
pub struct OptionalUrl(pub Option<Url>);

/// Like `http_url`, but empty means none, so `APPRISE_URL=` turns alerts off.
fn optional_http_url(value: &str) -> Result<OptionalUrl, String> {
    if value.trim().is_empty() {
        return Ok(OptionalUrl(None));
    }
    http_url(value).map(|url| OptionalUrl(Some(url)))
}

/// An `http` or `https` URL that paths can be added to. Credentials are
/// refused: they would end up in logs and error messages.
fn http_url(value: &str) -> Result<Url, String> {
    let url = Url::parse(value).map_err(|error| error.to_string())?;
    let web = matches!(url.scheme(), "http" | "https") && url.has_host();
    let bare = url.query().is_none() && url.username().is_empty() && url.password().is_none();
    if web && bare {
        Ok(url)
    } else {
        Err("expected an http or https URL without a query or credentials".to_owned())
    }
}

/// A secret from the environment. It never shows in `Debug` output, so a
/// logged config cannot leak it.
#[derive(Clone)]
pub struct Secret(String);

impl Secret {
    pub fn expose(&self) -> &str {
        &self.0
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
mod tests {
    use super::*;

    #[test]
    fn base_urls_must_be_web_addresses_without_a_query() {
        assert!(http_url("https://proxy.example/tp").is_ok());
        assert!(http_url("http://127.0.0.1:9000").is_ok());
        for bad in [
            "ftp://example.com",
            "https://example.com/?a=1",
            "example.com",
            "https://user@example.com",
        ] {
            assert!(http_url(bad).is_err(), "{bad}");
        }
        // Built here: a URL with a password in the source looks like a leak.
        let mut with_password = Url::parse("https://example.com").unwrap();
        with_password.set_password(Some("x")).unwrap();
        assert!(http_url(with_password.as_str()).is_err());
    }

    #[test]
    fn an_empty_apprise_url_turns_alerts_off() {
        assert!(optional_http_url("").unwrap().0.is_none());
        let apprise = optional_http_url("http://apprise:8000").unwrap();
        assert!(apprise.0.is_some());
        assert!(optional_http_url("apprise:8000").is_err());
    }

    #[test]
    fn a_time_zone_that_cannot_be_read_stops_only_the_server() {
        let config = Config::try_parse_from(["fpt", "--tz", "Europe/Roma", "openapi"]).unwrap();
        assert!(matches!(config.command, Some(Command::Openapi)));
        assert!(config.digest.schedule().is_err());
    }

    #[test]
    fn secrets_stay_out_of_debug_output() {
        let secret = Secret::from("s3cret".to_owned());
        assert_eq!(format!("{secret:?}"), "[redacted]");
    }
}
