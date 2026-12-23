mod airlines;
mod airports;
mod alerts;
mod auth;
mod checker;
mod config;
mod dates;
mod db;
mod error;
mod explore;
mod healthcheck;
mod http;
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

use std::process::ExitCode;

use clap::Parser;

use crate::{
    config::{Command, Config},
    error::BoxError,
};

#[tokio::main]
async fn main() -> Result<ExitCode, BoxError> {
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
    Ok(match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(error = %error, "exiting");
            ExitCode::FAILURE
        }
    })
}
