//! Interval helper for polling sources.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use chrono::{DateTime, TimeDelta, Utc};
use tokio::time::{Instant, Interval, MissedTickBehavior};
use tokio_util::sync::CancellationToken;

/// When a feed refreshes next, if known: told by its [`Ticker`] (or
/// `FeedContext::sleep`), read when the feed's status is set.
#[derive(Clone, Default)]
pub(super) struct NextRefresh(Arc<Mutex<Option<DateTime<Utc>>>>);

impl NextRefresh {
    pub fn get(&self) -> Option<DateTime<Utc>> {
        *self.0.lock().unwrap()
    }

    /// The next refresh comes `wait` from now.
    pub fn set(&self, wait: Duration) {
        *self.0.lock().unwrap() = from_now(wait);
    }
}

/// The time `wait` from now; `None` past what a date can hold.
pub(super) fn from_now(wait: Duration) -> Option<DateTime<Utc>> {
    Utc::now().checked_add_signed(TimeDelta::from_std(wait).ok()?)
}

/// Fires immediately, then every `every`, until the feed is stopped:
///
/// ```ignore
/// let mut ticker = ctx.ticker(Duration::from_secs(60));
/// while ticker.tick().await {
///     let items = fetch(&ctx).await?;
///     ctx.emit(items).await?;
/// }
/// Ok(())
/// ```
pub struct Ticker {
    interval: Interval,
    cancel: CancellationToken,
    next: NextRefresh,
}

impl Ticker {
    pub(super) fn new(every: Duration, cancel: CancellationToken, next: NextRefresh) -> Self {
        Self::starting_at(Instant::now(), every, cancel, next)
    }

    /// Like [`Ticker::new`] but the first tick happens at `start`.
    pub(super) fn starting_at(
        start: Instant,
        every: Duration,
        cancel: CancellationToken,
        next: NextRefresh,
    ) -> Self {
        next.set(start.saturating_duration_since(Instant::now()));
        let mut interval = tokio::time::interval_at(start, every.max(Duration::from_millis(100)));
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        Self {
            interval,
            cancel,
            next,
        }
    }

    /// Waits for the next tick. Returns `false` once the feed is stopped.
    pub async fn tick(&mut self) -> bool {
        tokio::select! {
            _ = self.interval.tick() => {
                // A late tick pushes the ones after it back (`Delay`), so the
                // next is always a whole period from this one.
                self.next.set(self.interval.period());
                !self.cancel.is_cancelled()
            }
            _ = self.cancel.cancelled() => false,
        }
    }
}
