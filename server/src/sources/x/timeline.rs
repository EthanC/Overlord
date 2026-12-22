//! Polling a timeline of posts on X: the whole `run` of a source whose feed
//! is one (`x_search`, `x_home`). Such a source says how its timeline is
//! ordered and how to ask X for it; [`poll`] decides when to poll and how
//! far each poll reads, stores the posts, remembers the newest and reports
//! X's rate limit.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::{
    RATE_LIMITED, SearchOutcome,
    pace::{AUTO, AUTO_HELP, Pacer, Queue, Schedule},
    post,
};
use crate::sources::{ConfigField, FeedContext, NewItem};

/// Pages read by the first poll of a timeline that comes newest first, so a
/// new widget starts full (a page holds about 20 posts).
const BACKLOG_PAGES: u32 = 3;
/// The most pages a later poll reads to catch up with what it missed. A poll
/// that finds nothing missing stops after the first.
const CATCH_UP_PAGES: u32 = 5;
/// How long a timeline on auto waits between polls while X has told no rate
/// limit to pace it by.
const FALLBACK: Duration = Duration::from_secs(120);

/// How a timeline's posts come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Order {
    /// Newest first: a poll reads back to the newest post it has seen.
    Newest,
    /// Ranked by X, in no order of time: there is no reading back to a known
    /// post, so a poll reads one page, each time.
    Ranked,
}

/// How far one poll reads: the `max_pages` and `since_id` of its request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Reach {
    pub max_pages: u32,
    pub since_id: Option<u64>,
}

/// The part of a source's config that [`poll`] reads: [`interval_field`]'s.
#[derive(Deserialize)]
struct Config {
    interval_seconds: u64,
}

/// Persisted between restarts via `FeedContext::{load,save}_state`.
#[derive(Debug, Default, Serialize, Deserialize)]
struct State {
    /// The newest post seen; a poll of a timeline that comes newest first
    /// reads back to it and no further.
    since_id: Option<u64>,
}

/// The config field for how often a timeline is polled: a number of
/// seconds, or as often as X allows ([`AUTO`], the default and the slider's
/// first position). A source polled with [`poll`] has it among its fields.
pub(super) fn interval_field() -> ConfigField {
    ConfigField::integer("interval_seconds", "Refresh (seconds)", 30, 3600)
        .default(AUTO)
        .zero("Auto")
        .slider()
        .step(30.0)
        .help(AUTO_HELP)
}

/// Polls a timeline until the feed stops: every [`interval_field`] seconds,
/// or as often as the budget of `queue` (the one `read` draws on) allows a
/// feed on auto ([`Schedule`]), it asks `read` for the posts within a
/// [`Reach`] and emits them. Posts seen before come back with fresh counts
/// and update in place.
///
/// X's rate limit is not a failure: the feed is stalled until it resets
/// ([`FeedContext::stall`]), its posts stay and polling goes on (twscrape asks X nothing while the limit lasts).
/// An error from `read` fails the task, which the supervisor restarts.
pub(super) async fn poll<F, Fut>(
    ctx: &FeedContext,
    order: Order,
    pacer: &Pacer,
    queue: Queue,
    read: F,
) -> anyhow::Result<()>
where
    F: Fn(Reach) -> Fut,
    Fut: Future<Output = anyhow::Result<SearchOutcome>>,
{
    let config: Config = ctx.config_as()?;
    let mut state: State = ctx.load_state().await?;
    let mut schedule = Schedule::new(ctx, config.interval_seconds, pacer, queue, FALLBACK);

    while schedule.tick(ctx).await {
        let reach = match order {
            Order::Newest => Reach {
                max_pages: if state.since_id.is_some() {
                    CATCH_UP_PAGES
                } else {
                    BACKLOG_PAGES
                },
                since_id: state.since_id,
            },
            Order::Ranked => Reach {
                max_pages: 1,
                since_id: None,
            },
        };

        match read(reach).await? {
            SearchOutcome::Tweets(tweets) => {
                let items: Vec<NewItem> = tweets.iter().filter_map(post::item).collect();
                ctx.emit(items).await?;
                if order == Order::Newest {
                    let newest = tweets
                        .iter()
                        .filter_map(|tweet| tweet.id.parse::<u64>().ok())
                        .max();
                    if newest > state.since_id {
                        state.since_id = newest;
                        ctx.save_state(&state).await?;
                    }
                }
            }
            SearchOutcome::RateLimited { retry_after } => {
                ctx.stall(RATE_LIMITED, retry_after);
            }
        }
    }
    Ok(())
}
