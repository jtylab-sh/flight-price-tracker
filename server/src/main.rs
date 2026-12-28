mod airlines;
mod airports;
mod alerts;
mod auth;
mod background;
mod checker;
mod config;
mod connections;
mod dates;
mod db;
mod describe;
mod error;
mod explore;
mod healthcheck;
mod http;
mod limiter;
mod mcp;
mod money;
mod providers;
mod safety_lists;
mod server;
mod state;
mod telemetry;
#[cfg(test)]
mod testing;
mod trips;

use clap::Parser;

use crate::{
    config::{Command, Config},
    error::BoxError,
};

#[tokio::main]
async fn main() -> Result<(), BoxError> {
    let config = Config::parse();
    telemetry::init(&config.log_level, config.log_format)?;
    let result = match config.command {
        None => server::serve(&config).await,
        Some(Command::Healthcheck) => healthcheck::check(config.port).await,
        Some(Command::Openapi) => http::write_spec(std::io::stdout().lock()),
        Some(Command::SafetyListSeed { list }) => {
            safety_lists::write_seed(list, std::io::stdout().lock()).await
        }
        Some(Command::ResetPassword { username }) => {
            auth::reset_password(&config.database_url, &username).await
        }
    };
    let code = match result {
        Ok(()) => 0,
        Err(error) => {
            tracing::error!(target: telemetry::ALWAYS, error = %error, "exiting");
            1
        }
    };
    // Returning would wait for name lookups that hang.
    std::process::exit(code)
}
