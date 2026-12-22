use std::io::{IsTerminal, Write, stdin, stdout};

use tracing::info;

use super::{password, secret::random_hex, user};
use crate::{db, error::BoxError};

/// `fpt reset-password <username>`: the way back in when the password is
/// lost. Sets a new password, ends every session of the account and
/// removes its passkeys, so no one who took it over stays in.
pub async fn reset_password(database_url: &str, username: &str) -> Result<(), BoxError> {
    let db = db::connect(database_url).await?;
    let generated = stdin().is_terminal();
    let password = if generated {
        random_hex::<10>()?
    } else {
        let mut line = String::new();
        stdin().read_line(&mut line)?;
        // Only the line break goes: every other character is part of it.
        line.trim_end_matches(['\n', '\r']).to_owned()
    };
    user::check_password(&password)?;
    let password_hash = password::hash(password.clone()).await?;
    let user_id = user::set_password(&db, username.trim(), &password_hash)
        .await?
        .ok_or("no account has that username")?;
    info!(
        user_id,
        "password reset, all sessions ended and passkeys removed"
    );
    if generated {
        writeln!(stdout().lock(), "{password}")?;
    }
    db.close().await;
    Ok(())
}
