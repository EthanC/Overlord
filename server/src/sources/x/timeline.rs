//! Polling a timeline of posts on X: the whole `run` of a source whose feed
//! is one (`x_search`, `x_home`). Such a source says how its timeline is
//! ordered and how to ask X for it; [`poll`] decides when to poll and how
//! far each poll reads, stores the posts, remembers the newest and reports
//! X's rate limit.
//!
//! A post is stored as it was when read, and most never come back. One that
//! shows a broadcast or a Space that had not ended would call it live (or
//! scheduled) for good, so the feed keeps those in its saved state
//! ([`Watch`]), asks X with each poll how they stand and emits a post again
//! when its broadcast has started or ended.
//!
//! X sends a post's translation only where it has made one already, which it
//! has of few new posts. Once a poll's posts are stored, the feed asks for the
//! missing ones and emits those posts again ([`Untold`]).

use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use serde::{Deserialize, Serialize};

use super::{
    RATE_LIMITED, SearchOutcome, StatesRequest, TranslateRequest, XApi,
    pace::{AUTO, AUTO_HELP, Queue, Schedule},
    post,
    tweet::{Playing, PlayingKind, PlayingState, Tweet, Untranslated},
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
/// The most posts a feed asks X about again while their broadcast or Space
/// has not ended; past it, the ones watched longest give way.
const MAX_WATCHED: usize = 100;
/// How long a post is asked about. One whose broadcast runs on after that
/// (or was never held) is stored without a state.
const WATCHED_FOR: TimeDelta = TimeDelta::days(1);
/// The most Spaces asked in one poll how they stand, each a request to X:
/// those not asked about for the longest. Broadcasts are all asked about in
/// one.
const SPACES_A_POLL: usize = 3;
/// The most Spaces X has not told of that are asked about at once
/// (`MAX_SPACE_LOOKUPS` in `bridge.py`, which asks no more in one call), and
/// how many times a poll does so. A read asks about the Spaces of its newest
/// posts, so the top of the feed is whole when it shows; the rest fill in
/// from there down, a few at a time, other feeds taking their turn between.
const SPACES_A_ROUND: usize = 10;
const FILL_ROUNDS: usize = 10;
/// How long a Space X does not tell of is asked about: one X does not show
/// would otherwise be asked about for the day, before those it does.
const UNTOLD_FOR: TimeDelta = TimeDelta::hours(1);

/// The most posts asked about their translation at once (`MAX_TRANSLATIONS` in
/// `bridge.py`), so that other feeds take their turn between.
const TRANSLATIONS_A_ROUND: usize = 10;
/// The requests for translations (X allows 100 in 15 minutes) that feeds leave
/// for the previews of parent posts, which a reader waits for.
const TRANSLATIONS_KEPT_BACK: u32 = 20;
/// The most posts of a feed that wait for X's rate limit on translations; the
/// newest stay.
const MAX_UNTOLD: usize = 100;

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
    /// The posts stored with a broadcast or a Space that had not ended.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    watching: Vec<Watched>,
}

/// A stored post whose broadcast or Space had not ended when it was read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Watched {
    /// The post's item (its `external_id`).
    post: String,
    /// The broadcast or the Space as last told: what the stored post shows.
    playing: Playing,
    /// Since when it is watched.
    since: DateTime<Utc>,
    /// When X was last asked about it.
    asked: DateTime<Utc>,
}

/// The posts of a feed whose broadcast or Space has not ended ([`State`]'s
/// `watching`), kept current by each poll.
struct Watch<'a> {
    watching: &'a mut Vec<Watched>,
    changed: bool,
}

impl Watch<'_> {
    /// Takes in the posts a poll read: one showing a broadcast or a Space
    /// that has not ended, or holding a Space X has not told of yet, is
    /// watched from now on (or still, as it stands now), and one read again
    /// without is watched no longer.
    fn read(&mut self, tweets: &[Tweet], now: DateTime<Utc>) {
        for tweet in tweets.iter().filter(|tweet| !tweet.id.is_empty()) {
            let before = self.watching.iter().position(|w| w.post == tweet.id);
            match (post::unfinished(tweet), before) {
                (Some(playing), Some(index)) => {
                    let watched = &mut self.watching[index];
                    // Saved when it starts, not with every count of viewers.
                    self.changed |= watched.playing.state() != playing.state()
                        || watched.playing.untold() != playing.untold();
                    watched.playing = playing.clone();
                    watched.asked = now;
                }
                (Some(playing), None) => {
                    self.watching.push(Watched {
                        post: tweet.id.clone(),
                        playing: playing.clone(),
                        since: now,
                        asked: now,
                    });
                    self.changed = true;
                }
                (None, Some(index)) => {
                    self.watching.remove(index);
                    self.changed = true;
                }
                (None, None) => {}
            }
        }
    }

    /// The broadcasts and Spaces to ask X how they stand now: those `asked`
    /// before `now` (a poll that read their post has asked already), and of
    /// the Spaces the few asked about longest ago. Not the Spaces X has not
    /// told of, which [`Watch::untold`] asks about.
    fn due(&self, now: DateTime<Utc>) -> StatesRequest {
        let mut due: Vec<&Watched> = self.watching.iter().filter(|w| w.asked < now).collect();
        due.retain(|watched| !watched.playing.untold());
        due.sort_by_key(|watched| watched.asked);
        StatesRequest {
            broadcasts: ids(&due, PlayingKind::Broadcast, usize::MAX),
            spaces: ids(&due, PlayingKind::Space, SPACES_A_POLL),
        }
    }

    /// The Spaces X has not told of to ask about now, [`SPACES_A_ROUND`] at
    /// most: the newest post's before an older one's, so the top of the
    /// feed fills in first and what is far down it last. One asked about
    /// without an answer waits behind those not asked yet.
    fn untold(&self, now: DateTime<Utc>) -> StatesRequest {
        let mut due: Vec<&Watched> = self.watching.iter().filter(|w| w.asked < now).collect();
        due.retain(|watched| watched.playing.untold());
        // Posts' ids grow with time.
        let newest =
            |watched: &Watched| std::cmp::Reverse(watched.post.parse::<u64>().unwrap_or(0));
        due.sort_by_key(|watched| (watched.asked, newest(watched)));
        StatesRequest {
            broadcasts: Vec::new(),
            spaces: ids(&due, PlayingKind::Space, SPACES_A_ROUND),
        }
    }

    /// Asks X about the watched broadcasts and Spaces of `request` and emits
    /// again the posts of those that started or ended since, and of the
    /// Spaces X tells of for the first time, which show from then on. Then
    /// lets go of the ones that ended, of those watched for [`WATCHED_FOR`]
    /// (a Space X still does not tell of, for [`UNTOLD_FOR`]) and of the
    /// oldest past [`MAX_WATCHED`]; of the last two, one stored as live is
    /// stored again without a state, which nobody would correct later (one
    /// stored as scheduled says when, which stays true). What X cannot tell
    /// now waits for a later poll. Returns how many of those asked about X
    /// told of.
    async fn settle(
        &mut self,
        ctx: &FeedContext,
        api: &dyn XApi,
        now: DateTime<Utc>,
        request: StatesRequest,
    ) -> anyhow::Result<usize> {
        let mut told_of = 0;
        let mut started_or_ended: Vec<usize> = Vec::new();
        // Those whose posts were stored without them.
        let mut told_at_last: Vec<usize> = Vec::new();
        if !request.broadcasts.is_empty() || !request.spaces.is_empty() {
            // Not worth failing the feed: its posts are stored already.
            let states = match api.states(&request).await {
                Ok(states) => states,
                Err(err) => {
                    tracing::debug!(%err, "the states of broadcasts could not be asked");
                    Default::default()
                }
            };
            for (index, watched) in self.watching.iter_mut().enumerate() {
                let (asked, told) = match watched.playing.kind {
                    PlayingKind::Broadcast => (&request.broadcasts, &states.broadcasts),
                    PlayingKind::Space => (&request.spaces, &states.spaces),
                };
                if !asked.contains(&watched.playing.id) {
                    continue;
                }
                // Answered or not, the others' turn comes first now.
                watched.asked = now;
                let Some(info) = told.get(&watched.playing.id) else {
                    continue;
                };
                told_of += 1;
                let (before, untold) = (watched.playing.state(), watched.playing.untold());
                watched.playing.info = Some(info.clone());
                if let Some(host) = states.hosts.get(&watched.playing.id) {
                    watched.playing.user = Some(host.clone());
                }
                if untold {
                    told_at_last.push(index);
                }
                if untold || watched.playing.state() != before {
                    started_or_ended.push(index);
                    self.changed = true;
                }
            }
        }

        // The oldest give way, and with them the ones watched long enough.
        let mut let_go: Vec<usize> = Vec::new();
        let over = self.watching.len().saturating_sub(MAX_WATCHED);
        for (index, watched) in self.watching.iter_mut().enumerate() {
            let state = watched.playing.state();
            let ended = state == PlayingState::Ended;
            let watched_for = now - watched.since;
            let given_up = watched.playing.untold() && watched_for > UNTOLD_FOR;
            if ended || given_up || index < over || watched_for > WATCHED_FOR {
                if state == PlayingState::Live {
                    watched.playing.forget_state();
                    started_or_ended.push(index);
                }
                let_go.push(index);
            }
        }

        let mut items: Vec<NewItem> = Vec::new();
        started_or_ended.sort_unstable();
        started_or_ended.dedup();
        for index in started_or_ended {
            let watched = &self.watching[index];
            match ctx.item(&watched.post).await? {
                Some(mut item) => {
                    let missing = told_at_last.contains(&index);
                    if post::replace_playing(&mut item.payload, &watched.playing, missing) {
                        items.push(item);
                    }
                }
                // The feed holds the post no longer.
                None => let_go.push(index),
            }
        }
        if !items.is_empty() {
            ctx.emit(items).await?;
        }
        if !let_go.is_empty() {
            let mut index = 0;
            self.watching.retain(|_| {
                index += 1;
                !let_go.contains(&(index - 1))
            });
            self.changed = true;
        }
        Ok(told_of)
    }
}

/// The posts of a feed that X can translate and sent no translation with, or
/// that quote such a post: newest first, each as last read. Kept while the
/// feed runs; a post left behind by the end of that stays as it was written.
#[derive(Default)]
struct Untold(Vec<Tweet>);

impl Untold {
    /// Takes in the posts a poll read.
    fn read(&mut self, tweets: &[Tweet]) {
        self.0
            .retain(|waiting| tweets.iter().all(|tweet| tweet.id != waiting.id));
        let untold = |tweet: &&Tweet| !tweet.untranslated_posts().is_empty();
        self.0.extend(tweets.iter().filter(untold).cloned());
        // Posts' ids grow with time.
        self.0
            .sort_by_key(|tweet| std::cmp::Reverse(tweet.id.parse::<u64>().unwrap_or(0)));
        self.0.truncate(MAX_UNTOLD);
    }

    /// The posts to ask about now, from the top of the feed down.
    fn due(&self) -> Vec<Untranslated> {
        let mut due: Vec<Untranslated> = Vec::new();
        for post in self.0.iter().flat_map(Tweet::untranslated_posts) {
            if due.len() < TRANSLATIONS_A_ROUND && !due.contains(&post) {
                due.push(post);
            }
        }
        due
    }

    /// Asks X for the translations, a few at a time, and emits the posts again
    /// with theirs, until each had its turn or X's rate limit leaves the rest
    /// for a later poll. X failing at it is not worth failing the feed.
    async fn settle(&mut self, ctx: &FeedContext, api: &dyn XApi) -> anyhow::Result<()> {
        loop {
            let posts = self.due();
            if posts.is_empty() {
                return Ok(());
            }
            let request = TranslateRequest {
                posts,
                reserve: TRANSLATIONS_KEPT_BACK,
            };
            let told = match api.translate(&request).await {
                Ok(told) => told,
                Err(err) => {
                    tracing::debug!(%err, "translations could not be asked for");
                    return Ok(());
                }
            };
            let mut items: Vec<NewItem> = Vec::new();
            for tweet in &mut self.0 {
                let before = tweet.untranslated_posts().len();
                tweet.translated(&told.asked, &told.made);
                if tweet.untranslated_posts().len() < before
                    && let Some(mut item) = ctx.item(&tweet.id).await?
                    && post::translate_stored(&mut item.payload, tweet)
                {
                    items.push(item);
                }
            }
            self.0
                .retain(|tweet| !tweet.untranslated_posts().is_empty());
            if !items.is_empty() {
                ctx.emit(items).await?;
            }
            // None of these had its turn: the limit is reached.
            if !request
                .posts
                .iter()
                .any(|post| told.asked.contains(&post.id))
            {
                return Ok(());
            }
        }
    }
}

/// The ids of the broadcasts or Spaces (`kind`) of `watched`, in its order
/// and each once, `most` at most.
fn ids(watched: &[&Watched], kind: PlayingKind, most: usize) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for watched in watched.iter().filter(|w| w.playing.kind == kind) {
        if ids.len() < most && !ids.contains(&watched.playing.id) {
            ids.push(watched.playing.id.clone());
        }
    }
    ids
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
/// and update in place. `api` is what `read` asks, for its pacer and for the
/// states of the broadcasts its posts show ([`Watch`]).
///
/// X's rate limit is not a failure: the feed is stalled until it resets
/// ([`FeedContext::stall`]), its posts stay and polling goes on (twscrape asks X nothing while the limit lasts).
/// An error from `read` fails the task, which the supervisor restarts.
pub(super) async fn poll<F, Fut>(
    ctx: &FeedContext,
    order: Order,
    api: &dyn XApi,
    queue: Queue,
    read: F,
) -> anyhow::Result<()>
where
    F: Fn(Reach) -> Fut,
    Fut: Future<Output = anyhow::Result<SearchOutcome>>,
{
    let config: Config = ctx.config_as()?;
    let mut state: State = ctx.load_state().await?;
    let pacer = api.pacer();
    let mut untold = Untold::default();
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
                let now = Utc::now();
                let mut watch = Watch {
                    watching: &mut state.watching,
                    changed: false,
                };
                watch.read(&tweets, now);
                let request = watch.due(now);
                watch.settle(ctx, api, now, request).await?;
                let mut save = watch.changed;
                if order == Order::Newest {
                    let newest = tweets
                        .iter()
                        .filter_map(|tweet| tweet.id.parse::<u64>().ok())
                        .max();
                    if newest > state.since_id {
                        state.since_id = newest;
                        save = true;
                    }
                }
                if save {
                    ctx.save_state(&state).await?;
                }
                // Before the Spaces, whose links leave the translations too.
                untold.read(&tweets);
                // The posts wait where no dashboard shows any.
                if ctx.is_translated().await? {
                    untold.settle(ctx, api).await?;
                }
                // The Spaces X has not told of, from the top of the feed
                // down, until all are told of or X tells of none (its
                // limit, or Spaces it does not show).
                for _ in 0..FILL_ROUNDS {
                    let now = Utc::now();
                    let mut watch = Watch {
                        watching: &mut state.watching,
                        changed: false,
                    };
                    let request = watch.untold(now);
                    if request.spaces.is_empty() {
                        break;
                    }
                    let told_of = watch.settle(ctx, api, now, request).await?;
                    if watch.changed {
                        ctx.save_state(&state).await?;
                    }
                    if told_of == 0 {
                        break;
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
