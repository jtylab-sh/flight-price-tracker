//! So many calls per account in a span of time. In memory: a restart
//! forgets them.

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

pub struct Limiter {
    /// Calls an account may make in one span.
    calls: u32,
    span: Duration,
    /// When each account's span began (at its first call), and its calls since.
    spent: Mutex<HashMap<i64, (Instant, u32)>>,
}

impl Limiter {
    pub fn new(calls: u32, span: Duration) -> Self {
        Self {
            calls,
            span,
            spent: Mutex::default(),
        }
    }

    /// Takes one of the account's calls of this span, or says how long until
    /// the next span begins.
    pub fn take(&self, user_id: i64, now: Instant) -> Result<(), Duration> {
        let mut spent = self.spent.lock().unwrap_or_else(PoisonError::into_inner);
        let (since, calls) = spent.entry(user_id).or_insert((now, 0));
        if now >= *since + self.span {
            (*since, *calls) = (now, 0);
        }
        if *calls >= self.calls {
            return Err(*since + self.span - now);
        }
        *calls += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_accounts_calls_come_back_when_its_span_is_over() {
        let (minute, hour) = (Duration::from_secs(60), Duration::from_secs(3600));
        let limiter = Limiter::new(3, hour);
        let start = Instant::now();
        for _ in 0..3 {
            limiter.take(1, start).unwrap();
        }
        assert_eq!(limiter.take(1, start + hour - minute), Err(minute));
        assert_eq!(limiter.take(2, start + hour - minute), Ok(()));
        assert_eq!(limiter.take(1, start + hour), Ok(()));
    }
}
