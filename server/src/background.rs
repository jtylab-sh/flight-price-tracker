//! How long the background tasks sleep between two steps.

use std::time::Duration;

use crate::dates;

/// The longest nap: a changed clock is noticed within the hour.
pub const MAX_SLEEP: Duration = Duration::from_secs(3600);
/// The pause after a database error.
pub const ERROR_SLEEP: Duration = Duration::from_secs(60);

/// From now until `at` (Unix seconds), at most `MAX_SLEEP`.
pub fn until(at: i64) -> Duration {
    let wait = at.saturating_sub(dates::now()).max(0);
    Duration::from_secs(wait.unsigned_abs()).min(MAX_SLEEP)
}
