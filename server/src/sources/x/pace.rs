//! Pacing the X feeds that refresh as often as X allows: "Auto", an
//! `interval_seconds` of [`AUTO`].
//!
//! X lets an account make so many requests of each operation in a window of
//! time, and says with every response how many are left and when the window
//! ends. The [`Pacer`] keeps the latest of those [`Budget`]s for each
//! [`Queue`] and counts the feeds on auto that draw on it, each of which holds
//! a [`Seat`]. A seat's wait spreads what is left of the budget, less a
//! reserve, evenly over the seats and the time until the window ends, so the
//! feeds of a queue poll as often as each other and none meets the limit.
//!
//! A poll is counted as one request. One that costs more (pages read to catch
//! up) and the polls of feeds on a fixed interval show in the next budget, and
//! every seat waits longer for it.

use std::{collections::HashMap, ops::RangeInclusive, sync::Mutex, time::Duration};

use chrono::{DateTime, TimeDelta, Utc};
use serde::Deserialize;
use serde_json::Value;

use crate::sources::{FeedContext, Ticker};

/// The `interval_seconds` of a feed that refreshes as often as X allows.
pub(super) const AUTO: u64 = 0;

/// The help of an X source's refresh field, whose first position is auto.
pub(super) const AUTO_HELP: &str = "Auto refreshes as often as X's rate limit allows. Every X \
                                    widget draws on the same account's rate limit.";

/// A feed on auto polls no more often than this, however much X allows.
const FLOOR: Duration = Duration::from_secs(15);

/// The length of X's windows, for a budget whose window has ended: X has yet
/// to say when the next one does.
const WINDOW: Duration = Duration::from_secs(15 * 60);

/// The random wait before each poll of a feed on auto, so that its requests
/// do not come at a machine's regular pace.
pub(super) const JITTER: RangeInclusive<Duration> = Duration::from_secs(1)..=Duration::from_secs(5);

/// What X limits the requests of: one of its operations, which twscrape calls
/// a queue. Each has a budget of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Queue {
    /// Searches (`SearchTimeline`).
    Search,
    /// The home timeline's Following tab, newest first or ranked
    /// (`HomeLatestTimeline`).
    HomeLatest,
    /// The home timeline's For You tab (`HomeTimeline`).
    HomeForYou,
    /// The tabs of the Explore page (`GenericTimelineById`).
    Trends,
    /// A place's trends (`TrendsPlace`).
    PlaceTrends,
}

/// X's rate limit on a queue, as its last response told it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    /// The requests a window allows; 0 when X has not said.
    pub limit: u32,
    /// The requests left in this window.
    pub remaining: u32,
    /// When the window ends, and the budget is whole again.
    pub reset_at: DateTime<Utc>,
}

impl Budget {
    /// The budget `bridge.py` gives with a reply: X's `x-rate-limit-*`
    /// headers. `None` for one that cannot be read, which costs only the
    /// pacing by it.
    pub(super) fn read(value: &Value) -> Option<Self> {
        #[derive(Deserialize)]
        struct Raw {
            limit: u32,
            remaining: u32,
            /// Seconds since the Unix epoch.
            reset: i64,
        }
        let raw = Raw::deserialize(value).ok()?;
        Some(Self {
            limit: raw.limit,
            remaining: raw.remaining,
            reset_at: DateTime::from_timestamp(raw.reset, 0)?,
        })
    }

    /// The requests kept back from the feeds on auto: a fifth of the limit,
    /// and at least two. They are for whatever else draws on the account (the
    /// X apps it is signed in to, feeds on a fixed interval, a poll that reads
    /// several pages), and the last one is of no use anyway: twscrape drops
    /// the response that says nothing is left.
    fn reserve(&self) -> u32 {
        self.limit.div_ceil(5).max(2)
    }

    /// How long each of `seats` feeds waits between two polls so that
    /// together they spend what is left, less the reserve, by the time the
    /// window ends: until it ends when nothing is left to spend, and never
    /// less than [`FLOOR`]. `None` when the budget says nothing of now (its
    /// window ended, and X never told its limit).
    fn pace(&self, seats: usize, now: DateTime<Utc>) -> Option<Duration> {
        let left = (self.reset_at - now)
            .to_std()
            .ok()
            .filter(|left| !left.is_zero());
        let (remaining, left) = match left {
            Some(left) => (self.remaining, left),
            None if self.limit > 0 => (self.limit, WINDOW),
            None => return None,
        };
        let wait = match remaining.saturating_sub(self.reserve()) {
            0 => left,
            spendable => left
                .mul_f64(seats.max(1) as f64 / f64::from(spendable))
                .min(left),
        };
        Some(wait.max(FLOOR))
    }
}

/// What is known of a queue.
#[derive(Default)]
struct Drawn {
    budget: Option<Budget>,
    /// The feeds on auto that poll it now.
    seats: usize,
}

/// Paces the feeds on auto; see the module. An [`super::XApi`] has one and
/// tells it what X says of its limits; the sources take their seats from it.
#[derive(Default)]
pub struct Pacer {
    /// The random wait before each poll of a seat; none by default.
    jitter: Option<RangeInclusive<Duration>>,
    queues: Mutex<HashMap<Queue, Drawn>>,
}

impl Pacer {
    /// A pacer whose seats wait a random time within `jitter` before each
    /// poll, on top of what the budget asks.
    pub fn new(jitter: RangeInclusive<Duration>) -> Self {
        Self {
            jitter: Some(jitter),
            queues: Mutex::default(),
        }
    }

    /// X told the queue's budget with a response.
    pub fn report(&self, queue: Queue, budget: Budget) {
        self.queues.lock().unwrap().entry(queue).or_default().budget = Some(budget);
    }

    /// X's rate limit holds the queue, for about `retry_after` if known:
    /// nothing is left until then.
    pub fn exhausted(&self, queue: Queue, retry_after: Option<Duration>) {
        let now = Utc::now();
        let mut queues = self.queues.lock().unwrap();
        let drawn = queues.entry(queue).or_default();
        let reset_at = retry_after
            .and_then(|wait| now.checked_add_signed(TimeDelta::from_std(wait).ok()?))
            // Else when the window it knew ends, if that is still to come.
            .or_else(|| drawn.budget.map(|budget| budget.reset_at))
            .filter(|reset_at| *reset_at > now);
        drawn.budget = reset_at.map(|reset_at| Budget {
            limit: drawn.budget.map_or(0, |budget| budget.limit),
            remaining: 0,
            reset_at,
        });
    }

    /// A seat on `queue` for a feed on auto, held for as long as it polls.
    pub fn join(&self, queue: Queue) -> Seat<'_> {
        self.queues.lock().unwrap().entry(queue).or_default().seats += 1;
        Seat { pacer: self, queue }
    }

    fn jitter(&self) -> Duration {
        let Some(jitter) = &self.jitter else {
            return Duration::ZERO;
        };
        let (least, most) = (jitter.start().as_millis(), jitter.end().as_millis());
        Duration::from_millis(fastrand::u64(least as u64..=most.max(least) as u64))
    }
}

/// A feed on auto's place among those that draw on a queue. Dropping it
/// leaves the queue to the others.
pub struct Seat<'a> {
    pacer: &'a Pacer,
    queue: Queue,
}

impl Seat<'_> {
    /// How long to wait before the first poll: the jitter alone.
    pub fn delay(&self) -> Duration {
        self.pacer.jitter()
    }

    /// How long to wait before the next poll: what the queue's budget asks
    /// of each of its seats, or `fallback` while X has told none, and the
    /// jitter.
    pub fn wait(&self, fallback: Duration) -> Duration {
        let paced = {
            let queues = self.pacer.queues.lock().unwrap();
            queues.get(&self.queue).and_then(|drawn| {
                let budget = drawn.budget?;
                budget.pace(drawn.seats, Utc::now())
            })
        };
        paced.unwrap_or(fallback) + self.pacer.jitter()
    }
}

impl Drop for Seat<'_> {
    fn drop(&mut self) {
        let mut queues = self.pacer.queues.lock().unwrap();
        if let Some(drawn) = queues.get_mut(&self.queue) {
            drawn.seats = drawn.seats.saturating_sub(1);
        }
    }
}

/// When a feed polls: at its interval, or as often as X allows.
pub(super) enum Schedule<'a> {
    Every(Ticker),
    Auto {
        seat: Seat<'a>,
        /// The wait between polls while X has told no budget.
        fallback: Duration,
        /// Whether the first poll is behind it.
        polled: bool,
    },
}

impl<'a> Schedule<'a> {
    /// The schedule of a feed whose config says `interval_seconds`: [`AUTO`]
    /// takes a seat on `queue`, anything else is a ticker.
    pub fn new(
        ctx: &FeedContext,
        interval_seconds: u64,
        pacer: &'a Pacer,
        queue: Queue,
        fallback: Duration,
    ) -> Self {
        match interval_seconds {
            AUTO => Self::Auto {
                seat: pacer.join(queue),
                fallback,
                polled: false,
            },
            seconds => Self::Every(ctx.ticker(Duration::from_secs(seconds))),
        }
    }

    /// Waits for the next poll, which clients count down to. Returns `false`
    /// once the feed is stopped.
    pub async fn tick(&mut self, ctx: &FeedContext) -> bool {
        match self {
            Self::Every(ticker) => ticker.tick().await,
            Self::Auto {
                seat,
                fallback,
                polled,
            } => {
                let wait = if *polled {
                    seat.wait(*fallback)
                } else {
                    seat.delay()
                };
                *polled = true;
                ctx.sleep(wait).await
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const SEARCH: Queue = Queue::Search;
    const FALLBACK: Duration = Duration::from_secs(120);

    fn at(seconds: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + seconds, 0).unwrap()
    }

    /// A budget of `limit` whose window ends 900 s after `at(0)`.
    fn budget(limit: u32, remaining: u32) -> Budget {
        Budget {
            limit,
            remaining,
            reset_at: at(900),
        }
    }

    /// The wait in seconds, to the millisecond.
    fn seconds(wait: Option<Duration>) -> Option<f64> {
        wait.map(|wait| (wait.as_secs_f64() * 1000.0).round() / 1000.0)
    }

    #[test]
    fn a_budget_is_spread_over_its_window() {
        // 50 less the reserve of 10, over 900 s.
        assert_eq!(seconds(budget(50, 50).pace(1, at(0))), Some(22.5));
        // Half of what is left in half the time is the same pace.
        assert_eq!(seconds(budget(50, 30).pace(1, at(450))), Some(22.5));
        // Spent faster than that (by a feed on an interval, say), it slows.
        assert_eq!(seconds(budget(50, 20).pace(1, at(0))), Some(90.0));
        // No seats is one: the feed asking.
        assert_eq!(seconds(budget(50, 50).pace(0, at(0))), Some(22.5));
    }

    #[test]
    fn seats_share_a_budget() {
        assert_eq!(seconds(budget(50, 50).pace(2, at(0))), Some(45.0));
        assert_eq!(seconds(budget(50, 50).pace(4, at(0))), Some(90.0));
        // More seats than requests: each waits for the next window at most.
        assert_eq!(seconds(budget(50, 12).pace(5, at(800))), Some(100.0));
    }

    #[test]
    fn the_reserve_is_never_spent() {
        // A fifth of the limit is kept back: with that left, wait for the
        // window to end.
        assert_eq!(seconds(budget(50, 10).pace(1, at(600))), Some(300.0));
        assert_eq!(seconds(budget(50, 0).pace(3, at(600))), Some(300.0));
        // At least two, the last of which twscrape would waste.
        assert_eq!(budget(5, 5).reserve(), 2);
        assert_eq!(budget(0, 0).reserve(), 2);
        assert_eq!(budget(500, 0).reserve(), 100);
        assert_eq!(seconds(budget(5, 3).pace(1, at(0))), Some(900.0));
    }

    #[test]
    fn no_feed_polls_faster_than_the_floor() {
        // 400 requests to spend in 900 s would be one every 2.25 s.
        assert_eq!(seconds(budget(500, 500).pace(1, at(0))), Some(15.0));
        // The window ends sooner than that.
        assert_eq!(seconds(budget(50, 0).pace(1, at(897))), Some(15.0));
    }

    #[test]
    fn a_window_that_ended_counts_as_whole() {
        // 40 to spend in a window of 15 minutes.
        assert_eq!(seconds(budget(50, 3).pace(1, at(900))), Some(22.5));
        assert_eq!(seconds(budget(50, 3).pace(2, at(5000))), Some(45.0));
        // Without a limit there is nothing to go by.
        assert_eq!(budget(0, 0).pace(1, at(900)), None);
    }

    #[test]
    fn reads_the_bridges_budget() {
        assert_eq!(
            Budget::read(&json!({ "limit": 50, "remaining": 49, "reset": 1_800_000_900 })),
            Some(budget(50, 49))
        );
        for odd in [
            json!(null),
            json!({ "limit": 50, "remaining": 49 }),
            json!({ "limit": 50, "remaining": -1, "reset": 1_800_000_900 }),
            json!({ "limit": "many", "remaining": 49, "reset": 1_800_000_900 }),
        ] {
            assert_eq!(Budget::read(&odd), None, "{odd}");
        }
    }

    /// A budget whose window ends `seconds` from now.
    fn ending_in(limit: u32, remaining: u32, seconds: i64) -> Budget {
        Budget {
            limit,
            remaining,
            reset_at: Utc::now() + TimeDelta::seconds(seconds),
        }
    }

    /// Whether `wait` is `seconds`, less the moment the test took.
    fn about(wait: Duration, seconds: f64) -> bool {
        (seconds - 1.0..=seconds).contains(&wait.as_secs_f64())
    }

    #[test]
    fn a_seat_waits_as_its_queues_budget_asks() {
        let pacer = Pacer::default();
        let seat = pacer.join(SEARCH);
        // X has told nothing yet.
        assert_eq!(seat.delay(), Duration::ZERO);
        assert_eq!(seat.wait(FALLBACK), FALLBACK);

        pacer.report(SEARCH, ending_in(50, 50, 900));
        assert!(about(seat.wait(FALLBACK), 22.5));
        // Another queue's budget is its own.
        pacer.report(Queue::Trends, ending_in(50, 0, 900));
        assert!(about(seat.wait(FALLBACK), 22.5));
        assert_eq!(pacer.join(Queue::HomeLatest).wait(FALLBACK), FALLBACK);

        // A second feed on the queue halves each one's share, until it stops.
        let other = pacer.join(SEARCH);
        assert!(about(seat.wait(FALLBACK), 45.0));
        assert!(about(other.wait(FALLBACK), 45.0));
        drop(other);
        assert!(about(seat.wait(FALLBACK), 22.5));
    }

    #[test]
    fn a_rate_limit_empties_the_budget() {
        let pacer = Pacer::default();
        let seat = pacer.join(SEARCH);
        pacer.report(SEARCH, ending_in(50, 40, 900));

        // Until X lets the account ask again.
        pacer.exhausted(SEARCH, Some(Duration::from_secs(300)));
        assert!(about(seat.wait(FALLBACK), 300.0));
        // It holds it no longer, and X has yet to tell the next window.
        pacer.exhausted(SEARCH, Some(Duration::ZERO));
        assert_eq!(seat.wait(FALLBACK), FALLBACK);

        // X does not say for how long: until the window it knew ends.
        pacer.report(SEARCH, ending_in(50, 40, 600));
        pacer.exhausted(SEARCH, None);
        assert!(about(seat.wait(FALLBACK), 600.0));
        // Nothing is known at all.
        let seat = pacer.join(Queue::Trends);
        pacer.exhausted(Queue::Trends, None);
        assert_eq!(seat.wait(FALLBACK), FALLBACK);
        pacer.exhausted(Queue::Trends, Some(Duration::from_secs(60)));
        assert!(about(seat.wait(FALLBACK), 60.0));
    }

    #[test]
    fn the_jitter_is_added_to_every_wait() {
        let jitter = Duration::from_secs(1)..=Duration::from_secs(5);
        let pacer = Pacer::new(jitter.clone());
        let seat = pacer.join(SEARCH);
        for _ in 0..200 {
            assert!(jitter.contains(&seat.delay()));
            let wait = seat.wait(FALLBACK);
            assert!(jitter.contains(&(wait - FALLBACK)), "{wait:?}");
        }
        assert_eq!(*JITTER.start(), Duration::from_secs(1));
        assert_eq!(*JITTER.end(), Duration::from_secs(5));
    }
}
