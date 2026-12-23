//! The settings of "Describe your trip".

use url::Url;

use crate::config::{Address, Secret, http_url};

const DEFAULT_MODEL: &str = "claude-haiku-5-5";

#[derive(Debug, clap::Args)]
pub struct DescribeConfig {
    /// Anthropic API key, for "Describe your trip". Every text read is billed
    /// to it. Unset or empty: the server reads none.
    #[arg(long, env, hide_env_values = true)]
    pub describe_api_key: Option<Secret>,

    /// The model that reads the texts. Unset or empty: the default.
    #[arg(long, env, default_value = DEFAULT_MODEL, value_parser = model_id)]
    pub describe_model: String,

    /// Where the Anthropic API is, for tests and proxies. The key is sent there.
    #[arg(long, env, default_value = "https://api.anthropic.com", value_parser = Address(http_url))]
    pub describe_base_url: Url,

    /// Texts read for one person in 24 hours at most (1 to 1000).
    #[arg(
        long,
        env,
        default_value_t = 20,
        value_parser = clap::value_parser!(u32).range(1..=1000),
    )]
    pub describe_per_person: u32,

    /// Texts read for everybody together in a calendar month (UTC) at most
    /// (1 to 1000000).
    #[arg(
        long,
        env,
        default_value_t = 300,
        value_parser = clap::value_parser!(u32).range(1..=1_000_000),
    )]
    pub describe_per_month: u32,
}

fn model_id(value: &str) -> Result<String, String> {
    let id = value.trim();
    let allowed = |c: char| c.is_ascii_alphanumeric() || "-._:/@".contains(c);
    match id {
        "" => Ok(DEFAULT_MODEL.to_owned()),
        id if id.chars().all(allowed) => Ok(id.to_owned()),
        _ => Err(format!("expected a model ID, such as {DEFAULT_MODEL}")),
    }
}
