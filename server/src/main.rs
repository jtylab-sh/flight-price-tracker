#[cfg_attr(
    not(test),
    expect(dead_code, reason = "trips and notifications use it next")
)]
mod airports;
mod auth;
mod config;
mod db;
mod error;
mod healthcheck;
mod http;
mod server;
mod state;
mod telemetry;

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
