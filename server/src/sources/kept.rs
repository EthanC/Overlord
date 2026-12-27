//! What an upstream answered, kept for a while: the cards of a dashboard ask
//! about one thing at a time (what an asset trades at, who an account is), the
//! same thing often, and an upstream such as X allows few such requests.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use tokio::sync::MutexGuard;

/// How long nothing is asked after a rate limit was met, when upstream did
/// not say how long it lasts.
const HELD: Duration = Duration::from_secs(60);

/// Upstream's answers to one kind of question, by what was asked about.
pub(super) struct Kept<T> {
    /// How long an answer is kept.
    fresh: Duration,
    /// The most answers kept.
    most: usize,
    answers: Mutex<HashMap<String, (Instant, T)>>,
    /// Until when the rate limit holds: nothing is asked before.
    held: Mutex<Option<Instant>>,
    /// Held while upstream is asked, so that those who ask the same at once (a feed
    /// full of cards, as it is drawn) cost one request: the others find the
    /// first one's answer kept.
    asking: tokio::sync::Mutex<()>,
}

/// What is known without asking upstream.
#[derive(Debug, PartialEq)]
pub(super) enum Known<T> {
    Answer(T),
    /// The rate limit holds, for this long.
    Held(Duration),
}

impl<T: Clone> Kept<T> {
    pub fn new(fresh: Duration, most: usize) -> Self {
        Self {
            fresh,
            most,
            answers: Mutex::default(),
            held: Mutex::default(),
            asking: tokio::sync::Mutex::new(()),
        }
    }

    /// What is known of `key`: the answer while it is fresh, else that the
    /// rate limit holds. `None` when upstream can be asked.
    pub fn known(&self, key: &str) -> Option<Known<T>> {
        if let Some((at, answer)) = self.answers.lock().unwrap().get(key)
            && at.elapsed() < self.fresh
        {
            return Some(Known::Answer(answer.clone()));
        }
        let held = (*self.held.lock().unwrap())?;
        held.checked_duration_since(Instant::now()).map(Known::Held)
    }

    /// Waits for the turn to ask. Look at what is [`Kept::known`] again
    /// once it has come: another may have asked the same meanwhile.
    pub async fn turn(&self) -> MutexGuard<'_, ()> {
        self.asking.lock().await
    }

    /// Keeps the `answer` about `key`.
    pub fn keep(&self, key: String, answer: T) {
        let mut answers = self.answers.lock().unwrap();
        answers.retain(|_, (at, _)| at.elapsed() < self.fresh);
        if answers.len() < self.most {
            answers.insert(key, (Instant::now(), answer));
        }
    }

    /// The rate limit was met: nothing is asked for `retry_after`, or [`HELD`]
    /// when upstream did not say.
    pub fn hold(&self, retry_after: Option<Duration>) {
        *self.held.lock().unwrap() = Some(Instant::now() + retry_after.unwrap_or(HELD));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_kept_while_fresh_and_outlast_a_rate_limit() {
        let kept = Kept::new(Duration::from_secs(60), 2);
        assert_eq!(kept.known("a"), None);
        kept.keep("a".into(), 1);
        assert_eq!(kept.known("a"), Some(Known::Answer(1)));
        assert_eq!(kept.known("b"), None);

        // What is known stays known; the rest waits for the limit's end.
        kept.hold(Some(Duration::from_secs(30)));
        assert_eq!(kept.known("a"), Some(Known::Answer(1)));
        let Some(Known::Held(wait)) = kept.known("b") else {
            panic!("the limit holds");
        };
        assert!(wait <= Duration::from_secs(30) && wait > Duration::from_secs(20));
        kept.hold(None);
        assert!(
            matches!(kept.known("b"), Some(Known::Held(wait)) if wait > Duration::from_secs(50))
        );
        kept.hold(Some(Duration::ZERO));
        assert_eq!(kept.known("b"), None);

        // No more than the most.
        kept.keep("b".into(), 2);
        kept.keep("c".into(), 3);
        assert_eq!(kept.known("c"), None);

        let stale = Kept::new(Duration::ZERO, 2);
        stale.keep("a".into(), 1);
        assert_eq!(stale.known("a"), None);
    }
}
