//! The trips made lately, so a request that comes again after a lost answer
//! gets the trip the first one made. In memory: a restart forgets them.

use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use tokio::sync::Mutex as AsyncMutex;

/// How long after its last request a key is remembered.
const REMEMBERED: Duration = Duration::from_secs(3600);
/// Keys kept per account, the latest ones: twice the trips it can have.
const KEYS_PER_ACCOUNT: usize = 100;

/// The id of the trip a key made, once there is one. The request that makes
/// it holds the lock meanwhile, so the same request waits for the answer.
type Made = Arc<AsyncMutex<Option<i64>>>;

struct Key {
    text: String,
    asked: Instant,
    made: Made,
}

/// The keys of each account, by account id, the latest last. The lock is for
/// a look at the list only, never for the making of a trip.
#[derive(Default)]
pub struct MadeTrips(Mutex<HashMap<i64, VecDeque<Key>>>);

impl MadeTrips {
    /// What the account's `key` made. An account with too many keys loses its
    /// own oldest one, never another account's.
    pub fn of(&self, user_id: i64, key: String, now: Instant) -> Made {
        let mut accounts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        accounts.retain(|_, keys| {
            keys.retain(|key| now.saturating_duration_since(key.asked) < REMEMBERED);
            !keys.is_empty()
        });
        let keys = accounts.entry(user_id).or_default();
        let known = keys.iter().position(|known| known.text == key);
        let made = known
            .and_then(|at| keys.remove(at))
            .map(|known| known.made)
            .unwrap_or_default();
        if keys.len() >= KEYS_PER_ACCOUNT {
            keys.pop_front();
        }
        keys.push_back(Key {
            text: key,
            asked: now,
            made: made.clone(),
        });
        made
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(trips: &MadeTrips) -> usize {
        trips.0.lock().unwrap().values().map(VecDeque::len).sum()
    }

    #[test]
    fn a_flood_of_keys_stays_small_and_pushes_out_nobody_else() {
        let (trips, now) = (MadeTrips::default(), Instant::now());
        *trips.of(1, "hers".to_owned(), now).try_lock().unwrap() = Some(7);
        for key in 0..5000 {
            trips.of(2, key.to_string(), now);
        }
        assert_eq!(count(&trips), 1 + KEYS_PER_ACCOUNT);
        let again = trips.of(1, "hers".to_owned(), now);
        assert_eq!(*again.try_lock().unwrap(), Some(7));
        // His latest is still there, his first is not.
        *trips.of(2, "4999".to_owned(), now).try_lock().unwrap() = Some(8);
        let latest = trips.of(2, "4999".to_owned(), now);
        assert_eq!(*latest.try_lock().unwrap(), Some(8));
        assert_eq!(count(&trips), 1 + KEYS_PER_ACCOUNT);
    }

    #[test]
    fn only_the_same_request_waits_for_one_that_runs() {
        let (trips, now) = (MadeTrips::default(), Instant::now());
        let first = trips.of(1, "one".to_owned(), now);
        let _runs = first.try_lock().unwrap();
        assert!(trips.of(1, "one".to_owned(), now).try_lock().is_err());
        assert!(trips.of(1, "two".to_owned(), now).try_lock().is_ok());
        assert!(trips.of(2, "one".to_owned(), now).try_lock().is_ok());
    }

    #[test]
    fn a_key_is_forgotten_after_an_hour() {
        let (trips, start) = (MadeTrips::default(), Instant::now());
        *trips.of(1, "one".to_owned(), start).try_lock().unwrap() = Some(7);
        let soon = start + REMEMBERED / 2;
        let kept = trips.of(1, "one".to_owned(), soon);
        assert_eq!(*kept.try_lock().unwrap(), Some(7));
        trips.of(2, "two".to_owned(), soon + REMEMBERED);
        assert_eq!(count(&trips), 1, "his only");
    }
}
