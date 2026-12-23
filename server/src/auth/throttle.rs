use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

/// Failed sign-ins allowed before waiting starts.
const FREE_FAILURES: u32 = 5;
const FIRST_WAIT: Duration = Duration::from_secs(30);
/// The wait doubles per failure up to this, so the owner is never locked out
/// for longer than this after the guessing stops.
const MAX_WAIT: Duration = Duration::from_secs(15 * 60);
/// After this long without an attempt the count starts over.
const FORGET_AFTER: Duration = Duration::from_secs(60 * 60);
/// Unknown usernames tracked at most. Beyond that, after forgetting quiet
/// ones, new unknown usernames share one count: a spray of made-up names
/// cannot grow memory, and it throttles itself instead of slipping past.
/// Accounts that exist always keep their own count, so the spray cannot
/// lock the owner out; there are few of them, so they cannot grow memory.
const MAX_TRACKED: usize = 1024;
const OVERFLOW: &str = "";
/// The key wrong setup codes are counted under. Usernames are letters,
/// digits, dots, underscores and hyphens, so no key here meets one.
pub const SETUP: &str = "\0setup";
/// The key every wrong API key is counted under.
pub const API_KEYS: &str = "\0api keys";

/// The key an account's failed passkey signatures are counted under, apart
/// from its password's: neither locks out the other.
pub fn passkey(user_id: i64) -> String {
    format!("\0passkey {user_id}")
}

/// Slows password guessing per username (and wrong setup codes, API keys and
/// passkey signatures under their own keys), in memory: a restart forgets it.
/// Keyed by username (an account's by its stored password, so a new password
/// starts a new count), not by address, because behind a reverse proxy every
/// request comes from the proxy's address. The cost: someone who keeps
/// guessing delays the owner's sign-in while they do (sessions already open
/// keep working), at most 15 minutes past their last guess.
#[derive(Default)]
pub struct Throttle {
    accounts: Mutex<HashMap<String, Attempts>>,
}

#[derive(Clone, Copy)]
struct Attempts {
    failures: u32,
    last: Instant,
}

impl Throttle {
    /// Lets an attempt through, or says how long to wait. An attempt counts
    /// as failed until [`Self::succeeded`] says otherwise, so parallel
    /// guesses cannot slip past the count.
    /// `known` says the username belongs to an account (or is one of the
    /// keys above that always keeps its own count).
    pub fn attempt(&self, username: &str, known: bool, now: Instant) -> Result<(), Duration> {
        let mut accounts = self.accounts.lock().unwrap_or_else(PoisonError::into_inner);
        let mut key = key(username);
        if !known && accounts.len() >= MAX_TRACKED && !accounts.contains_key(&key) {
            accounts.retain(|_, attempts| now.duration_since(attempts.last) < FORGET_AFTER);
            if accounts.len() >= MAX_TRACKED {
                key = OVERFLOW.to_owned();
            }
        }
        let fresh = Attempts {
            failures: 0,
            last: now,
        };
        let attempts = accounts.entry(key).or_insert(fresh);
        if now.duration_since(attempts.last) >= FORGET_AFTER {
            *attempts = fresh;
        }
        let ready_at = attempts.last + wait(attempts.failures);
        if now < ready_at {
            return Err(ready_at - now);
        }
        attempts.failures += 1;
        attempts.last = now;
        Ok(())
    }

    pub fn succeeded(&self, username: &str) {
        let mut accounts = self.accounts.lock().unwrap_or_else(PoisonError::into_inner);
        accounts.remove(&key(username));
    }
}

fn key(username: &str) -> String {
    username.trim().to_lowercase()
}

fn wait(failures: u32) -> Duration {
    match failures.checked_sub(FREE_FAILURES) {
        None => Duration::ZERO,
        Some(extra) => FIRST_WAIT.saturating_mul(1 << extra.min(16)).min(MAX_WAIT),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fail_free_attempts(throttle: &Throttle, now: Instant) {
        for _ in 0..FREE_FAILURES {
            assert_eq!(throttle.attempt("admin", true, now), Ok(()));
        }
    }

    #[test]
    fn waits_after_the_free_failures_then_lets_one_through() {
        let throttle = Throttle::default();
        let start = Instant::now();
        fail_free_attempts(&throttle, start);

        assert_eq!(throttle.attempt("admin", true, start), Err(FIRST_WAIT));
        assert_eq!(throttle.attempt("ADMIN ", true, start), Err(FIRST_WAIT));
        let later = start + FIRST_WAIT;
        assert_eq!(throttle.attempt("admin", true, later), Ok(()));
        assert_eq!(throttle.attempt("admin", true, later), Err(FIRST_WAIT * 2));
    }

    #[test]
    fn other_usernames_are_not_affected() {
        let throttle = Throttle::default();
        let now = Instant::now();
        fail_free_attempts(&throttle, now);

        assert_eq!(throttle.attempt("someone", false, now), Ok(()));
    }

    #[test]
    fn a_spray_of_usernames_shares_one_count_once_the_map_is_full() {
        let throttle = Throttle::default();
        let now = Instant::now();
        for n in 0..MAX_TRACKED {
            assert_eq!(throttle.attempt(&n.to_string(), false, now), Ok(()));
        }
        for n in 0..FREE_FAILURES {
            assert_eq!(throttle.attempt(&format!("new {n}"), false, now), Ok(()));
        }

        assert_eq!(throttle.attempt("nobody", false, now), Err(FIRST_WAIT));
        assert_eq!(throttle.accounts.lock().unwrap().len(), MAX_TRACKED + 1);
    }

    #[test]
    fn a_spray_of_usernames_cannot_lock_the_owner_out() {
        let throttle = Throttle::default();
        let now = Instant::now();
        for n in 0..MAX_TRACKED + FREE_FAILURES as usize {
            let _ = throttle.attempt(&n.to_string(), false, now);
        }
        throttle.succeeded("admin");

        assert_eq!(throttle.attempt("admin", true, now), Ok(()));
        assert_eq!(throttle.attempt("nobody", false, now), Err(FIRST_WAIT));
    }

    #[test]
    fn the_wait_never_exceeds_the_maximum() {
        assert_eq!(wait(FREE_FAILURES + 30), MAX_WAIT);
    }

    #[test]
    fn success_and_time_both_reset_the_count() {
        let throttle = Throttle::default();
        let start = Instant::now();
        fail_free_attempts(&throttle, start);
        throttle.succeeded("admin");
        fail_free_attempts(&throttle, start);

        assert!(throttle.attempt("admin", true, start).is_err());
        assert_eq!(
            throttle.attempt("admin", true, start + FORGET_AFTER),
            Ok(())
        );
    }
}
