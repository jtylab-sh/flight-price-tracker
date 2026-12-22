use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use crate::{auth::secret::random_hex, error::AppError};

/// How long a ceremony may take: the timeout the options give the browser.
pub const LIFETIME: Duration = webauthn_rs::DEFAULT_AUTHENTICATOR_TIMEOUT;
/// Ceremonies kept at most. Starting a sign-in needs no account, so beyond
/// this the oldest is dropped: memory cannot grow, and a flood has to start
/// more than this many while someone's own ceremony is open to break it.
const MAX_PENDING: usize = 1024;

/// The server's half of WebAuthn ceremonies that have started, by an id the
/// client sends back with its answer. In memory: a restart ends them, and
/// the person starts again. Never sent to the client, so it cannot be
/// replayed.
pub struct Ceremonies<T> {
    pending: Mutex<HashMap<String, Pending<T>>>,
}

struct Pending<T> {
    started: Instant,
    state: T,
}

impl<T> Default for Ceremonies<T> {
    fn default() -> Self {
        Self {
            pending: Mutex::default(),
        }
    }
}

impl<T> Ceremonies<T> {
    /// Keeps `state` and returns the id the client answers with.
    pub fn start(&self, state: T, now: Instant) -> Result<String, AppError> {
        let id = random_hex::<16>()?;
        let mut pending = self.lock();
        if pending.len() >= MAX_PENDING {
            pending.retain(|_, ceremony| now.duration_since(ceremony.started) < LIFETIME);
        }
        if pending.len() >= MAX_PENDING {
            let oldest = pending
                .iter()
                .min_by_key(|(_, ceremony)| ceremony.started)
                .map(|(id, _)| id.clone());
            if let Some(oldest) = oldest {
                pending.remove(&oldest);
            }
        }
        let started = now;
        pending.insert(id.clone(), Pending { started, state });
        Ok(id)
    }

    /// The state of a ceremony, once: it is gone whatever the answer turns
    /// out to be. `None` when unknown, used or too old.
    pub fn take(&self, id: &str, now: Instant) -> Option<T> {
        let ceremony = self.lock().remove(id)?;
        (now.duration_since(ceremony.started) < LIFETIME).then_some(ceremony.state)
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Pending<T>>> {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ceremony_answers_once() {
        let ceremonies = Ceremonies::default();
        let now = Instant::now();
        let id = ceremonies.start("state", now).unwrap();

        assert_eq!(ceremonies.take(&id, now), Some("state"));
        assert_eq!(ceremonies.take(&id, now), None);
        assert_eq!(ceremonies.take("made-up", now), None);
    }

    #[test]
    fn a_ceremony_ends_after_its_lifetime() {
        let ceremonies = Ceremonies::default();
        let now = Instant::now();
        let id = ceremonies.start("state", now).unwrap();

        assert_eq!(ceremonies.take(&id, now + LIFETIME), None);
    }

    #[test]
    fn when_full_the_oldest_ceremony_goes() {
        let ceremonies = Ceremonies::default();
        let start = Instant::now();
        let first = ceremonies.start(0, start).unwrap();
        let second = ceremonies.start(1, start + Duration::from_secs(1)).unwrap();
        let later = start + Duration::from_secs(2);
        for n in 2..=MAX_PENDING {
            ceremonies.start(n, later).unwrap();
        }

        assert_eq!(ceremonies.lock().len(), MAX_PENDING);
        assert_eq!(ceremonies.take(&first, later), None);
        assert_eq!(ceremonies.take(&second, later), Some(1));
    }
}
