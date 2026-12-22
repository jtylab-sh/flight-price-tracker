//! When a trip is checked next. Times are Unix seconds.

/// The first retry after a failed check; it doubles with each failure in a
/// row, up to the trip's interval.
const FIRST_RETRY_SECS: u64 = 15 * 60;

/// After a check that worked: one interval later, plus up to 5% so trips
/// added together drift apart instead of calling the source in bursts.
pub fn after_success(now: i64, interval_minutes: u32, random: u16) -> i64 {
    later(now, u64::from(interval_minutes) * 60, random)
}

/// After `failures` failed checks in a row (at least one).
pub fn after_failure(now: i64, failures: u32, interval_minutes: u32, random: u16) -> i64 {
    let doublings = failures.saturating_sub(1).min(16);
    let backoff = FIRST_RETRY_SECS << doublings;
    later(now, backoff.min(u64::from(interval_minutes) * 60), random)
}

/// A random number for the jitter. Without one, no jitter.
pub fn random() -> u16 {
    let mut bytes = [0; 2];
    match getrandom::fill(&mut bytes) {
        Ok(()) => u16::from_le_bytes(bytes),
        Err(_) => 0,
    }
}

fn later(now: i64, wait_secs: u64, random: u16) -> i64 {
    let jitter = wait_secs * u64::from(random) / (20 * 65_536);
    let wait = i64::try_from(wait_secs + jitter).unwrap_or(i64::MAX);
    now.saturating_add(wait)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn success_waits_an_interval_and_a_little() {
        assert_eq!(after_success(1000, 360, 0), 1000 + 21_600);
        let most = after_success(1000, 360, u16::MAX);
        // 5% of six hours is 1080 seconds.
        assert_eq!(most, 1000 + 21_600 + 1079);
    }

    #[test]
    fn failures_back_off_up_to_the_interval() {
        assert_eq!(after_failure(0, 1, 360, 0), 900);
        assert_eq!(after_failure(0, 2, 360, 0), 1800);
        assert_eq!(after_failure(0, 3, 360, 0), 3600);
        assert_eq!(after_failure(0, 6, 360, 0), 21_600);
        assert_eq!(after_failure(0, 1000, 60, 0), 3600);
    }
}
