use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};
use url::Url;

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
}

/// Without a command the server starts.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Exit 0 if the running server answers on `/api/health`.
    Healthcheck,
    /// Print the OpenAPI description to stdout.
    Openapi,
    /// Set a new password for an account and end its sessions. The password
    /// is read from stdin; from a terminal a random one is made and printed.
    ResetPassword { username: String },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum LogFormat {
    Pretty,
    Json,
}
