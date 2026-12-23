//! One delivery round of a stored message, an alert or a digest: one
//! Apprise call per URL that does not have it yet, and what the row records
//! after it. Both follow the same rule: retries wait as long as the message
//! is old, from a minute up to an hour, and a day after it was recorded one
//! still not delivered is given up.

use futures_util::future::join_all;

use super::{Notifier, apprise::SendError, message::Message, urls};

const MIN_RETRY_SECS: i64 = 60;
const MAX_RETRY_SECS: i64 = 3600;
/// How long a message is tried, whatever went wrong. An older one is out of
/// date, so it is not sent even when nobody tried it: the server was off.
const MAX_AGE_SECS: i64 = 24 * 3600;
/// Delivered and given up messages are kept this long, then deleted.
pub const KEPT_SECS: i64 = 30 * 24 * 3600;

/// What the row knows from the rounds before.
pub struct Progress<'a> {
    pub created_at: i64,
    /// Hashes of the URLs that need nothing more, one per line.
    pub done_urls: &'a str,
    pub refused_urls: i64,
    pub last_error: Option<SendError>,
}

/// What one round did.
pub struct Attempt {
    pub done_urls: String,
    pub refused_urls: i64,
    /// The last failure, unless Apprise refused the URL: a URL still waits
    /// for the message.
    pub error: Option<SendError>,
}

/// One call per URL still waiting, all at once, so a slow one (a mail
/// server that drops packets) does not hold up the others.
pub async fn attempt(
    notifier: &Notifier,
    text: &Message,
    progress: &Progress<'_>,
    urls: &[String],
    now: i64,
) -> Attempt {
    let mut done: Vec<String> = progress.done_urls.lines().map(str::to_owned).collect();
    let waiting: Vec<(&String, String)> = urls
        .iter()
        .map(|url| (url, urls::hash(url)))
        .filter(|(_, hash)| !done.contains(hash))
        .collect();
    let answers = if now - progress.created_at >= MAX_AGE_SECS {
        let failure = progress.last_error.unwrap_or(SendError::Failed);
        vec![Err(failure); waiting.len()]
    } else {
        let sends = waiting
            .iter()
            .map(|(url, _)| notifier.apprise.send(url, text));
        join_all(sends).await
    };
    let (mut refused_urls, mut error) = (progress.refused_urls, None);
    for ((_, hash), answer) in waiting.into_iter().zip(answers) {
        match answer {
            Ok(()) => done.push(hash),
            Err(SendError::Refused) => {
                done.push(hash);
                refused_urls += 1;
            }
            Err(failure) => error = Some(failure),
        }
    }
    Attempt {
        done_urls: done.join("\n"),
        refused_urls,
        error,
    }
}

/// How a round ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Every URL has it.
    Sent,
    /// Every URL is done, and Apprise could not use one of them.
    Refused,
    /// Still failing a day after it was recorded.
    GivenUp,
    Retry,
}

/// The columns a round sets besides the URLs.
pub struct Ending {
    pub outcome: Outcome,
    pub next_attempt_at: i64,
    pub sent_at: Option<i64>,
    pub failed_at: Option<i64>,
    pub last_error: Option<SendError>,
}

impl Attempt {
    /// Sent, retried later, or given up, for a message recorded at
    /// `created_at`.
    pub fn ending(&self, now: i64, created_at: i64) -> Ending {
        let age = now - created_at;
        let (outcome, last_error) = match self.error {
            None if self.refused_urls == 0 => (Outcome::Sent, None),
            None => (Outcome::Refused, Some(SendError::Refused)),
            Some(_) if age >= MAX_AGE_SECS => (Outcome::GivenUp, self.error),
            Some(_) => (Outcome::Retry, self.error),
        };
        let next_attempt_at = match outcome {
            Outcome::Retry => now + age.clamp(MIN_RETRY_SECS, MAX_RETRY_SECS),
            _ => now,
        };
        let finished = |wanted: bool| wanted.then_some(now);
        Ending {
            outcome,
            next_attempt_at,
            sent_at: finished(outcome == Outcome::Sent),
            failed_at: finished(matches!(outcome, Outcome::Refused | Outcome::GivenUp)),
            last_error,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attempt(refused_urls: i64, error: Option<SendError>) -> Attempt {
        Attempt {
            done_urls: String::new(),
            refused_urls,
            error,
        }
    }

    #[test]
    fn retries_wait_as_long_as_the_message_is_old_for_a_day() {
        let failed = attempt(0, Some(SendError::Failed));
        let early = failed.ending(1000, 1000);
        assert_eq!(
            (early.outcome, early.next_attempt_at),
            (Outcome::Retry, 1060)
        );
        assert_eq!(failed.ending(1000 + 600, 1000).next_attempt_at, 2200);
        assert_eq!(failed.ending(20_000, 1000).next_attempt_at, 23_600);
        let late = failed.ending(1000 + MAX_AGE_SECS, 1000);
        assert_eq!(late.outcome, Outcome::GivenUp);
        assert_eq!(late.failed_at, Some(1000 + MAX_AGE_SECS));
        assert_eq!(late.last_error, Some(SendError::Failed));
    }

    #[test]
    fn a_refused_url_ends_the_message_at_once() {
        let sent = attempt(0, None).ending(5, 0);
        assert_eq!(
            (sent.outcome, sent.sent_at, sent.failed_at),
            (Outcome::Sent, Some(5), None)
        );
        let refused = attempt(1, None).ending(5, 0);
        assert_eq!(refused.outcome, Outcome::Refused);
        assert_eq!(refused.last_error, Some(SendError::Refused));
        assert_eq!(refused.failed_at, Some(5));
    }
}
