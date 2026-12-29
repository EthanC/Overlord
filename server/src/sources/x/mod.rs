//! X (Twitter) sources. Every request to X is made by
//! [twscrape](https://github.com/vladkens/twscrape), a Python library that
//! runs in the server's embedded interpreter ([`crate::python`]); Overlord
//! builds no X request itself.
//!
//! ```text
//! x_search ─┐
//! x_home   ─┼▶ XApi ─▶ TwscrapeApi ─▶ PyRuntime ─▶ bridge.py ─▶ twscrape ─▶ X
//! x_trends ─┘  (faked in tests)       JSON string in, JSON string out
//! ```
//!
//! There is one source per kind of query, each with its own config form:
//! [`XSearchSource`] (`x_search`) and [`XHomeSource`] (`x_home`), feeds of
//! posts, and [`XTrendsSource`] (`x_trends`), a list of what is trending. The feed sources share the
//! [`XApi`] seam, the [`XPost`] payload and its mapping from twscrape's models
//! ([`tweet`], [`post`], [`text`]), and the web renderer
//! (`web/src/lib/sources/x/XItem.svelte`), and they poll alike
//! ([`timeline::poll`]). To add a kind of query: a function in `bridge.py`, a
//! method on [`XApi`], a `Source` beside `search.rs` (polled with
//! [`timeline::poll`] if it is a timeline of posts) registered in
//! `SourceRegistry::builtin`, and `web/src/lib/sources/<id>/index.ts`
//! (pointing at `XItem` for posts).
//!
//! The account comes from `X_COOKIES` (the `auth_token` and `ct0` cookies of
//! a logged-in browser session). twscrape keeps it, with the account's rate
//! limits, in a SQLite file; Overlord puts that in the temporary directory
//! and rebuilds it from `X_COOKIES` at every start.

mod article;
pub mod hashflags;
mod home;
mod image;
pub mod pace;
pub mod parent;
mod places;
pub mod post;
pub mod profile;
mod query;
mod search;
pub mod stock;
pub mod stream;
mod text;
mod timeline;
pub mod trends;
pub mod tweet;

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};

use anyhow::{Context, bail};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::OnceCell;

pub use home::{HomeTimeline, XHomeSource};
pub use pace::{Budget, Pacer, Queue};
pub use parent::XPosts;
pub use post::{XMetrics, XPost};
pub use profile::XProfiles;
pub use search::XSearchSource;
pub use stock::XStocks;
pub use stream::XStreams;
pub use trends::{Trend, TrendCategory, XTrendsSource};
pub use tweet::Tweet;

use hashflags::Hashflags;

use crate::{
    config::Secret,
    python::{PyModuleHandle, PyRuntime},
    sources::{
        FeedPost, FeedProfile, StockQuote,
        kept::{Kept, Known},
        stock_symbol,
    },
};

const BRIDGE: &str = include_str!("bridge.py");
const INIT_TIMEOUT: Duration = Duration::from_secs(30);
/// A search reads up to a few pages, each a request to X.
const SEARCH_TIMEOUT: Duration = Duration::from_secs(120);
/// The home timeline reads pages as a search does.
const HOME_TIMEOUT: Duration = SEARCH_TIMEOUT;
/// Trends are one request.
const TRENDS_TIMEOUT: Duration = Duration::from_secs(60);
/// The states of broadcasts are one request, and one more for each Space.
const STATES_TIMEOUT: Duration = Duration::from_secs(60);
/// Translations are a few requests at a time.
const TRANSLATE_TIMEOUT: Duration = Duration::from_secs(60);
/// Where a broadcast plays from is one request, which a browser waits for.
const STREAM_TIMEOUT: Duration = Duration::from_secs(30);
/// How long the answer to where a media key plays from is kept: playing a
/// video asks more than once (the tile's player, the viewer's, a browser's
/// second request), and the address X gives works for longer than this.
const STREAM_KEPT: Duration = Duration::from_secs(60);
/// The most such answers kept.
const MAX_STREAMS_KEPT: usize = 200;
/// What an asset trades at is one request, which a stock card waits for.
const STOCK_TIMEOUT: Duration = Duration::from_secs(30);
/// How long what an asset trades at is kept: every card naming it, in every
/// feed and tab, shows the same answer meanwhile. X allows 50 such requests in
/// 15 minutes, so this is what lets a dashboard show more than a few assets.
const STOCK_KEPT: Duration = Duration::from_secs(5 * 60);
/// The most assets it is kept of.
const MAX_STOCKS_KEPT: usize = 500;
/// Who an account is is one request, which a profile preview waits for.
const PROFILE_TIMEOUT: Duration = Duration::from_secs(30);
/// How long who an account is is kept: a bio and a follower count change
/// little meanwhile, and a name is rested on more than once.
const PROFILE_KEPT: Duration = Duration::from_secs(15 * 60);
/// The most accounts it is kept of.
const MAX_PROFILES_KEPT: usize = 500;
/// A post by its id is one request, and one for its translation, which the
/// preview of a parent post waits for.
const POST_TIMEOUT: Duration = Duration::from_secs(75);
/// Whether posts are still on X is one request.
const STANDING_TIMEOUT: Duration = Duration::from_secs(30);
/// How long such a post is kept: many posts reply to the same one, and its
/// text does not change.
const POST_KEPT: Duration = Duration::from_secs(15 * 60);
/// The most such posts kept.
const MAX_POSTS_KEPT: usize = 500;

/// X's hashflags are one request, which the read of posts after it waits for.
const HASHFLAGS_TIMEOUT: Duration = Duration::from_secs(20);
/// How long the list is kept: as long as X tells its own client to keep it.
const HASHFLAGS_KEPT: Duration = Duration::from_secs(30 * 60);
/// How long until it is asked for again when that failed.
const HASHFLAGS_RETRY: Duration = Duration::from_secs(5 * 60);

/// The tab of X's search results to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all(deserialize = "lowercase"))]
pub enum Product {
    /// Newest first.
    Latest,
    /// X's pick of popular posts, in no order of time.
    Top,
}

/// A search, as `bridge.py` takes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchRequest {
    /// X's search syntax, passed on as typed.
    pub query: String,
    pub product: Product,
    /// The most pages to read; each is a request to X and holds about 20 posts.
    pub max_pages: u32,
    /// The newest post already seen: reading stops after the page that
    /// reaches it.
    pub since_id: Option<u64>,
}

/// A read of the account's home timeline, as `bridge.py` takes it. Pages are
/// read as for a [`SearchRequest`]; the outcome is a [`SearchOutcome`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HomeRequest {
    pub timeline: HomeTimeline,
    /// The most pages to read; each is a request to X and holds about 20 posts.
    pub max_pages: u32,
    /// The newest post already seen: reading stops after the page that
    /// reaches it.
    pub since_id: Option<u64>,
}

/// What a search or a read of the home timeline found.
#[derive(Debug, Clone, PartialEq)]
pub enum SearchOutcome {
    /// The posts found, in no particular order.
    Tweets(Vec<Tweet>),
    /// X's rate limit holds the account, for about `retry_after` if known.
    RateLimited { retry_after: Option<Duration> },
}

/// A list of trends, as `bridge.py` takes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TrendsRequest {
    /// The Explore tab to read, unless there is a `place`.
    pub category: TrendCategory,
    /// A place's WOEID: its top trends instead of a tab.
    pub place: Option<u32>,
}

impl TrendsRequest {
    /// The queue whose budget the request draws on: a place's trends have
    /// their own.
    pub fn queue(&self) -> Queue {
        match self.place {
            Some(_) => Queue::PlaceTrends,
            None => Queue::Trends,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TrendsOutcome {
    /// The trends, in X's order.
    Trends(Vec<Trend>),
    /// X's rate limit holds the account, for about `retry_after` if known.
    RateLimited { retry_after: Option<Duration> },
}

/// The broadcasts and Spaces to ask the state of, by X's ids of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct StatesRequest {
    pub broadcasts: Vec<String>,
    pub spaces: Vec<String>,
}

/// What X says of the broadcasts and Spaces asked about, by their ids. One
/// X did not tell of (unknown to it, or its rate limit) is left out.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct States {
    pub broadcasts: HashMap<String, tweet::PlayingInfo>,
    pub spaces: HashMap<String, tweet::PlayingInfo>,
    /// Whose each Space is, where X said: what a post read before X had
    /// told of its Space needs to show it.
    pub hosts: HashMap<String, tweet::User>,
}

/// Posts X can translate and sent no translation with, to ask it for theirs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TranslateRequest {
    /// In the order to ask in: the ones past what a call asks, or X's rate
    /// limit allows, are left.
    pub posts: Vec<tweet::Untranslated>,
    /// The requests of X's rate limit to leave for others.
    pub reserve: u32,
}

/// What came of asking X for translations.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Translations {
    /// The posts that had their turn, by id, whatever came of it. One that is
    /// not among them can be asked about later.
    pub asked: Vec<String>,
    /// The translations X made, by post id.
    pub made: HashMap<String, tweet::Translation>,
}

/// Where a broadcast or a Space plays from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamOutcome {
    /// The address of its stream (an HLS playlist) as it is now.
    Stream(String),
    /// Nothing plays: not started, ended without a replay, or gone.
    Missing,
    /// X's rate limit holds the account, for about `retry_after` if known.
    RateLimited { retry_after: Option<Duration> },
}

/// What an asset trades at.
#[derive(Debug, Clone, PartialEq)]
pub enum StockOutcome {
    Quote(StockQuote),
    /// X knows no asset by the symbol, or nothing of what it trades at.
    Missing,
    /// X's rate limit holds the account, for about `retry_after` if known.
    RateLimited {
        retry_after: Option<Duration>,
    },
}

/// Who an account is.
#[derive(Debug, Clone, PartialEq)]
pub enum ProfileOutcome {
    Profile(Box<FeedProfile>),
    /// X shows no account by the handle: none has it, or it is suspended.
    Missing,
    /// X's rate limit holds the account, for about `retry_after` if known.
    RateLimited {
        retry_after: Option<Duration>,
    },
}

/// A post asked for by its id.
#[derive(Debug, Clone, PartialEq)]
pub enum PostOutcome {
    Post(Box<FeedPost>),
    /// X shows no post by the id: deleted, or its author's account is
    /// protected, suspended or gone.
    Missing,
    /// X's rate limit holds the account, for about `retry_after` if known.
    RateLimited {
        retry_after: Option<Duration>,
    },
}

/// What the X sources ask of X. [`TwscrapeApi`] is the real one; tests use a
/// fake. Each method fails when X cannot be asked at all: no cookies, a
/// rejected session, twscrape missing, a network error.
#[async_trait]
pub trait XApi: Send + Sync + 'static {
    async fn search(&self, request: &SearchRequest) -> anyhow::Result<SearchOutcome>;

    async fn home(&self, request: &HomeRequest) -> anyhow::Result<SearchOutcome>;

    async fn trends(&self, request: &TrendsRequest) -> anyhow::Result<TrendsOutcome>;

    /// How the broadcasts and Spaces of posts stored earlier stand now
    /// ([`timeline`] asks while they have not ended).
    async fn states(&self, request: &StatesRequest) -> anyhow::Result<States>;

    /// X's translations of posts it sent none with ([`timeline`] asks once
    /// they are stored). X's rate limit is no failure: posts are left.
    async fn translate(&self, request: &TranslateRequest) -> anyhow::Result<Translations>;

    /// Where the broadcast or the Space with `media_key` plays from now
    /// ([`stream`]).
    async fn stream(&self, media_key: &str) -> anyhow::Result<StreamOutcome>;

    /// What the asset with the ticker `symbol` trades at now ([`stock`]):
    /// the price and the chart of a post's stock card, asked when the card
    /// is shown.
    async fn stock(&self, symbol: &str) -> anyhow::Result<StockOutcome>;

    /// Who the account with `handle` is ([`profile`]): what a profile
    /// preview shows, asked when it opens.
    async fn profile(&self, handle: &str) -> anyhow::Result<ProfileOutcome>;

    /// The post with `id` ([`parent`]): what the preview of the post another
    /// one replies to shows, asked when it opens. With `translate`, X is asked
    /// for the translation it did not send with it, too.
    async fn post(&self, id: &str, translate: bool) -> anyhow::Result<PostOutcome>;

    /// Whether X still has the posts `ids`, by id: `false` for one that was
    /// deleted ([`timeline`] asks about the posts its feed holds). One X does
    /// not tell this of (held back for another reason, past what one request
    /// asks, its rate limit) is left out.
    async fn standing(&self, ids: &[String]) -> anyhow::Result<HashMap<String, bool>>;

    /// Paces the feeds that refresh as often as X allows ([`pace`]). The
    /// methods above tell it what X says of its rate limits: the budget that
    /// comes with a reply ([`Pacer::report`]), and a rate limit met
    /// ([`Pacer::exhausted`]).
    fn pacer(&self) -> &Pacer;
}

/// [`XApi`] through twscrape. Python starts with the first request.
pub struct TwscrapeApi {
    cookies: Option<Secret>,
    /// Directories of Python packages (`OVERLORD_PYTHON_PATH`).
    site_dirs: Vec<PathBuf>,
    /// The directory of twscrape's accounts database, which holds the session
    /// cookies. Nothing else may live in it: see [`prepare_dir`].
    dir: PathBuf,
    bridge: OnceCell<Bridge>,
    /// Held while X is asked: one request at a time, in the order they were
    /// made, since the account serves one at a time (`bridge.py` holds a lock
    /// of its own). A request that waits here for its turn uses no thread and
    /// none of its timeout, so many X feeds polling at once (as at startup)
    /// do not time each other out.
    turn: tokio::sync::Mutex<()>,
    pacer: Pacer,
    /// Where media keys played from when last asked ([`STREAM_KEPT`]).
    streams: Mutex<HashMap<String, (Instant, StreamOutcome)>>,
    /// What assets traded at when last asked ([`STOCK_KEPT`]), by symbol.
    stocks: Kept<StockOutcome>,
    /// Who accounts are ([`PROFILE_KEPT`]), by handle in lowercase.
    profiles: Kept<ProfileOutcome>,
    /// The posts asked for by their id ([`POST_KEPT`]), by it and
    /// whether a translation was asked for.
    parents: Kept<PostOutcome>,
    /// X's hashflags as last read ([`TwscrapeApi::refresh_hashflags`]).
    hashflags: Mutex<Hashflags>,
    /// When they are read again; held while they are, so that the reads of
    /// posts that start together cost one request and all have them.
    hashflags_due: tokio::sync::Mutex<Option<Instant>>,
}

struct Bridge {
    runtime: &'static PyRuntime,
    module: PyModuleHandle,
}

impl TwscrapeApi {
    pub fn new(cookies: Option<Secret>, site_dirs: Vec<PathBuf>) -> Self {
        Self {
            cookies,
            site_dirs,
            dir: std::env::temp_dir().join("overlord-x"),
            bridge: OnceCell::new(),
            turn: tokio::sync::Mutex::new(()),
            pacer: Pacer::new(pace::JITTER),
            streams: Mutex::default(),
            stocks: Kept::new(STOCK_KEPT, MAX_STOCKS_KEPT),
            profiles: Kept::new(PROFILE_KEPT, MAX_PROFILES_KEPT),
            parents: Kept::new(POST_KEPT, MAX_POSTS_KEPT),
            hashflags: Mutex::default(),
            hashflags_due: tokio::sync::Mutex::default(),
        }
    }

    /// Keeps twscrape's accounts database in the directory `dir` instead of
    /// the default one. The directory must be for this alone: it is deleted,
    /// with everything in it, and made anew at every start.
    pub fn with_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.dir = dir.into();
        self
    }

    /// The bridge, ready to search. A failed start is tried again by the
    /// next request.
    async fn bridge(&self) -> anyhow::Result<&Bridge> {
        self.bridge
            .get_or_try_init(|| async {
                let Some(cookies) = &self.cookies else {
                    bail!(
                        "X_COOKIES is not set: give Overlord the auth_token and ct0 cookies of \
                         an X session (see README.md)"
                    );
                };
                let site_dirs = self.site_dirs.clone();
                let (runtime, module) = tokio::task::spawn_blocking(move || {
                    let runtime = PyRuntime::global(&site_dirs)?;
                    let module = runtime.load("overlord_x_bridge", "bridge.py", BRIDGE)?;
                    anyhow::Ok((runtime, module))
                })
                .await
                .context("starting Python panicked")??;

                prepare_dir(&self.dir).await?;
                let args = json!({
                    "db": self.dir.join("accounts.db").to_string_lossy(),
                    "cookies": cookies.expose(),
                })
                .to_string();
                runtime
                    .call(&module, "init", args, INIT_TIMEOUT)
                    .await
                    .context("setting up twscrape with X_COOKIES")?;
                Ok(Bridge { runtime, module })
            })
            .await
    }

    /// Calls `function` of `bridge.py` with `request`, once it is its turn.
    /// `doing` says what the call is for, should it fail.
    async fn ask(
        &self,
        function: &'static str,
        request: &impl Serialize,
        timeout: Duration,
        doing: &'static str,
    ) -> anyhow::Result<String> {
        let bridge = self.bridge().await?;
        let argument = serde_json::to_string(request)?;
        let _turn = self.turn.lock().await;
        bridge
            .runtime
            .call(&bridge.module, function, argument, timeout)
            .await
            .context(doing)
    }

    /// Tells the pacer what a reply says of `queue`'s rate limit: that it
    /// was met, for about `limited` if known, or else the budget X told.
    fn heard(&self, queue: Queue, budget: Option<Budget>, limited: Option<Option<Duration>>) {
        match (limited, budget) {
            (Some(retry_after), _) => self.pacer.exhausted(queue, retry_after),
            (None, Some(budget)) => self.pacer.report(queue, budget),
            (None, None) => {}
        }
    }

    /// Reads X's hashflags unless the ones held are fresh: before posts and
    /// trends are read, which show them. Profiles and parent posts, which a
    /// reader waits for, take the ones held; a feed has read some by then. A
    /// failure costs the pictures alone: the ones held stay (each says when it
    /// ends), and X is asked again after [`HASHFLAGS_RETRY`]. It fails only
    /// where nothing can be asked of X.
    async fn refresh_hashflags(&self) -> anyhow::Result<()> {
        self.bridge().await?;
        let mut due = self.hashflags_due.lock().await;
        if due.is_some_and(|due| Instant::now() < due) {
            return Ok(());
        }
        let doing = "reading X's hashflags";
        let read = self
            .ask("hashflags", &json!({}), HASHFLAGS_TIMEOUT, doing)
            .await
            .and_then(|reply| read_hashflags_reply(&reply));
        let wait = match read {
            Ok(hashflags) => {
                *self.hashflags.lock().unwrap() = hashflags;
                HASHFLAGS_KEPT
            }
            Err(err) => {
                tracing::warn!("{err:#}");
                HASHFLAGS_RETRY
            }
        };
        *due = Some(Instant::now() + wait);
        Ok(())
    }

    /// X's hashflags as last read.
    fn hashflags(&self) -> Hashflags {
        self.hashflags.lock().unwrap().clone()
    }

    /// Reads the reply to a read of posts on `queue`.
    fn posts(&self, queue: Queue, reply: &str) -> anyhow::Result<SearchOutcome> {
        let (mut outcome, budget) = read_search_reply(reply)?;
        if let SearchOutcome::Tweets(tweets) = &mut outcome {
            let hashflags = self.hashflags();
            for tweet in tweets {
                tweet.attach_hashflags(&hashflags);
            }
        }
        let limited = match &outcome {
            SearchOutcome::RateLimited { retry_after } => Some(*retry_after),
            SearchOutcome::Tweets(_) => None,
        };
        self.heard(queue, budget, limited);
        Ok(outcome)
    }
}

#[async_trait]
impl XApi for TwscrapeApi {
    async fn search(&self, request: &SearchRequest) -> anyhow::Result<SearchOutcome> {
        self.refresh_hashflags().await?;
        let reply = self
            .ask("search", request, SEARCH_TIMEOUT, "searching X")
            .await?;
        self.posts(Queue::Search, &reply)
    }

    async fn home(&self, request: &HomeRequest) -> anyhow::Result<SearchOutcome> {
        self.refresh_hashflags().await?;
        let doing = "reading the home timeline on X";
        let reply = self.ask("home", request, HOME_TIMEOUT, doing).await?;
        self.posts(request.timeline.queue(), &reply)
    }

    async fn trends(&self, request: &TrendsRequest) -> anyhow::Result<TrendsOutcome> {
        self.refresh_hashflags().await?;
        let doing = "reading X's trends";
        let reply = self.ask("trends", request, TRENDS_TIMEOUT, doing).await?;
        let (mut outcome, budget) = read_trends_reply(&reply)?;
        if let TrendsOutcome::Trends(trends) = &mut outcome {
            let hashflags = self.hashflags();
            for trend in trends {
                trend.attach_hashflags(&hashflags);
            }
        }
        let limited = match &outcome {
            TrendsOutcome::RateLimited { retry_after } => Some(*retry_after),
            TrendsOutcome::Trends(_) => None,
        };
        self.heard(request.queue(), budget, limited);
        Ok(outcome)
    }

    async fn states(&self, request: &StatesRequest) -> anyhow::Result<States> {
        let doing = "asking X how broadcasts stand";
        let reply = self.ask("states", request, STATES_TIMEOUT, doing).await?;
        read_states_reply(&reply)
    }

    async fn translate(&self, request: &TranslateRequest) -> anyhow::Result<Translations> {
        let doing = "asking X to translate posts";
        let reply = self
            .ask("translate", request, TRANSLATE_TIMEOUT, doing)
            .await?;
        read_translate_reply(&reply)
    }

    async fn stream(&self, media_key: &str) -> anyhow::Result<StreamOutcome> {
        if !stream::is_key(media_key) {
            return Ok(StreamOutcome::Missing);
        }
        if let Some((at, outcome)) = self.streams.lock().unwrap().get(media_key)
            && at.elapsed() < STREAM_KEPT
        {
            return Ok(outcome.clone());
        }
        let request = json!({ "media_key": media_key });
        let doing = "asking X where a broadcast plays from";
        let reply = self.ask("stream", &request, STREAM_TIMEOUT, doing).await?;
        let outcome = read_stream_reply(&reply)?;
        // A rate limit is asked about again; that nothing plays is kept too,
        // since X makes twscrape try three times to hear it.
        if !matches!(outcome, StreamOutcome::RateLimited { .. }) {
            let mut streams = self.streams.lock().unwrap();
            streams.retain(|_, (at, _)| at.elapsed() < STREAM_KEPT);
            if streams.len() < MAX_STREAMS_KEPT {
                streams.insert(media_key.to_owned(), (Instant::now(), outcome.clone()));
            }
        }
        Ok(outcome)
    }

    async fn stock(&self, symbol: &str) -> anyhow::Result<StockOutcome> {
        let Some(symbol) = stock_symbol(symbol) else {
            return Ok(StockOutcome::Missing);
        };
        let known = |known| match known {
            Known::Answer(outcome) => outcome,
            Known::Held(wait) => StockOutcome::RateLimited {
                retry_after: Some(wait),
            },
        };
        if let Some(kept) = self.stocks.known(&symbol) {
            return Ok(known(kept));
        }
        let _asking = self.stocks.turn().await;
        // Another card may have asked the same while this one waited.
        if let Some(kept) = self.stocks.known(&symbol) {
            return Ok(known(kept));
        }
        let request = json!({ "symbol": symbol });
        let doing = "asking X what an asset trades at";
        let reply = self.ask("stock", &request, STOCK_TIMEOUT, doing).await?;
        let outcome = read_stock_reply(&reply)?;
        match &outcome {
            StockOutcome::RateLimited { retry_after } => self.stocks.hold(*retry_after),
            // That X knows no such asset is kept too.
            StockOutcome::Quote(_) | StockOutcome::Missing => {
                self.stocks.keep(symbol, outcome.clone());
            }
        }
        Ok(outcome)
    }

    async fn profile(&self, handle: &str) -> anyhow::Result<ProfileOutcome> {
        let Some(handle) = profile::x_handle(handle) else {
            return Ok(ProfileOutcome::Missing);
        };
        // X's handles are the same in any case.
        let key = handle.to_ascii_lowercase();
        if let Some(Known::Answer(outcome)) = self.profiles.known(&key) {
            return Ok(outcome);
        }
        let request = json!({ "handle": handle });
        // The posts read lately told of their authors: that costs no request,
        // so it waits for no turn (a poll's may be long) and no rate limit.
        let doing = "looking up an account of X";
        let bridge = self.bridge().await?;
        let reply = bridge
            .runtime
            .call(
                &bridge.module,
                "known_profile",
                request.to_string(),
                PROFILE_TIMEOUT,
            )
            .await
            .context(doing)?;
        let mut outcome = read_profile_reply(&reply, &self.hashflags())?;
        if outcome == ProfileOutcome::Missing {
            let _asking = self.profiles.turn().await;
            // Another card may have asked the same while this one waited.
            match self.profiles.known(&key) {
                Some(Known::Answer(outcome)) => return Ok(outcome),
                Some(Known::Held(wait)) => {
                    return Ok(ProfileOutcome::RateLimited {
                        retry_after: Some(wait),
                    });
                }
                None => {}
            }
            let reply = self
                .ask("profile", &request, PROFILE_TIMEOUT, doing)
                .await?;
            outcome = read_profile_reply(&reply, &self.hashflags())?;
        }
        match &outcome {
            ProfileOutcome::RateLimited { retry_after } => self.profiles.hold(*retry_after),
            // That X shows no such account is kept too.
            ProfileOutcome::Profile(_) | ProfileOutcome::Missing => {
                self.profiles.keep(key, outcome.clone());
            }
        }
        Ok(outcome)
    }

    async fn post(&self, id: &str, translate: bool) -> anyhow::Result<PostOutcome> {
        if !parent::is_id(id) {
            return Ok(PostOutcome::Missing);
        }
        let known = |known| match known {
            Known::Answer(outcome) => outcome,
            Known::Held(wait) => PostOutcome::RateLimited {
                retry_after: Some(wait),
            },
        };
        let key = if translate {
            format!("{id} translated")
        } else {
            id.to_owned()
        };
        if let Some(kept) = self.parents.known(&key) {
            return Ok(known(kept));
        }
        let _asking = self.parents.turn().await;
        // Another card may have asked the same while this one waited.
        if let Some(kept) = self.parents.known(&key) {
            return Ok(known(kept));
        }
        let request = json!({ "id": id, "translate": translate });
        let doing = "asking X for a post";
        let reply = self.ask("post", &request, POST_TIMEOUT, doing).await?;
        let outcome = read_post_reply(&reply, &self.hashflags())?;
        match &outcome {
            PostOutcome::RateLimited { retry_after } => self.parents.hold(*retry_after),
            // That X shows no such post is kept too.
            PostOutcome::Post(_) | PostOutcome::Missing => {
                self.parents.keep(key, outcome.clone());
            }
        }
        Ok(outcome)
    }

    async fn standing(&self, ids: &[String]) -> anyhow::Result<HashMap<String, bool>> {
        let request = json!({ "ids": ids });
        let doing = "asking X which posts were deleted";
        let reply = self
            .ask("standing", &request, STANDING_TIMEOUT, doing)
            .await?;
        read_standing_reply(&reply)
    }

    fn pacer(&self) -> &Pacer {
        &self.pacer
    }
}

/// An empty directory for twscrape's database, private to this user: the file
/// holds the session cookies. It is made anew every time. What is at `dir` is
/// deleted first (a link, not what it leads to): the database of an earlier
/// run, and with it a lock on the account that a killed process never
/// released. Then the directory is created, which fails if it exists, so the
/// one in use is always one this process made, with its mode. A directory
/// that was there already is never trusted, since the temporary directory is
/// often shared and anyone may have made it: where it cannot be deleted
/// (another user's, in a sticky `/tmp`), this fails rather than write the
/// cookies into it.
async fn prepare_dir(dir: &std::path::Path) -> anyhow::Result<()> {
    if let Some(parent) = dir.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    match tokio::fs::remove_dir_all(dir).await {
        Ok(()) => {}
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(err).with_context(|| format!("resetting {}", dir.display())),
    }
    let mut builder = tokio::fs::DirBuilder::new();
    // Not recursive: that would accept a directory that is there already.
    builder.recursive(false);
    #[cfg(unix)]
    builder.mode(0o700);
    builder
        .create(dir)
        .await
        .with_context(|| format!("creating {}", dir.display()))
}

/// What `bridge.py`'s `search`, `home` and `post` return.
#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum SearchReply {
    Ok(Box<Found>),
    RateLimited { retry_after: Option<f64> },
    Unauthorized { message: Option<String> },
}

/// What a read of posts found: the posts, and beside them what twscrape's
/// models leave out of them.
#[derive(Deserialize)]
struct Found {
    tweets: Vec<Value>,
    /// Profiles of the people the posts reply to, by user id.
    #[serde(default)]
    users: HashMap<String, Value>,
    /// The posts that quoted posts quote in turn, by post id, where X
    /// sent only the id with the quoted post.
    #[serde(default)]
    quotes: HashMap<String, Value>,
    /// What twscrape leaves out of the posts' polls (each choice's
    /// picture, and when voting ends), by post id.
    #[serde(default)]
    polls: HashMap<String, Value>,
    /// The broadcasts and Spaces the posts' cards are for, by post id.
    #[serde(default)]
    broadcasts: HashMap<String, Value>,
    /// X's translations of the posts' texts, by post id, where X sent one
    /// with the post.
    #[serde(default)]
    translations: HashMap<String, Value>,
    /// The languages of the posts X can translate and sent no translation
    /// with, by post id.
    #[serde(default)]
    untranslated: HashMap<String, String>,
    /// The assets the posts' cashtags name, by post id.
    #[serde(default)]
    stocks: HashMap<String, Value>,
    /// The labels X shows beside the names of the posts' authors (the
    /// organization an account belongs to), by user id.
    #[serde(default)]
    affiliations: HashMap<String, Value>,
    /// What X says is disclosed about the posts (made with AI, paid for), by
    /// post id.
    #[serde(default)]
    disclosures: HashMap<String, Value>,
    /// The accounts tagged in the posts' pictures and videos, by post id.
    #[serde(default)]
    tagged: HashMap<String, Value>,
    /// The posts that are entries of their own in the timeline read.
    #[serde(default)]
    listed: HashSet<String>,
    /// The rate limit of the queue read, as X last told it.
    #[serde(default)]
    budget: Option<Value>,
}

/// Reads `bridge.py`'s reply to `search` or `home`: what was found, and the
/// queue's budget if X told it.
fn read_search_reply(reply: &str) -> anyhow::Result<(SearchOutcome, Option<Budget>)> {
    match serde_json::from_str(reply).context("reading the X bridge's reply")? {
        SearchReply::Ok(found) => {
            let Found {
                tweets,
                users,
                quotes,
                polls,
                broadcasts,
                translations,
                untranslated,
                stocks,
                affiliations,
                disclosures,
                tagged,
                listed,
                budget,
            } = *found;
            // A profile that cannot be read leaves only its picture out.
            let profiles: HashMap<String, tweet::User> = users
                .into_iter()
                .filter_map(|(id, value)| Some((id, serde_json::from_value(value).ok()?)))
                .collect();
            // And such a post only itself, from the quoted post it is in.
            let quotes: HashMap<String, Tweet> = quotes
                .into_iter()
                .filter_map(|(id, value)| Some((id, serde_json::from_value(value).ok()?)))
                .collect();
            // And such a poll only its pictures and its end.
            let polls: HashMap<String, tweet::PollExtras> = polls
                .into_iter()
                .filter_map(|(id, value)| Some((id, serde_json::from_value(value).ok()?)))
                .collect();
            // And such a broadcast only its card.
            let playing: HashMap<String, tweet::Playing> = broadcasts
                .into_iter()
                .filter_map(|(id, value)| {
                    let mut playing: tweet::Playing = serde_json::from_value(value).ok()?;
                    playing
                        .card
                        .retain(|key, _| tweet::PLAYING_CARD_KEYS.contains(&key.as_str()));
                    Some((id, playing))
                })
                .collect();
            // And such a translation only itself: the post shows as written.
            let translations = read_translations(translations);
            // And such a list of assets only the post's stock card.
            let stocks: HashMap<String, Vec<tweet::Stock>> = stocks
                .into_iter()
                .filter_map(|(id, value)| Some((id, serde_json::from_value(value).ok()?)))
                .collect();
            // And such a label only the author's badge.
            let affiliations: HashMap<String, tweet::Affiliation> = affiliations
                .into_iter()
                .filter_map(|(id, value)| Some((id, serde_json::from_value(value).ok()?)))
                .collect();
            // And such a disclosure only itself.
            let disclosures: HashMap<String, tweet::Disclosure> = disclosures
                .into_iter()
                .filter_map(|(id, value)| Some((id, serde_json::from_value(value).ok()?)))
                .collect();
            // And such a list of tagged accounts only itself.
            let tagged: HashMap<String, Vec<tweet::Tagged>> = tagged
                .into_iter()
                .filter_map(|(id, value)| Some((id, serde_json::from_value(value).ok()?)))
                .collect();
            let tweets = tweets
                .into_iter()
                .filter_map(|value| match serde_json::from_value::<Tweet>(value) {
                    Ok(mut tweet) => {
                        tweet.attach_reply_profiles(&profiles);
                        tweet.attach_nested_quotes(&quotes);
                        tweet.attach_poll_extras(&polls);
                        tweet.attach_playing(&playing);
                        tweet.attach_translations(&translations);
                        tweet.attach_untranslated(&untranslated);
                        tweet.attach_stocks(&stocks);
                        tweet.attach_affiliations(&affiliations);
                        tweet.attach_disclosures(&disclosures);
                        tweet.attach_tagged(&tagged);
                        tweet.listed = listed.contains(&tweet.id);
                        Some(tweet)
                    }
                    Err(err) => {
                        // One odd post must not cost the rest.
                        tracing::warn!(%err, "skipping a post that could not be read");
                        None
                    }
                })
                .collect();
            Ok((SearchOutcome::Tweets(tweets), read_budget(budget)))
        }
        SearchReply::RateLimited { retry_after } => Ok((
            SearchOutcome::RateLimited {
                retry_after: retry_wait(retry_after),
            },
            None,
        )),
        SearchReply::Unauthorized { message } => Err(rejected(message)),
    }
}

/// X's translations as `bridge.py` passes them on, by post id, without those
/// that cannot be read.
fn read_translations(told: HashMap<String, Value>) -> HashMap<String, tweet::Translation> {
    told.into_iter()
        .filter_map(|(id, value)| Some((id, serde_json::from_value(value).ok()?)))
        .collect()
}

/// Reads `bridge.py`'s reply to `translate`.
fn read_translate_reply(reply: &str) -> anyhow::Result<Translations> {
    #[derive(Deserialize)]
    struct Reply {
        translations: HashMap<String, Value>,
        asked: Vec<String>,
    }
    let Reply {
        translations,
        asked,
    } = serde_json::from_str(reply).context("reading the X bridge's reply")?;
    Ok(Translations {
        asked,
        made: read_translations(translations),
    })
}

/// Reads `bridge.py`'s reply to `post`: a search that found that post, or none.
fn read_post_reply(reply: &str, hashflags: &Hashflags) -> anyhow::Result<PostOutcome> {
    Ok(match read_search_reply(reply)?.0 {
        SearchOutcome::Tweets(mut tweets) => {
            let post = tweets.first_mut().and_then(|tweet| {
                tweet.attach_hashflags(hashflags);
                parent::post(tweet)
            });
            match post {
                Some(post) => PostOutcome::Post(Box::new(post)),
                None => PostOutcome::Missing,
            }
        }
        SearchOutcome::RateLimited { retry_after } => PostOutcome::RateLimited { retry_after },
    })
}

/// Reads `bridge.py`'s reply to `standing`.
fn read_standing_reply(reply: &str) -> anyhow::Result<HashMap<String, bool>> {
    #[derive(Deserialize)]
    struct Reply {
        standing: HashMap<String, bool>,
    }
    let Reply { standing } = serde_json::from_str(reply).context("reading the X bridge's reply")?;
    Ok(standing)
}

/// Reads `bridge.py`'s reply to `hashflags`.
fn read_hashflags_reply(reply: &str) -> anyhow::Result<Hashflags> {
    #[derive(Deserialize)]
    struct Reply {
        hashflags: Vec<Value>,
    }
    let Reply { hashflags } =
        serde_json::from_str(reply).context("reading the X bridge's reply")?;
    Ok(Hashflags::read(hashflags))
}

/// What `bridge.py`'s `trends` returns.
#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum TrendsReply {
    Ok {
        trends: Vec<Value>,
        /// The rate limit of the queue read, as X last told it.
        #[serde(default)]
        budget: Option<Value>,
    },
    RateLimited {
        retry_after: Option<f64>,
    },
    Unauthorized {
        message: Option<String>,
    },
}

/// Reads `bridge.py`'s reply to `trends`: the trends, and the queue's budget
/// if X told it.
fn read_trends_reply(reply: &str) -> anyhow::Result<(TrendsOutcome, Option<Budget>)> {
    match serde_json::from_str(reply).context("reading the X bridge's reply")? {
        TrendsReply::Ok { trends, budget } => {
            let trends = trends
                .into_iter()
                .filter_map(|value| match serde_json::from_value::<Trend>(value) {
                    Ok(trend) => Some(trend),
                    Err(err) => {
                        tracing::warn!(%err, "skipping a trend that could not be read");
                        None
                    }
                })
                .collect();
            Ok((TrendsOutcome::Trends(trends), read_budget(budget)))
        }
        TrendsReply::RateLimited { retry_after } => Ok((
            TrendsOutcome::RateLimited {
                retry_after: retry_wait(retry_after),
            },
            None,
        )),
        TrendsReply::Unauthorized { message } => Err(rejected(message)),
    }
}

/// Reads `bridge.py`'s reply to `states`. One that cannot be read is left
/// out, as one X did not tell of is.
fn read_states_reply(reply: &str) -> anyhow::Result<States> {
    #[derive(Default, Deserialize)]
    #[serde(default)]
    struct Reply {
        broadcasts: HashMap<String, Value>,
        spaces: HashMap<String, Value>,
        hosts: HashMap<String, Value>,
    }
    let reply: Reply = serde_json::from_str(reply).context("reading the X bridge's reply")?;
    fn read<T: serde::de::DeserializeOwned>(told: HashMap<String, Value>) -> HashMap<String, T> {
        told.into_iter()
            .filter_map(|(id, value)| Some((id, serde_json::from_value(value).ok()?)))
            .collect()
    }
    Ok(States {
        broadcasts: read(reply.broadcasts),
        spaces: read(reply.spaces),
        hosts: read(reply.hosts),
    })
}

/// What `bridge.py`'s `stream` returns.
#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum StreamReply {
    Ok { url: Option<String> },
    RateLimited { retry_after: Option<f64> },
    Unauthorized { message: Option<String> },
}

/// Reads `bridge.py`'s reply to `stream`.
fn read_stream_reply(reply: &str) -> anyhow::Result<StreamOutcome> {
    match serde_json::from_str(reply).context("reading the X bridge's reply")? {
        // X is trusted for an address, not for what kind: only `https` plays.
        StreamReply::Ok { url } => Ok(match url.filter(|url| url.starts_with("https://")) {
            Some(url) => StreamOutcome::Stream(url),
            None => StreamOutcome::Missing,
        }),
        StreamReply::RateLimited { retry_after } => Ok(StreamOutcome::RateLimited {
            retry_after: retry_wait(retry_after),
        }),
        StreamReply::Unauthorized { message } => Err(rejected(message)),
    }
}

/// What `bridge.py`'s `stock` returns.
#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum StockReply {
    Ok {
        #[serde(default)]
        stock: Option<Value>,
    },
    RateLimited {
        retry_after: Option<f64>,
    },
    Unauthorized {
        message: Option<String>,
    },
}

/// Reads `bridge.py`'s reply to `stock`.
fn read_stock_reply(reply: &str) -> anyhow::Result<StockOutcome> {
    match serde_json::from_str(reply).context("reading the X bridge's reply")? {
        StockReply::Ok { stock } => Ok(match stock.and_then(stock::quote) {
            Some(quote) => StockOutcome::Quote(quote),
            None => StockOutcome::Missing,
        }),
        StockReply::RateLimited { retry_after } => Ok(StockOutcome::RateLimited {
            retry_after: retry_wait(retry_after),
        }),
        StockReply::Unauthorized { message } => Err(rejected(message)),
    }
}

/// What `bridge.py`'s `known_profile` and `profile` return.
#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum ProfileReply {
    Ok {
        /// The account; null when none is known (or X shows none).
        #[serde(default)]
        profile: Option<Value>,
    },
    RateLimited {
        retry_after: Option<f64>,
    },
    Unauthorized {
        message: Option<String>,
    },
}

/// Reads `bridge.py`'s reply to `known_profile` or `profile`.
fn read_profile_reply(reply: &str, hashflags: &Hashflags) -> anyhow::Result<ProfileOutcome> {
    match serde_json::from_str(reply).context("reading the X bridge's reply")? {
        ProfileReply::Ok { profile } => Ok(
            match profile.and_then(|told| profile::profile(told, hashflags)) {
                Some(profile) => ProfileOutcome::Profile(Box::new(profile)),
                None => ProfileOutcome::Missing,
            },
        ),
        ProfileReply::RateLimited { retry_after } => Ok(ProfileOutcome::RateLimited {
            retry_after: retry_wait(retry_after),
        }),
        ProfileReply::Unauthorized { message } => Err(rejected(message)),
    }
}

/// The budget of a reply, if it has one that can be read.
fn read_budget(budget: Option<Value>) -> Option<Budget> {
    budget.as_ref().and_then(Budget::read)
}

/// The bridge's `retry_after` seconds, if sensible.
fn retry_wait(seconds: Option<f64>) -> Option<Duration> {
    seconds
        .filter(|seconds| seconds.is_finite() && *seconds >= 0.0)
        .map(Duration::from_secs_f64)
}

/// The error for a session X rejected (twscrape deactivated the account).
fn rejected(message: Option<String>) -> anyhow::Error {
    let detail = message
        .filter(|message| !message.trim().is_empty())
        .map(|message| format!(": {}", message.trim()))
        .unwrap_or_default();
    anyhow::anyhow!(
        "X rejected the session in X_COOKIES{detail}. Replace the cookies and restart Overlord"
    )
}

/// What a source says while X's rate limit holds it (`FeedContext::stall`,
/// which takes the time it resets).
const RATE_LIMITED: &str = "Encountered a rate-limit from X.";

#[cfg(test)]
mod tests {
    use super::*;

    /// What a reply to `search` or `home` found, without its budget.
    fn parse_search_reply(reply: &str) -> anyhow::Result<SearchOutcome> {
        read_search_reply(reply).map(|(outcome, _)| outcome)
    }

    /// The trends of a reply to `trends`, without its budget.
    fn parse_trends_reply(reply: &str) -> anyhow::Result<TrendsOutcome> {
        read_trends_reply(reply).map(|(outcome, _)| outcome)
    }

    #[test]
    fn requests_serialize_as_the_bridge_reads_them() {
        let request = SearchRequest {
            query: "rust lang:en".into(),
            product: Product::Latest,
            max_pages: 3,
            since_id: Some(1_900_000_000_000_000_001),
        };
        assert_eq!(
            serde_json::to_value(&request).unwrap(),
            json!({
                "query": "rust lang:en",
                "product": "Latest",
                "max_pages": 3,
                "since_id": 1_900_000_000_000_000_001u64
            })
        );
        // The config form's value.
        assert_eq!(
            serde_json::from_value::<Product>(json!("top")).unwrap(),
            Product::Top
        );

        let request = HomeRequest {
            timeline: HomeTimeline::ForYou,
            max_pages: 1,
            since_id: None,
        };
        assert_eq!(
            serde_json::to_value(&request).unwrap(),
            json!({ "timeline": "for_you", "max_pages": 1, "since_id": null })
        );
        assert_eq!(
            serde_json::from_value::<HomeTimeline>(json!("popular")).unwrap(),
            HomeTimeline::Popular
        );
    }

    #[test]
    fn reads_the_bridge_replies() {
        let SearchOutcome::Tweets(tweets) =
            parse_search_reply(include_str!("fixtures/search.json")).unwrap()
        else {
            panic!("expected tweets");
        };
        assert_eq!(tweets.len(), 11);

        // A post that is not an object is skipped.
        let reply = r#"{"status": "ok", "tweets": [{"id_str": "1"}, "nonsense", {"id_str": "2"}]}"#;
        let SearchOutcome::Tweets(tweets) = parse_search_reply(reply).unwrap() else {
            panic!("expected tweets");
        };
        assert_eq!(
            tweets.iter().map(|tweet| &tweet.id).collect::<Vec<_>>(),
            ["1", "2"]
        );

        // The post a quoted post quotes comes beside the posts, by its id: in
        // a post's quote and in that of the post it reposts, unless X sent it.
        let reply = json!({
            "status": "ok",
            "tweets": [
                {"id_str": "1", "quotedTweetIdStr": "2",
                    "quotedTweet": {"id_str": "2", "quotedTweetIdStr": "3"}},
                {"id_str": "4", "retweetedTweet": {"id_str": "5", "quotedTweetIdStr": "6",
                    "quotedTweet": {"id_str": "6", "quotedTweetIdStr": "3"}}},
                {"id_str": "7", "quotedTweetIdStr": "8", "quotedTweet": {
                    "id_str": "8", "quotedTweetIdStr": "3",
                    "quotedTweet": {"id_str": "3", "rawContent": "sent"}}},
                {"id_str": "9", "quotedTweetIdStr": "10",
                    "quotedTweet": {"id_str": "10", "quotedTweetIdStr": "11"}}
            ],
            "quotes": {"3": {"id_str": "3", "rawContent": "asked for"}, "11": "nonsense"}
        });
        let SearchOutcome::Tweets(tweets) = parse_search_reply(&reply.to_string()).unwrap() else {
            panic!("expected tweets");
        };
        let nested = |tweet: &Tweet| -> Option<String> {
            let quoted = tweet.quoted_tweet.as_deref()?;
            Some(quoted.quoted_tweet.as_deref()?.raw_content.clone())
        };
        assert_eq!(nested(&tweets[0]).as_deref(), Some("asked for"));
        assert_eq!(
            nested(tweets[1].retweeted_tweet.as_deref().unwrap()).as_deref(),
            Some("asked for")
        );
        assert_eq!(nested(&tweets[2]).as_deref(), Some("sent"));
        assert_eq!(nested(&tweets[3]), None);

        // So does what twscrape leaves out of a poll, by the post's id: each
        // choice's picture and when voting ends, for a post's poll and that of
        // the post it reposts.
        let poll = json!({
            "_type": "poll",
            "options": [{"label": "A"}, {"label": "B"}, {"label": "C"}]
        });
        let reply = json!({
            "status": "ok",
            "tweets": [
                {"id_str": "1", "card": poll},
                {"id_str": "2", "retweetedTweet": {"id_str": "3", "card": poll}},
                {"id_str": "4", "card": poll},
                {"id_str": "5", "card": poll},
                {"id_str": "6", "card": {"_type": "summary", "title": "T"}}
            ],
            "polls": {
                // A picture that is none leaves the others with their choices;
                // one more than there are choices is nobody's.
                "1": {
                    "images": [
                        {"url": "https://pbs.twimg.com/a", "width": 600, "height": 400},
                        null,
                        "nonsense",
                        {"url": "https://pbs.twimg.com/d"}
                    ],
                    "ends_at": "2026-12-23T09:09:45Z"
                },
                // An end that is no date is none, and costs no picture.
                "3": {"images": [null, {"url": "https://pbs.twimg.com/b"}], "ends_at": "soon"},
                "4": "nonsense",
                // A poll without pictures has its end.
                "5": {"ends_at": "2026-12-01T12:00:00+00:00"},
                "6": {"images": [{"url": "https://pbs.twimg.com/c"}]}
            }
        });
        let SearchOutcome::Tweets(tweets) = parse_search_reply(&reply.to_string()).unwrap() else {
            panic!("expected tweets");
        };
        let pictures = |tweet: &Tweet| -> Vec<Option<String>> {
            let Some(tweet::Card::Poll(poll)) = &tweet.card else {
                panic!("expected a poll");
            };
            let url = |option: &tweet::PollOption| Some(option.image.as_ref()?.url.clone());
            poll.options.iter().map(url).collect()
        };
        assert_eq!(
            pictures(&tweets[0]),
            [Some("https://pbs.twimg.com/a".to_owned()), None, None]
        );
        let Some(tweet::Card::Poll(poll)) = &tweets[0].card else {
            panic!("expected a poll");
        };
        let picture = poll.options[0].image.as_ref().unwrap();
        assert_eq!((picture.width, picture.height), (Some(600), Some(400)));
        assert_eq!(
            pictures(tweets[1].retweeted_tweet.as_deref().unwrap()),
            [None, Some("https://pbs.twimg.com/b".to_owned()), None]
        );
        assert_eq!(pictures(&tweets[2]), [None, None, None]);
        assert_eq!(pictures(&tweets[3]), [None, None, None]);
        assert!(matches!(tweets[4].card, Some(tweet::Card::Summary(_))));

        let ends = |tweet: &Tweet| -> Option<String> {
            let Some(tweet::Card::Poll(poll)) = &tweet.card else {
                panic!("expected a poll");
            };
            Some(poll.ends_at?.to_rfc3339())
        };
        assert_eq!(
            ends(&tweets[0]).as_deref(),
            Some("2026-12-23T09:09:45+00:00")
        );
        assert_eq!(ends(tweets[1].retweeted_tweet.as_deref().unwrap()), None);
        assert_eq!(ends(&tweets[2]), None);
        assert_eq!(
            ends(&tweets[3]).as_deref(),
            Some("2026-12-01T12:00:00+00:00")
        );

        // And X's translation of a post's text, by the post's id: for a post,
        // the post it reposts and the post it quotes. One that cannot be
        // read is left out, and costs no post.
        let reply = json!({
            "status": "ok",
            "tweets": [
                {"id_str": "1"},
                {"id_str": "2", "retweetedTweet": {"id_str": "3"}},
                {"id_str": "4", "quotedTweet": {"id_str": "5"}},
                {"id_str": "6"}
            ],
            "translations": {
                "1": {"translation": "one", "source_language": "zh", "destination_language": "en",
                    "entities": {"urls": [{"url": "https://t.co/a", "expanded_url": "https://example.com/a"}]}},
                "3": {"translation": "three"},
                "5": {"translation": "five", "entities": null},
                "6": "nonsense"
            }
        });
        let SearchOutcome::Tweets(tweets) = parse_search_reply(&reply.to_string()).unwrap() else {
            panic!("expected tweets");
        };
        let said = |tweet: &Tweet| Some(tweet.translation.as_ref()?.translation.clone());
        assert_eq!(said(&tweets[0]).as_deref(), Some("one"));
        let one = tweets[0].translation.as_ref().unwrap();
        assert_eq!(one.source_language.as_deref(), Some("zh"));
        assert_eq!(one.entities.urls[0].url, "https://t.co/a");
        assert_eq!(said(&tweets[1]), None);
        assert_eq!(
            said(tweets[1].retweeted_tweet.as_deref().unwrap()).as_deref(),
            Some("three")
        );
        assert_eq!(
            said(tweets[2].quoted_tweet.as_deref().unwrap()).as_deref(),
            Some("five")
        );
        assert_eq!(tweets.len(), 4);
        assert_eq!(said(&tweets[3]), None);

        // And the assets a post's cashtags name, likewise.
        let reply = json!({
            "status": "ok",
            "tweets": [
                {"id_str": "1"},
                {"id_str": "2", "retweetedTweet": {"id_str": "3"}},
                {"id_str": "4", "quotedTweet": {"id_str": "5"}},
                {"id_str": "6"}
            ],
            "stocks": {
                "1": [{"symbol": "SPCX", "name": "SpaceX"}, {"symbol": "TSLA", "name": null}],
                "3": [{"symbol": "NVDA"}],
                "5": [{"symbol": "MU", "name": "Micron Technology, Inc"}],
                "6": "nonsense"
            }
        });
        let SearchOutcome::Tweets(tweets) = parse_search_reply(&reply.to_string()).unwrap() else {
            panic!("expected tweets");
        };
        let named = |tweet: &Tweet| -> Vec<String> {
            let symbols = tweet.stocks.iter().map(|stock| stock.symbol.clone());
            symbols.collect()
        };
        assert_eq!(named(&tweets[0]), ["SPCX", "TSLA"]);
        assert_eq!(tweets[0].stocks[0].name.as_deref(), Some("SpaceX"));
        assert_eq!(tweets[0].stocks[1].name, None);
        assert!(named(&tweets[1]).is_empty());
        assert_eq!(
            named(tweets[1].retweeted_tweet.as_deref().unwrap()),
            ["NVDA"]
        );
        assert_eq!(named(tweets[2].quoted_tweet.as_deref().unwrap()), ["MU"]);
        assert_eq!(tweets.len(), 4);
        assert!(named(&tweets[3]).is_empty());

        // And the label X shows beside an author's name, by the account's
        // id: of a post's author, a reposted post's and a quoted post's.
        let label = |name: &str| {
            json!({
                "userLabelType": "BusinessLabel", "description": name,
                "badge": {"url": "https://pbs.twimg.com/profile_images/1/a_bigger.jpg"}
            })
        };
        let reply = json!({
            "status": "ok",
            "tweets": [
                {"id_str": "1", "user": {"id_str": "10"}},
                {"id_str": "2", "user": {"id_str": "20"},
                    "retweetedTweet": {"id_str": "3", "user": {"id_str": "30"}}},
                {"id_str": "4", "user": {"id_str": "10"},
                    "quotedTweet": {"id_str": "5", "user": {"id_str": "50"}}},
                {"id_str": "6", "user": {"id_str": "60"}}
            ],
            "affiliations": {
                "10": label("Acme"), "30": label("Globex"), "50": label("Initech"),
                "60": "nonsense"
            }
        });
        let SearchOutcome::Tweets(tweets) = parse_search_reply(&reply.to_string()).unwrap() else {
            panic!("expected tweets");
        };
        let labelled = |tweet: &Tweet| Some(tweet.user.affiliation.as_ref()?.description.clone());
        assert_eq!(labelled(&tweets[0]).as_deref(), Some("Acme"));
        assert_eq!(labelled(&tweets[1]), None);
        assert_eq!(
            labelled(tweets[1].retweeted_tweet.as_deref().unwrap()).as_deref(),
            Some("Globex")
        );
        assert_eq!(labelled(&tweets[2]).as_deref(), Some("Acme"));
        assert_eq!(
            labelled(tweets[2].quoted_tweet.as_deref().unwrap()).as_deref(),
            Some("Initech")
        );
        assert_eq!(tweets.len(), 4);
        assert_eq!(labelled(&tweets[3]), None);

        assert_eq!(
            parse_search_reply(r#"{"status": "rate_limited", "retry_after": 90}"#).unwrap(),
            SearchOutcome::RateLimited {
                retry_after: Some(Duration::from_secs(90))
            }
        );
        assert_eq!(
            parse_search_reply(r#"{"status": "rate_limited", "retry_after": null}"#).unwrap(),
            SearchOutcome::RateLimited { retry_after: None }
        );

        let err = parse_search_reply(
            r#"{"status": "unauthorized", "message": "(32) Could not authenticate you"}"#,
        )
        .unwrap_err();
        assert_eq!(
            err.to_string(),
            "X rejected the session in X_COOKIES: (32) Could not authenticate you. Replace the \
             cookies and restart Overlord"
        );
        assert!(parse_search_reply(r#"{"status": "unauthorized", "message": null}"#).is_err());
        assert!(parse_search_reply("not json").is_err());

        // Where a media key plays from: an `https` address, or nothing.
        let stream = |reply: &str| read_stream_reply(reply).unwrap();
        assert_eq!(
            stream(r#"{"status": "ok", "url": "https://video.example/a.m3u8"}"#),
            StreamOutcome::Stream("https://video.example/a.m3u8".into())
        );
        assert_eq!(
            stream(r#"{"status": "ok", "url": null}"#),
            StreamOutcome::Missing
        );
        assert_eq!(
            stream(r#"{"status": "ok", "url": "file:///etc/passwd"}"#),
            StreamOutcome::Missing
        );
        assert_eq!(
            stream(r#"{"status": "rate_limited", "retry_after": 30}"#),
            StreamOutcome::RateLimited {
                retry_after: Some(Duration::from_secs(30))
            }
        );
        assert!(read_stream_reply(r#"{"status": "unauthorized", "message": "gone"}"#).is_err());
        // What an asset trades at.
        let StockOutcome::Quote(quote) = read_stock_reply(
            r#"{"status": "ok", "stock": {"quote": {"price": {"units": "150", "nanos": 350000000}}}, "budget": null}"#,
        )
        .unwrap() else {
            panic!("expected a quote");
        };
        assert_eq!(quote.price, Some(150.35));
        for nothing in [
            r#"{"status": "ok", "stock": null}"#,
            r#"{"status": "ok"}"#,
            r#"{"status": "ok", "stock": {"quote": {}, "points": []}}"#,
        ] {
            assert_eq!(read_stock_reply(nothing).unwrap(), StockOutcome::Missing);
        }
        assert_eq!(
            read_stock_reply(r#"{"status": "rate_limited", "retry_after": 30}"#).unwrap(),
            StockOutcome::RateLimited {
                retry_after: Some(Duration::from_secs(30))
            }
        );
        assert!(read_stock_reply(r#"{"status": "unauthorized", "message": "gone"}"#).is_err());
        // Who an account is.
        let ProfileOutcome::Profile(profile) = read_profile_reply(
            r#"{"status": "ok", "profile": {"username": "ada"}}"#,
            &Hashflags::default(),
        )
        .unwrap() else {
            panic!("expected a profile");
        };
        assert_eq!(profile.user.handle.as_deref(), Some("ada"));
        for nobody in [
            r#"{"status": "ok", "profile": null, "budget": null}"#,
            r#"{"status": "ok"}"#,
            r#"{"status": "ok", "profile": {}}"#,
        ] {
            assert_eq!(
                read_profile_reply(nobody, &Hashflags::default()).unwrap(),
                ProfileOutcome::Missing
            );
        }
        assert_eq!(
            read_profile_reply(
                r#"{"status": "rate_limited", "retry_after": 30}"#,
                &Hashflags::default()
            )
            .unwrap(),
            ProfileOutcome::RateLimited {
                retry_after: Some(Duration::from_secs(30))
            }
        );
        assert!(
            read_profile_reply(
                r#"{"status": "unauthorized", "message": "gone"}"#,
                &Hashflags::default()
            )
            .is_err()
        );
        // The states of broadcasts: one that cannot be read is left out.
        let states = read_states_reply(
            r#"{"status": "ok", "broadcasts": {"a": {"state": "ENDED"}, "b": 7}, "spaces": {}}"#,
        )
        .unwrap();
        assert_eq!(states.broadcasts.len(), 1);
        assert_eq!(states.broadcasts["a"].state, "ENDED");
    }

    #[test]
    fn reads_the_bridge_trends_replies() {
        let TrendsOutcome::Trends(trends) =
            parse_trends_reply(include_str!("fixtures/trends.json")).unwrap()
        else {
            panic!("expected trends");
        };
        assert_eq!(trends.len(), 4);
        assert_eq!(trends[0].name, "Packers");
        assert_eq!(trends[0].rank, Some(1));

        // A trend that is not an object is skipped.
        let reply = r#"{"status": "ok", "trends": [{"name": "a"}, 7, {"name": "b"}]}"#;
        let TrendsOutcome::Trends(trends) = parse_trends_reply(reply).unwrap() else {
            panic!("expected trends");
        };
        assert_eq!(
            trends.iter().map(|trend| &trend.name).collect::<Vec<_>>(),
            ["a", "b"]
        );

        assert_eq!(
            parse_trends_reply(r#"{"status": "rate_limited", "retry_after": 30.5}"#).unwrap(),
            TrendsOutcome::RateLimited {
                retry_after: Some(Duration::from_secs_f64(30.5))
            }
        );
        let err =
            parse_trends_reply(r#"{"status": "unauthorized", "message": " gone "}"#).unwrap_err();
        assert_eq!(
            err.to_string(),
            "X rejected the session in X_COOKIES: gone. Replace the cookies and restart Overlord"
        );
    }

    /// Stands in for twscrape: `script` sets the pages a search yields (lists
    /// of post ids, `{"ad": id}` for an ad, or "no account"), the pages of trends (lists of trend
    /// objects, or "no account"), a place's trends (`place`, or "no account"),
    /// the accounts in the pool, who wrote a
    /// post (`authors`, post id to user id), whom it replies to (`replies`),
    /// whom it only starts by mentioning (`mentions`)
    /// and the profile pictures X gives (`profiles`, user id to a URL, or "no
    /// account"), the post a post quotes (`quotes`, post id to post id: X
    /// sends the post a post quotes, and of the one that one quotes its id)
    /// and what asking for a post gives in place of it (`details`, post id to
    /// "gone", "broken" or "no account"), and the cards X sends with posts
    /// (`cards`, post id to a card's `legacy`; one whose name starts with
    /// "poll" is a poll to twscrape, with a label and a count for each of its
    /// `choices`), X's records of broadcasts (`shows`, broadcast id to a
    /// record, or "no account" for all), the Spaces it knows (`spaces`, Space
    /// id to its metadata, or "no account") and where media plays from
    /// (`streams`, media key to an address, or "no account"; X knows no
    /// other), the cashtags X marks in posts (`symbols`, post id to the
    /// `symbols` of the post's entities; `long_symbols`, to those of a long
    /// post's whole text) and what X's card for a cashtag is told (`assets`,
    /// ticker to the reply's `data`, or "no account"; X knows no other), and
    /// what X says is disclosed about posts (`disclosures`, post id to their
    /// `content_disclosure`), and the accounts tagged in their pictures
    /// (`tags`, post id to a list of `tags` for each picture), and the posts X
    /// can translate (`translatable`, post id to their language) with what it
    /// answers when asked to (`made`, post id to the body of its answer or to
    /// a status);
    /// `calls` reports what the bridge
    /// asked of it. With a `limit` (`{"limit", "remaining", "reset"}`), every
    /// response has X's rate-limit headers and uses one request of it; a page
    /// that is "nothing" is a response without posts, which twscrape does not
    /// pass on.
    const TWSCRAPE_STUB: &str = r#"
import json
from datetime import datetime, timedelta, timezone

SCRIPT = {"pages": [], "trends": [], "place": [], "accounts": [], "authors": {}, "replies": {}, "mentions": {}, "profiles": {}, "quotes": {}, "details": {}, "cards": {}, "shows": {}, "spaces": {}, "streams": {}, "translations": {}, "symbols": {}, "long_symbols": {}, "assets": {}, "handles": {}, "labels": {}, "disclosures": {}, "tags": {}, "translatable": {}, "made": {}, "hashflags": [], "standing": {}, "errors": None, "limit": None}
CALLS = []
GQL_FEATURES = {"articles_preview_enabled": True}

class NoAccountError(Exception):
    pass

def headers():
    """A response's headers: X's rate limit after it, if the script has one."""
    limit = SCRIPT["limit"]
    if not limit:
        return {}
    limit["remaining"] -= 1
    return {f"x-rate-limit-{name}": str(value) for name, value in limit.items()}

async def heard(queue, response):
    """`response` as twscrape gets it: every one comes through `QueueClient.get`."""
    client = object.__new__(QueueClient)
    client.queue, client.response = queue, response
    return await client.get(None)

class User:
    def __init__(self, id, picture=""):
        self.id_str = str(id)
        self.profileImageUrl = picture

    def dict(self):
        return {"id_str": self.id_str, "username": f"user{self.id_str}", "profileImageUrl": self.profileImageUrl}

class Tweet:
    def __init__(self, id, quoted=False):
        self.id = id
        author = SCRIPT["authors"].get(str(id))
        self.user = User(author, f"https://pbs.twimg.com/{author}.jpg") if author else None
        reply = SCRIPT["replies"].get(str(id))
        # X names a user as replied to on a post that starts with their handle.
        to = reply or SCRIPT["mentions"].get(str(id))
        self.inReplyToUser = User(to) if to else None
        self.inReplyToTweetIdStr = "1" if reply else None
        self.retweetedTweet = None
        quote = SCRIPT["quotes"].get(str(id))
        self.quotedTweetIdStr = str(quote) if quote else None
        # X sends the post a post quotes, but not the one that one quotes.
        self.quotedTweet = Tweet(quote, quoted=True) if quote and not quoted else None

    def dict(self):
        date = datetime(2026, 12, 1, 10, 30, tzinfo=timezone.utc)
        reply = self.inReplyToUser.dict() if self.inReplyToUser else None
        quote = self.quotedTweet.dict() if self.quotedTweet else None
        user = self.user.dict() if self.user else None
        return {"id": self.id, "id_str": str(self.id), "user": user, "date": date, "rawContent": f"post {self.id}", "inReplyToUser": reply, "inReplyToTweetIdStr": self.inReplyToTweetIdStr, "quotedTweetIdStr": self.quotedTweetIdStr, "quotedTweet": quote, "retweetedTweet": None, "card": self.card()}

    def card(self):
        """The post's card as twscrape reads it: of a poll, the choices'
        labels and counts, and nothing else."""
        card = SCRIPT["cards"].get(str(self.id))
        if not card or not card["name"].startswith("poll"):
            return None
        values = {binding["key"]: binding["value"] for binding in card["binding_values"]}
        options = []
        while f"choice{len(options) + 1}_label" in values:
            label = values[f"choice{len(options) + 1}_label"]["string_value"]
            options.append({"label": label, "votesCount": 1})
        return {"_type": "poll", "options": options, "finished": False}

class Page:
    """A page of a timeline: its posts, and the ads among them as X marks them."""
    def __init__(self, entries):
        self.entries = entries
        self.headers = headers()

    def ids(self):
        return [entry["ad"] if isinstance(entry, dict) else entry for entry in self.entries]

    def json(self):
        ads = [entry["ad"] for entry in self.entries if isinstance(entry, dict)]
        content = lambda id: {"itemContent": {
            "promotedMetadata": {},
            "tweet_results": {"result": {"__typename": "TweetWithVisibilityResults", "tweet": {"rest_id": str(id)}}},
        }}
        # A post's card is beside its id, and so are X's translation of it
        # and its author (a quoted post's too); one with visibility results
        # wraps them all.
        shown = [str(id) for id in self.ids()]
        shown += [str(SCRIPT["quotes"][id]) for id in shown if id in SCRIPT["quotes"]]
        beside = ("cards", "translations", "symbols", "long_symbols", "authors", "disclosures", "tags", "translatable")
        posts = [raw_post(id) for id in shown if any(id in SCRIPT[name] for name in beside)]
        results = [{"tweet_results": {"result": {"__typename": "TweetWithVisibilityResults", "tweet": post}}}
                   for post in posts]
        entries = [{"entryId": f"promoted-tweet-{id}", "content": content(id)} for id in ads]
        for id in self.ids():
            if id in ads:
                continue
            # A conversation holds a post with the one it replies to.
            talk = str(id) in SCRIPT["replies"]
            items = {"items": [{"entryId": f"home-conversation-{id}-tweet-{id}"}]} if talk else {}
            entries.append({"entryId": f"home-conversation-{id}" if talk else f"tweet-{id}", "content": items})
        return {"entries": entries, "posts": results}

def raw_post(id):
    """The post `id` as X sends it: what the script says is beside its id."""
    post = {"rest_id": str(id)}
    if str(id) in SCRIPT["cards"]:
        post["card"] = {"rest_id": f"card://{id}", "legacy": SCRIPT["cards"][str(id)]}
    if str(id) in SCRIPT["translations"]:
        post["grok_translated_post_with_availability"] = SCRIPT["translations"][str(id)]
    if str(id) in SCRIPT["disclosures"]:
        # X leaves it empty unless the request turns its features on.
        wanted = all(GQL_FEATURES.get(f"content_disclosure_{name}indicator_enabled") for name in ("", "ai_generated_"))
        post["content_disclosure"] = SCRIPT["disclosures"][str(id)] if wanted else {}
    if str(id) in SCRIPT["symbols"]:
        post["legacy"] = {"entities": {"symbols": SCRIPT["symbols"][str(id)]}}
    if str(id) in SCRIPT["long_symbols"]:
        entities = {"symbols": SCRIPT["long_symbols"][str(id)]}
        post["note_tweet"] = {"note_tweet_results": {"result": {"entity_set": entities}}}
    if str(id) in SCRIPT["translatable"]:
        post["is_translatable"] = True
        post.setdefault("legacy", {})["lang"] = SCRIPT["translatable"][str(id)]
    if str(id) in SCRIPT["tags"]:
        # A list of tags for each of the post's pictures.
        media = [{"type": "photo", "features": {"all": {"tags": tags}, "large": {"faces": []}}}
                 for tags in SCRIPT["tags"][str(id)]]
        post.setdefault("legacy", {})["extended_entities"] = {"media": media + [{"type": "photo"}]}
    if str(id) in SCRIPT["authors"]:
        # X sends every account's label with it: `{}` for one without.
        author = str(SCRIPT["authors"][str(id)])
        label = SCRIPT["labels"].get(author, {})
        user = {"rest_id": author, "affiliates_highlighted_label": label}
        post["core"] = {"user_results": {"result": user}}
    return post

def parse_user(reply):
    found = reply.json()["data"]
    return User(found["user"]["result"]["rest_id"]) if found else None

def parse_tweets(page):
    # twscrape yields ads like any other post.
    return [Tweet(id) for id in page.ids()]

class Detail:
    """X's reply to a post asked for by its id."""
    def __init__(self, id, outcome):
        self.id, self.outcome = id, outcome

    def json(self):
        return {"data": {"tweetResult": {"result": raw_post(self.id)}}}

def parse_tweet(reply, twid):
    if reply.outcome == "broken":
        raise KeyError("rest_id")
    return None if reply.outcome == "gone" else Tweet(twid)

class Account:
    def __init__(self, active=True, lock_seconds=None, error_msg=None, queue="SearchTimeline", restricted=False):
        self.active = active
        self.restricted = restricted
        self.error_msg = error_msg
        self.locks = {}
        if lock_seconds is not None:
            until = datetime.now(timezone.utc) + timedelta(seconds=lock_seconds)
            self.locks[queue] = until

class Response:
    def __init__(self, trends):
        self.trends = trends
        self.headers = headers()

    def json(self):
        return {"trends": self.trends}

def to_old_rep(obj):
    return {"trends": {trend["name"]: trend for trend in obj["trends"]}}

class PlaceResponse:
    def __init__(self):
        self.headers = headers()

    def json(self):
        return [{"trends": SCRIPT["place"], "locations": [{"name": "London", "woeid": 44418}]}]

class Json:
    """A response with a JSON body."""
    def __init__(self, body):
        self.body = body
        self.headers = headers()

    def json(self):
        return self.body

class Http:
    """The HTTP client under a `QueueClient`."""
    async def request(self, method, url, json=None):
        CALLS.append({"asked": url, "method": method, "json": json})
        if "hashflags" in url:
            reply = Json(SCRIPT["hashflags"])
            reply.status_code = 200 if isinstance(reply.body, list) else reply.body
            return reply
        made = SCRIPT["made"].get(json["id"], 500)
        reply = Json(None)
        reply.status_code = made if isinstance(made, int) else 200
        reply.text = made if isinstance(made, str) else '{"errors":[{"code":131}]}'
        return reply

class Ctx:
    clt = Http()

class QueueClient:
    response = None
    ctx = Ctx()

    def __init__(self, pool, queue, debug=False, proxy=None):
        self.queue = queue
        CALLS.append({"queue": queue})

    async def __aenter__(self):
        return self

    async def __aexit__(self, *exc):
        return False

    async def get(self, url, params=None):
        if self.response is not None:
            return self.response
        CALLS.append({"get": url, "params": params})
        if "broadcasts/show" in url:
            if SCRIPT["shows"] == "no account":
                raise NoAccountError("No account available for queue BroadcastShow")
            # X answers `{}` for an id it does not know.
            return Json({"broadcasts": {id: SCRIPT["shows"].get(id, {}) for id in params["ids"]}})
        if "live_video_stream" in url:
            found = SCRIPT["streams"].get(url.rsplit("/", 1)[-1])
            if found == "no account":
                raise NoAccountError("No account available for queue LiveVideoStream")
            if found is None:
                # X answers 404, which twscrape tries again and gives up on.
                raise RuntimeError("Failed to get XClIdGen")
            return Json({"source": {"location": found, "status": "LIVE_PUBLIC"}, "chatToken": "secret"})
        if SCRIPT["place"] == "no account":
            raise NoAccountError("No account available for queue TrendsPlace")
        return PlaceResponse()

class Pool:
    async def add_account_cookies(self, username, cookies):
        if "auth_token" not in cookies:
            raise ValueError("Cookies must include auth_token and ct0")
        CALLS.append({"account": username, "cookies": cookies})

    async def get_all(self):
        return [Account(**account) for account in SCRIPT["accounts"]]

class API:
    def __init__(self, db, **options):
        CALLS.append({"db": db, "options": options})
        self.pool = Pool()
        self.debug = False
        self.proxy = None

    async def user_by_id(self, uid):
        CALLS.append({"user_by_id": uid})
        picture = SCRIPT["profiles"].get(str(uid))
        if picture == "no account":
            raise NoAccountError("No account available for queue UserByRestId")
        return User(uid, picture) if picture else None

    async def user_by_login_raw(self, login):
        CALLS.append({"user_by_login": login})
        found = SCRIPT["handles"].get(login)
        if found == "no account":
            raise NoAccountError("No account available for queue UserByScreenName")
        # X answers for a handle nobody has with no user.
        label = SCRIPT["labels"].get(str(found), {})
        user = {"rest_id": str(found), "affiliates_highlighted_label": label}
        data = {"user": {"result": user}} if found else {}
        return await heard("UserByScreenName", Json({"data": data}))

    async def tweet_details_raw(self, twid):
        CALLS.append({"tweet_details": twid})
        outcome = SCRIPT["details"].get(str(twid))
        if outcome == "no account":
            raise NoAccountError("No account available for queue TweetDetail")
        return Detail(twid, outcome)

    async def tweets_by_ids_raw(self, twids):
        CALLS.append({"tweets_by_ids": twids})
        if SCRIPT["standing"] == "no account":
            raise NoAccountError("No account available for queue TweetResultsByRestIds")
        # An entry a post, in the order asked: `{}` for one X does not have.
        entries = [SCRIPT["standing"].get(str(id), {}) for id in twids]
        body = {"data": {"tweetResult": entries}}
        if SCRIPT["errors"]:
            body["errors"] = SCRIPT["errors"]
        return await heard("TweetResultsByRestIds", Json(body))

    async def _gql_item(self, op, kv, ft=None, toggles=None):
        CALLS.append({"op": op, "kv": kv})
        if "assetSymbol" in kv:
            queue = op.split("/")[-1]
            found = SCRIPT["assets"].get(kv["assetSymbol"])
            if found == "no account":
                raise NoAccountError(f"No account available for queue {queue}")
            # X answers for a symbol it knows no asset by, with next to nothing.
            unknown = {"smart_tag_by_rest_id": {"id": "U21hcnRUYWc=", "info": {}}}
            return await heard(queue, Json({"data": found or unknown}))
        found = SCRIPT["spaces"].get(kv["id"])
        if found == "no account":
            raise NoAccountError("No account available for queue AudioSpaceById")
        if found is None:
            raise RuntimeError("Failed to get XClIdGen")
        return Json({"data": {"audioSpace": {"metadata": found}}})

    async def _gql_items(self, op, kv, ft=None, limit=-1, cursor_type="Bottom", toggles=None):
        CALLS.append({"op": op, "kv": kv, "toggles": toggles})
        queue = op.split("/")[-1]
        for page in SCRIPT["pages"]:
            if page == "no account":
                raise NoAccountError("No account available for queue SearchTimeline")
            if page == "nothing":
                await heard(queue, Page([]))
                continue
            CALLS.append({"page": page})
            yield await heard(queue, Page(page))

    async def trends_raw(self, trend_id, limit=-1, kv=None):
        CALLS.append({"trends": trend_id})
        try:
            for page in SCRIPT["trends"]:
                if page == "no account":
                    raise NoAccountError("No account available for queue GenericTimelineById")
                yield await heard("GenericTimelineById", Response(page))
        finally:
            CALLS.append({"closed": trend_id})

async def script(args):
    SCRIPT.update(json.loads(args))
    CALLS.clear()
    return "{}"

async def calls(args):
    return json.dumps(CALLS)
"#;

    /// Runs `bridge.py` against the stub: the real twscrape is never imported
    /// in this test process, and nothing reaches X.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_bridge_drives_twscrape() {
        const WAIT: Duration = Duration::from_secs(10);
        let (runtime, stub, bridge) = tokio::task::spawn_blocking(|| {
            let runtime = PyRuntime::global(&[]).unwrap();
            let stub = runtime
                .load("twscrape", "twscrape_stub.py", TWSCRAPE_STUB)
                .unwrap();
            runtime
                .load(
                    "twscrape.models",
                    "twscrape_models_stub.py",
                    "from twscrape import parse_tweet, parse_tweets, parse_user",
                )
                .unwrap();
            runtime
                .load(
                    "twscrape.api",
                    "twscrape_api_stub.py",
                    "from twscrape import GQL_FEATURES\nOP_SearchTimeline = 'op/SearchTimeline'",
                )
                .unwrap();
            runtime
                .load(
                    "twscrape.utils",
                    "twscrape_utils_stub.py",
                    "from twscrape import to_old_rep",
                )
                .unwrap();
            runtime
                .load(
                    "twscrape.queue_client",
                    "twscrape_queue_client_stub.py",
                    "from twscrape import QueueClient",
                )
                .unwrap();
            let bridge = runtime
                .load("overlord_x_bridge_test", "bridge.py", BRIDGE)
                .unwrap();
            (runtime, stub, bridge)
        })
        .await
        .unwrap();

        let script = async |script: Value| {
            runtime
                .call(&stub, "script", script.to_string(), WAIT)
                .await
                .unwrap();
        };
        let calls = async || -> Value {
            let calls = runtime
                .call(&stub, "calls", String::new(), WAIT)
                .await
                .unwrap();
            serde_json::from_str(&calls).unwrap()
        };
        let search = async |max_pages: u32, since_id: Option<u64>| {
            let request = SearchRequest {
                query: "rust lang:en".into(),
                product: Product::Top,
                max_pages,
                since_id,
            };
            let reply = runtime
                .call(
                    &bridge,
                    "search",
                    serde_json::to_string(&request).unwrap(),
                    WAIT,
                )
                .await
                .unwrap();
            parse_search_reply(&reply)
        };
        let ids = |outcome: anyhow::Result<SearchOutcome>| -> Vec<u64> {
            let SearchOutcome::Tweets(tweets) = outcome.unwrap() else {
                panic!("expected tweets");
            };
            let mut ids: Vec<u64> = tweets
                .iter()
                .map(|tweet| tweet.id.parse().unwrap())
                .collect();
            ids.sort_unstable();
            ids
        };

        // Cookies twscrape refuses fail the start, without echoing them.
        let init = |cookies: &str| json!({ "db": "accounts.db", "cookies": cookies }).to_string();
        let err = runtime
            .call(&bridge, "init", init("nonsense"), WAIT)
            .await
            .unwrap_err();
        assert_eq!(
            err.to_string(),
            "ValueError: Cookies must include auth_token and ct0"
        );

        script(json!({})).await;
        runtime
            .call(&bridge, "init", init("auth_token=a; ct0=b"), WAIT)
            .await
            .unwrap();
        assert_eq!(
            calls().await,
            json!([
                {"db": "accounts.db", "options": {
                    "raise_when_no_account": true, "wait_timeout": 10, "wait_interval": 1
                }},
                {"account": "overlord", "cookies": "auth_token=a; ct0=b"}
            ])
        );

        // Stops at the page limit: the third page is never asked for.
        script(json!({ "pages": [[5, 4], [3, 2], [1]] })).await;
        let SearchOutcome::Tweets(tweets) = search(2, None).await.unwrap() else {
            panic!("expected tweets");
        };
        assert_eq!(tweets.len(), 4);
        // Dates arrive as ISO 8601.
        assert_eq!(
            tweets[0].date.unwrap().to_rfc3339(),
            "2026-12-01T10:30:00+00:00"
        );
        assert_eq!(tweets[0].raw_content, "post 5");
        assert_eq!(
            calls().await,
            json!([
                {
                    "op": "op/SearchTimeline",
                    "kv": {
                        "rawQuery": "rust lang:en", "count": 20, "product": "Top",
                        "querySource": "typed_query"
                    },
                    // Articles come with their text.
                    "toggles": {"withArticleRichContentState": true, "withArticlePlainText": false}
                },
                {"page": [5, 4]},
                {"page": [3, 2]}
            ])
        );

        // Stops after the page that reaches a post already seen.
        script(json!({ "pages": [[9, 8], [7, 6], [5, 4], [3]] })).await;
        assert_eq!(ids(search(5, Some(6)).await), [6, 7, 8, 9]);
        // The newest page is read in full even when it holds nothing new.
        assert_eq!(ids(search(5, Some(9)).await), [8, 9]);

        // Stops at a page with nothing new (X repeating itself).
        script(json!({ "pages": [[2, 1], [2, 1], [0]] })).await;
        assert_eq!(ids(search(5, None).await), [1, 2]);
        // No results at all.
        script(json!({ "pages": [] })).await;
        assert_eq!(ids(search(5, None).await), [] as [u64; 0]);

        // The pictures of the people posts reply to, by post id.
        let reply_pictures = |outcome: anyhow::Result<SearchOutcome>| -> Value {
            let SearchOutcome::Tweets(tweets) = outcome.unwrap() else {
                panic!("expected tweets");
            };
            tweets
                .iter()
                .filter_map(|tweet| {
                    let profile = tweet.in_reply_to_user.as_ref()?.profile.as_ref()?;
                    Some((tweet.id.clone(), json!(profile.profile_image_url)))
                })
                .collect()
        };
        let lookups = async || -> Vec<Value> {
            let calls = calls().await;
            let calls = calls.as_array().unwrap();
            calls
                .iter()
                .filter_map(|call| call.get("user_by_id").cloned())
                .collect()
        };
        // One replied to wrote a post read; the other is asked for.
        script(json!({
            "pages": [[3, 2, 1]],
            "authors": {"1": 50},
            "replies": {"2": 50, "3": 60},
            "profiles": {"60": "https://pbs.twimg.com/60.jpg"}
        }))
        .await;
        assert_eq!(
            reply_pictures(search(1, None).await),
            json!({"2": "https://pbs.twimg.com/50.jpg", "3": "https://pbs.twimg.com/60.jpg"})
        );
        assert_eq!(lookups().await, [json!(60)]);
        // Both are remembered.
        script(json!({ "authors": {} })).await;
        assert_eq!(
            reply_pictures(search(1, None).await)
                .as_object()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(lookups().await, [] as [Value; 0]);

        // An account X does not show is not asked for again.
        script(json!({ "replies": {"2": 70}, "profiles": {} })).await;
        assert_eq!(reply_pictures(search(1, None).await), json!({}));
        assert_eq!(lookups().await, [json!(70)]);
        script(json!({})).await;
        search(1, None).await.unwrap();
        assert_eq!(lookups().await, [] as [Value; 0]);

        // X's limit on profiles stops the lookups, not the search.
        script(json!({
            "replies": {"3": 80, "2": 81, "1": 82},
            "profiles": {"80": "no account", "81": "https://pbs.twimg.com/81.jpg"}
        }))
        .await;
        assert_eq!(ids(search(1, None).await), [1, 2, 3]);
        assert_eq!(lookups().await, [json!(80)]);

        // At most 20 lookups a search; the next one goes on.
        let page: Vec<u64> = (100..130).collect();
        let replies: serde_json::Map<String, Value> = page
            .iter()
            .map(|id| (id.to_string(), json!(id + 1000)))
            .collect();
        script(json!({ "pages": [page], "replies": replies, "profiles": {} })).await;
        search(1, None).await.unwrap();
        assert_eq!(lookups().await.len(), 20);
        script(json!({})).await;
        search(1, None).await.unwrap();
        assert_eq!(lookups().await.len(), 10);
        script(json!({ "replies": {} })).await;

        // A post that starts with a mention replies to nobody: no lookup.
        script(json!({ "pages": [[1]], "mentions": {"1": 90} })).await;
        assert_eq!(reply_pictures(search(1, None).await), json!({}));
        assert_eq!(lookups().await, [] as [Value; 0]);
        script(json!({ "mentions": {} })).await;

        // The post a quoted post quotes in turn, by the id of the post read.
        let nested = |outcome: anyhow::Result<SearchOutcome>| -> Value {
            let SearchOutcome::Tweets(tweets) = outcome.unwrap() else {
                panic!("expected tweets");
            };
            tweets
                .iter()
                .filter_map(|tweet| {
                    let nested = tweet.quoted_tweet.as_ref()?.quoted_tweet.as_ref()?;
                    // Whatever it quotes itself is left behind.
                    assert_eq!(nested.quoted_tweet, None);
                    Some((tweet.id.clone(), json!(nested.raw_content)))
                })
                .collect()
        };
        let details = async || -> Vec<Value> {
            let calls = calls().await;
            let calls = calls.as_array().unwrap();
            calls
                .iter()
                .filter_map(|call| call.get("tweet_details").cloned())
                .collect()
        };
        // X sends only its id: one is asked for (and quotes a post itself),
        // one is a post read, and one quoted post quotes nothing.
        script(json!({
            "pages": [[3, 2, 1]],
            "quotes": {"3": 30, "30": 300, "300": 3000, "2": 20, "20": 1, "1": 10}
        }))
        .await;
        assert_eq!(
            nested(search(1, None).await),
            json!({"3": "post 300", "2": "post 1"})
        );
        assert_eq!(details().await, [json!(300)]);
        // It is remembered.
        script(json!({})).await;
        assert_eq!(
            nested(search(1, None).await),
            json!({"3": "post 300", "2": "post 1"})
        );
        assert_eq!(details().await, [] as [Value; 0]);

        // One X does not show, or twscrape cannot read, is left out and not
        // asked for again; the next one still is.
        script(json!({
            "quotes": {"3": 31, "31": 301, "2": 21, "21": 302, "1": 11, "11": 303},
            "details": {"301": "gone", "302": "broken"}
        }))
        .await;
        assert_eq!(nested(search(1, None).await), json!({"1": "post 303"}));
        assert_eq!(details().await, [json!(301), json!(302), json!(303)]);
        script(json!({})).await;
        assert_eq!(nested(search(1, None).await), json!({"1": "post 303"}));
        assert_eq!(details().await, [] as [Value; 0]);

        // X's limit on posts stops the lookups, not the search.
        script(json!({
            "quotes": {"3": 32, "32": 304, "2": 22, "22": 305},
            "details": {"304": "no account"}
        }))
        .await;
        assert_eq!(ids(search(1, None).await), [1, 2, 3]);
        assert_eq!(details().await, [json!(304)]);

        // At most 10 lookups a search; the next one goes on.
        let page: Vec<u64> = (100..115).collect();
        let quotes: serde_json::Map<String, Value> = page
            .iter()
            .flat_map(|id| {
                [
                    (id.to_string(), json!(id + 1000)),
                    ((id + 1000).to_string(), json!(id + 2000)),
                ]
            })
            .collect();
        script(json!({ "pages": [page], "quotes": quotes, "details": {} })).await;
        search(1, None).await.unwrap();
        assert_eq!(details().await.len(), 10);
        script(json!({})).await;
        assert_eq!(nested(search(1, None).await).as_object().unwrap().len(), 15);
        assert_eq!(details().await.len(), 5);
        script(json!({ "quotes": {} })).await;

        // What twscrape leaves out of a poll is read off X's page: each
        // choice's picture, under either of X's names for it, by the order
        // of the choices twscrape counts, and when voting ends.
        let poll_extras = |outcome: anyhow::Result<SearchOutcome>| -> Value {
            let SearchOutcome::Tweets(tweets) = outcome.unwrap() else {
                panic!("expected tweets");
            };
            tweets
                .iter()
                .filter_map(|tweet| {
                    let Some(tweet::Card::Poll(poll)) = &tweet.card else {
                        return None;
                    };
                    let pictures: Vec<Value> = poll
                        .options
                        .iter()
                        .map(|option| match &option.image {
                            Some(image) => json!([image.url, image.width, image.height]),
                            None => Value::Null,
                        })
                        .collect();
                    let ends = poll.ends_at.map(|end| end.to_rfc3339());
                    Some((
                        tweet.id.clone(),
                        json!({ "pictures": pictures, "ends": ends }),
                    ))
                })
                .collect()
        };
        let binding = |key: &str, value: Value| json!({ "key": key, "value": value });
        let text = |text: &str| json!({ "type": "STRING", "string_value": text });
        let image = |url: &str| {
            json!({
                "type": "IMAGE",
                "image_value": { "url": url, "width": 600, "height": 400 }
            })
        };
        script(json!({
            "pages": [[3, 2, 1]],
            "cards": {
                "3": {"name": "poll_choice_images", "binding_values": [
                    binding("choice1_label", text("A")),
                    binding("choice1_count", text("1")),
                    binding("choice1_image", image("https://pbs.twimg.com/card_img/3/small")),
                    binding("choice1_image_original", image("https://pbs.twimg.com/card_img/3/a")),
                    binding("choice1_image_color", json!({ "type": "IMAGE_COLOR" })),
                    binding("choice2_label", text("B")),
                    binding("choice2_count", text("1")),
                    binding("choice3_label", text("C")),
                    binding("choice3_count", text("1")),
                    binding("choice3_image", image("https://pbs.twimg.com/card_img/3/c")),
                    // X counts four choices whatever the poll has.
                    binding("choice4_count", text("0")),
                    binding("choice4_image", image("https://pbs.twimg.com/card_img/3/d"))
                ]},
                // A poll without pictures, which ends, and a card that is no
                // poll.
                "2": {"name": "poll2choice_text_only", "binding_values": [
                    binding("choice1_label", text("A")),
                    binding("choice1_count", text("1")),
                    binding("choice2_label", text("B")),
                    binding("choice2_count", text("1")),
                    binding("end_datetime_utc", text("2026-12-23T09:09:45Z"))
                ]},
                "1": {"name": "summary", "binding_values": [
                    binding("title", text("T")),
                    binding("thumbnail_image_original", image("https://pbs.twimg.com/card_img/1/t")),
                    binding("end_datetime_utc", text("2026-12-23T09:09:45Z"))
                ]}
            }
        }))
        .await;
        assert_eq!(
            poll_extras(search(1, None).await),
            json!({
                "3": {
                    "pictures": [
                        ["https://pbs.twimg.com/card_img/3/a", 600, 400],
                        null,
                        ["https://pbs.twimg.com/card_img/3/c", 600, 400]
                    ],
                    "ends": null
                },
                "2": {"pictures": [null, null], "ends": "2026-12-23T09:09:45+00:00"}
            })
        );
        script(json!({ "cards": {} })).await;

        // Which posts are entries of their own: no ad, none in a conversation.
        script(json!({ "pages": [[980, { "ad": 981 }, 982]], "replies": {"982": 1} })).await;
        let Ok(SearchOutcome::Tweets(read)) = search(1, None).await else {
            panic!("expected posts");
        };
        let listed: Vec<(&str, bool)> = read.iter().map(|t| (&*t.id, t.listed)).collect();
        assert_eq!(listed, [("980", true), ("982", false)]);
        script(json!({ "pages": [], "replies": {} })).await;

        // Which posts X still has: nothing is told of one it holds back, nor
        // of one missing from a reply with errors.
        let there = |kind: &str| json!({ "result": { "__typename": kind } });
        let standing = async |ids: Value| {
            let request = json!({ "ids": ids }).to_string();
            let reply = runtime
                .call(&bridge, "standing", request, WAIT)
                .await
                .unwrap();
            read_standing_reply(&reply).unwrap()
        };
        let told = |told: &[(&str, bool)]| -> HashMap<String, bool> {
            told.iter().map(|(id, is)| (id.to_string(), *is)).collect()
        };
        script(json!({ "standing": {
            "970": there("Tweet"),
            "971": there("TweetWithVisibilityResults"),
            "972": there("TweetUnavailable")
        } }))
        .await;
        let asked = json!(["970", "971", "972", "973", "973", "x", 974]);
        assert_eq!(
            standing(asked.clone()).await,
            told(&[("970", true), ("971", true), ("973", false)])
        );
        assert_eq!(
            calls().await,
            json!([{ "tweets_by_ids": [970, 971, 972, 973] }])
        );
        script(json!({ "errors": [{ "message": "Timeout" }] })).await;
        assert_eq!(
            standing(asked.clone()).await,
            told(&[("970", true), ("971", true)])
        );
        script(json!({ "errors": null, "standing": "no account" })).await;
        assert_eq!(standing(asked).await, told(&[]));
        script(json!({ "standing": {} })).await;
        assert_eq!(standing(json!([])).await, told(&[]));
        assert_eq!(calls().await, json!([]), "nothing to ask about");

        // A post by its id, for the preview of a parent post, with what
        // twscrape leaves out of it: the author's label, X's translation and
        // the rest of its poll.
        script(json!({
            "authors": {"950": 901},
            "labels": {"901": {"label": {
                "userLabelType": "BusinessLabel",
                "description": "Initech",
                "badge": {"url": "https://pbs.twimg.com/initech_bigger.jpg"}
            }}},
            "quotes": {"950": 951},
            "translations": {"950": {
                "is_available": true,
                "data": {"translation": "Which one?", "source_language": "ja", "destination_language": "en"}
            }},
            "cards": {"950": {"name": "poll2choice_images", "binding_values": [
                binding("choice1_label", text("A")),
                binding("choice1_count", text("1")),
                binding("choice1_image_original", image("https://pbs.twimg.com/card_img/950/a")),
                binding("choice2_label", text("B")),
                binding("choice2_count", text("1")),
                binding("end_datetime_utc", text("2026-12-23T09:09:45Z"))
            ]}},
            "translatable": {"955": "in"},
            "made": {"955": "{\"result\":{\"text\":\"Look at it\"}}"},
            "details": {"952": "gone", "953": "no account", "954": "broken"},
            "accounts": [{ "active": true, "lock_seconds": 240, "queue": "TweetDetail" }]
        }))
        .await;
        let ask_post = async |id: Value| {
            let request = json!({ "id": id, "translate": true }).to_string();
            runtime.call(&bridge, "post", request, WAIT).await
        };
        let reply = ask_post(json!("950")).await.unwrap();
        let PostOutcome::Post(post) = read_post_reply(&reply, &Hashflags::default()).unwrap()
        else {
            panic!("expected a post");
        };
        let told = serde_json::to_value(&post).unwrap();
        assert_eq!(told["body"], "post 950");
        assert_eq!(told["published_at"], "2026-12-01T10:30:00Z");
        assert_eq!(told["author"]["handle"], "user901");
        assert_eq!(told["author"]["badges"][0]["label"], "Initech");
        assert_eq!(told["translation"]["text"], "Which one?");
        assert_eq!(told["poll"]["ends_at"], "2026-12-23T09:09:45Z");
        assert_eq!(
            told["poll"]["options"][0]["image"]["url"],
            "https://pbs.twimg.com/card_img/950/a?name=orig"
        );
        assert_eq!(told.get("quote"), None);
        assert_eq!(details().await, [json!(950)]);
        // The translation X can make and did not send is asked for with it,
        // once, and only where it is wanted.
        let request = json!({ "id": "955" }).to_string();
        let plain = runtime.call(&bridge, "post", request, WAIT).await.unwrap();
        let PostOutcome::Post(plain) = read_post_reply(&plain, &Hashflags::default()).unwrap()
        else {
            panic!("expected a post");
        };
        assert_eq!(plain.translation, None);
        for _ in 0..2 {
            let reply = ask_post(json!("955")).await.unwrap();
            let PostOutcome::Post(post) = read_post_reply(&reply, &Hashflags::default()).unwrap()
            else {
                panic!("expected a post");
            };
            let told = serde_json::to_value(&post).unwrap();
            assert_eq!(
                told["translation"],
                json!({"text": "Look at it", "source_language": "in"})
            );
        }
        let made: Vec<Value> = calls().await.as_array().unwrap().clone();
        let made = made.iter().filter(|call| call.get("asked").is_some());
        assert_eq!(made.count(), 1);
        script(json!({ "translatable": {}, "made": {} })).await;
        // It is remembered, for the post around it too, as is one looked up
        // for such a post.
        script(json!({ "pages": [[940]], "quotes": {"940": 941, "941": 950} })).await;
        assert_eq!(ask_post(json!("950")).await.unwrap(), reply);
        assert_eq!(nested(search(1, None).await), json!({"940": "post 950"}));
        assert_eq!(details().await, [] as [Value; 0]);
        ask_post(json!("300")).await.unwrap();
        assert_eq!(details().await, [] as [Value; 0]);
        // One X does not show is asked for again.
        script(json!({ "quotes": {} })).await;
        for _ in 0..2 {
            let reply = ask_post(json!("952")).await.unwrap();
            assert_eq!(
                read_post_reply(&reply, &Hashflags::default()).unwrap(),
                PostOutcome::Missing
            );
        }
        assert_eq!(details().await, [json!(952), json!(952)]);
        // What twscrape cannot read is a failure, and X's limit is one that
        // ends.
        assert!(ask_post(json!("954")).await.is_err());
        let reply = ask_post(json!("953")).await.unwrap();
        let PostOutcome::RateLimited { retry_after } =
            read_post_reply(&reply, &Hashflags::default()).unwrap()
        else {
            panic!("expected a rate limit");
        };
        let wait = retry_after.unwrap().as_secs();
        assert!((230..=240).contains(&wait), "{wait}");
        // What is no id is not asked about.
        script(json!({})).await;
        for odd in [
            json!("ada"),
            json!("../1"),
            json!(""),
            json!("²"),
            json!("123456789012345678901"),
            json!(7),
        ] {
            let reply = ask_post(odd).await.unwrap();
            assert_eq!(
                read_post_reply(&reply, &Hashflags::default()).unwrap(),
                PostOutcome::Missing
            );
        }
        assert_eq!(calls().await, json!([]));
        script(json!({
            "accounts": [], "cards": {}, "translations": {}, "authors": {}, "labels": {},
            "quotes": {}, "details": {}
        }))
        .await;

        // X's translation of a post's text is read off the page, where X
        // sent one: of a post, of the post it quotes, and of the post that
        // one quotes, off the reply asked for anyway.
        let translated = |outcome: anyhow::Result<SearchOutcome>| -> Value {
            let SearchOutcome::Tweets(tweets) = outcome.unwrap() else {
                panic!("expected tweets");
            };
            let mut found = serde_json::Map::new();
            for tweet in &tweets {
                let quoted = tweet.quoted_tweet.as_deref();
                let nested = quoted.and_then(|quoted| quoted.quoted_tweet.as_deref());
                for post in [Some(tweet), quoted, nested].into_iter().flatten() {
                    if let Some(translation) = &post.translation {
                        let said = json!([translation.translation, translation.source_language]);
                        found.insert(post.id.clone(), said);
                    }
                }
            }
            Value::Object(found)
        };
        let translation = |text: &str| {
            json!({
                "is_available": true,
                "data": {
                    "translation": text, "source_language": "ja", "destination_language": "en",
                    "entities": {"hashtags": [], "symbols": [], "urls": [], "user_mentions": []},
                    "associated_data": {}
                }
            })
        };
        script(json!({
            "pages": [[3, 2, 1]],
            "quotes": {"3": 40, "40": 400},
            "translations": {
                "3": translation("three"),
                // One X has not made, and one that says nothing.
                "2": {"is_available": false},
                "1": translation(" "),
                "40": translation("forty"),
                "400": translation("four hundred")
            }
        }))
        .await;
        assert_eq!(
            translated(search(1, None).await),
            json!({
                "3": ["three", "ja"], "40": ["forty", "ja"], "400": ["four hundred", "ja"]
            })
        );
        assert_eq!(details().await, [json!(400)]);
        // A post asked for is remembered with its translation.
        script(json!({ "translations": {} })).await;
        assert_eq!(
            translated(search(1, None).await),
            json!({"400": ["four hundred", "ja"]})
        );
        assert_eq!(details().await, [] as [Value; 0]);
        script(json!({ "quotes": {} })).await;

        // The posts X can translate and sent no translation with are told
        // apart, and asked for by themselves, once each.
        let line = |result: Value| json!({ "result": result }).to_string();
        let streamed = [
            line(json!({"content_type": "POST", "text": "Read"})),
            line(json!({"content_type": "POST", "text": " https://t.co/a"})),
            line(json!({"content_type": "POST", "entities": {"urls": [
                {"url": "https://t.co/a", "display_url": "a.example", "expanded_url": "https://a.example/"}
            ]}})),
        ]
        .join("\n");
        script(json!({
            "pages": [[65, 64, 63, 62, 61]],
            "quotes": {"62": 66},
            "translations": {"64": translation("sixty-four")},
            "translatable": {"65": "ja", "64": "ja", "62": "ko", "66": "de", "61": "in"},
            "made": {
                "65": streamed,
                "62": line(json!({"text": "whole", "entities": {}})),
                // It gave up on the way.
                "66": format!("{}\n{}", line(json!({"text": "ha"})), json!({"errors": []})),
                "61": 429
            }
        }))
        .await;
        let untranslated = |outcome: anyhow::Result<SearchOutcome>| -> Vec<tweet::Untranslated> {
            let SearchOutcome::Tweets(tweets) = outcome.unwrap() else {
                panic!("expected tweets");
            };
            let mut found: Vec<_> = tweets.iter().flat_map(Tweet::untranslated_posts).collect();
            found.sort_by(|a, b| b.id.cmp(&a.id));
            found
        };
        let translate = async |posts: Vec<tweet::Untranslated>, reserve: u32| {
            let request = serde_json::to_string(&TranslateRequest { posts, reserve }).unwrap();
            let reply = runtime
                .call(&bridge, "translate", request, WAIT)
                .await
                .unwrap();
            let mut told = read_translate_reply(&reply).unwrap();
            told.asked.sort();
            told
        };
        let asked = async || -> Vec<Value> {
            let calls = calls().await;
            let asked = calls.as_array().unwrap().iter();
            asked
                .filter(|call| call.get("asked").is_some())
                .map(|call| call["json"]["id"].clone())
                .collect()
        };
        let due = untranslated(search(1, None).await);
        assert_eq!(
            serde_json::to_value(&due).unwrap(),
            json!([
                {"id": "66", "language": "de"}, {"id": "65", "language": "ja"},
                {"id": "62", "language": "ko"}, {"id": "61", "language": "in"}
            ])
        );
        assert!(asked().await.is_empty(), "a read asks for none itself");
        let told = translate(due.clone(), 0).await;
        // X's limit was met at the last: it has had no turn.
        assert_eq!(told.asked, ["62", "65", "66"]);
        assert_eq!(told.made.len(), 2);
        assert_eq!(told.made["62"].translation, "whole");
        let whole = &told.made["65"];
        assert_eq!(whole.translation, "Read https://t.co/a");
        assert_eq!(whole.source_language.as_deref(), Some("ja"));
        assert_eq!(
            whole.entities.urls[0].expanded_url.as_deref(),
            Some("https://a.example/")
        );
        // What came of it is remembered, and read again with the post; until
        // the limit ends nothing more is asked.
        script(json!({})).await;
        let left = untranslated(search(1, None).await);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, "61");
        assert_eq!(
            translated(search(1, None).await),
            json!({
                "65": ["Read https://t.co/a", "ja"], "64": ["sixty-four", "ja"], "62": ["whole", "ko"]
            })
        );
        assert_eq!(translate(due, 0).await.asked, ["62", "65", "66"]);
        assert_eq!(translate(left, 0).await, Translations::default());
        assert!(asked().await.is_empty());
        script(json!({ "quotes": {}, "translations": {}, "translatable": {}, "made": {} })).await;

        // The reply has X's rate limit on searches as its last response told
        // it: none until one does.
        let budget = async || -> Option<Budget> {
            let request = SearchRequest {
                query: "rust".into(),
                product: Product::Latest,
                max_pages: 2,
                since_id: None,
            };
            let request = serde_json::to_string(&request).unwrap();
            let reply = runtime
                .call(&bridge, "search", request, WAIT)
                .await
                .unwrap();
            read_search_reply(&reply).unwrap().1
        };
        let left = |remaining: u32| {
            Some(Budget {
                limit: 50,
                remaining,
                reset_at: chrono::DateTime::from_timestamp(1_800_000_900, 0).unwrap(),
            })
        };
        script(json!({ "pages": [[9, 8], [7, 6], [5, 4]] })).await;
        assert_eq!(budget().await, None);
        // Two pages are two requests.
        script(json!({ "limit": {"limit": 50, "remaining": 40, "reset": 1_800_000_900} })).await;
        assert_eq!(budget().await, left(38));
        // A response without posts counts too, though twscrape passes none on.
        script(json!({ "pages": ["nothing", "nothing"] })).await;
        assert_eq!(budget().await, left(36));
        // One without the headers leaves the budget as it was.
        script(json!({ "pages": [[1]], "limit": null })).await;
        assert_eq!(budget().await, left(36));
        // The limit met after a page: nothing is left.
        script(json!({ "pages": [[9, 8], "no account"] })).await;
        assert_eq!(budget().await, left(0));

        let home = async |timeline: HomeTimeline, max_pages: u32, since_id: Option<u64>| {
            let request = HomeRequest {
                timeline,
                max_pages,
                since_id,
            };
            let reply = runtime
                .call(
                    &bridge,
                    "home",
                    serde_json::to_string(&request).unwrap(),
                    WAIT,
                )
                .await
                .unwrap();
            parse_search_reply(&reply)
        };
        // Following, newest first: read back to a post already seen, as a
        // search is, without ads.
        script(json!({ "pages": [[9, 8], [7, 6], [5, 4]] })).await;
        assert_eq!(
            ids(home(HomeTimeline::Following, 5, Some(7)).await),
            [6, 7, 8, 9]
        );
        let toggles = json!({"withArticleRichContentState": true, "withArticlePlainText": false});
        assert_eq!(
            calls().await,
            json!([
                {
                    "op": "OU8f68yfaJlbpTNIeZc33Q/HomeLatestTimeline",
                    "kv": {
                        "count": 20, "enableRanking": false,
                        "includePromotedContent": false, "requestContext": "launch"
                    },
                    "toggles": toggles
                },
                {"page": [9, 8]},
                {"page": [7, 6]}
            ])
        );
        // Ads are left out, and an old one does not stop the reading early.
        script(json!({ "pages": [[9, {"ad": 3}, 8], [7, 6], [5, 4]] })).await;
        assert_eq!(
            ids(home(HomeTimeline::Following, 5, Some(7)).await),
            [6, 7, 8, 9]
        );
        script(json!({ "pages": [[9, 8], [7, 6], [5, 4]] })).await;
        // Following, ranked by X.
        script(json!({})).await;
        assert_eq!(ids(home(HomeTimeline::Popular, 1, None).await), [8, 9]);
        assert_eq!(
            calls().await[0],
            json!({
                "op": "OU8f68yfaJlbpTNIeZc33Q/HomeLatestTimeline",
                "kv": {
                    "count": 20, "enableRanking": true,
                    "includePromotedContent": false, "requestContext": "launch"
                },
                "toggles": toggles
            })
        );
        // For You is a timeline of its own.
        script(json!({})).await;
        assert_eq!(ids(home(HomeTimeline::ForYou, 1, None).await), [8, 9]);
        assert_eq!(
            calls().await[0],
            json!({
                "op": "x_pyAlrvLS_gpSMHQGEoLQ/HomeTimeline",
                "kv": {
                    "count": 20, "includePromotedContent": false,
                    "requestContext": "launch", "withCommunity": true
                },
                "toggles": toggles
            })
        );
        // Rate limited: how long for comes from the lock on its own queue.
        script(json!({
            "pages": ["no account"],
            "accounts": [
                { "active": true, "lock_seconds": 900 },
                { "active": true, "lock_seconds": 240, "queue": "HomeLatestTimeline" }
            ]
        }))
        .await;
        let SearchOutcome::RateLimited { retry_after } =
            home(HomeTimeline::Following, 3, None).await.unwrap()
        else {
            panic!("expected a rate limit");
        };
        let wait = retry_after.unwrap().as_secs();
        assert!((230..=240).contains(&wait), "{wait}");

        // The account is rate limited: how long for comes from its lock.
        script(json!({
            "pages": ["no account"],
            "accounts": [{ "active": true, "lock_seconds": 600 }]
        }))
        .await;
        let SearchOutcome::RateLimited { retry_after } = search(3, None).await.unwrap() else {
            panic!("expected a rate limit");
        };
        let wait = retry_after.unwrap().as_secs();
        assert!((590..=600).contains(&wait), "{wait}");

        // Pages read before the limit hit are kept.
        script(json!({ "pages": [[9, 8], "no account"] })).await;
        assert_eq!(ids(search(3, None).await), [8, 9]);

        // X rejected the session: twscrape deactivated the account.
        script(json!({
            "pages": ["no account"],
            "accounts": [{ "active": false, "error_msg": "(32) Could not authenticate you" }]
        }))
        .await;
        let err = search(3, None).await.unwrap_err();
        assert!(
            err.to_string().contains("(32) Could not authenticate you"),
            "{err}"
        );

        // X suspended the account: twscrape keeps it active, but not for
        // searches. That is no rate limit, which would end.
        script(json!({
            "pages": ["no account"],
            "accounts": [{ "active": true, "restricted": true }]
        }))
        .await;
        let err = search(3, None).await.unwrap_err();
        assert!(err.to_string().contains("X suspended the account"), "{err}");
        // What it may still ask for has X's rate limits as before.
        script(json!({
            "pages": ["no account"],
            "accounts": [{ "active": true, "restricted": true, "lock_seconds": 600 }]
        }))
        .await;
        assert!(matches!(
            search(3, None).await.unwrap(),
            SearchOutcome::RateLimited { .. }
        ));

        let trends_at = async |category: TrendCategory, place: Option<u32>| {
            let request = TrendsRequest { category, place };
            let reply = runtime
                .call(
                    &bridge,
                    "trends",
                    serde_json::to_string(&request).unwrap(),
                    WAIT,
                )
                .await
                .unwrap();
            parse_trends_reply(&reply)
        };
        let trends = async |category: TrendCategory| trends_at(category, None).await;
        let trend = |name: &str, rank: u32| json!({ "name": name, "rank": rank.to_string() });

        // One page is the whole list, in X's order; the rest is never read.
        script(json!({
            "trends": [[trend("b", 1), trend("a", 2)], [trend("c", 3)]],
            "accounts": [{ "active": true }]
        }))
        .await;
        let TrendsOutcome::Trends(found) = trends(TrendCategory::News).await.unwrap() else {
            panic!("expected trends");
        };
        assert_eq!(
            found.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
            ["b", "a"]
        );
        assert_eq!(
            calls().await,
            json!([{"trends": "news"}, {"closed": "news"}])
        );
        // "For you" is the timeline twscrape does not name.
        script(json!({})).await;
        trends(TrendCategory::ForYou).await.unwrap();
        assert_eq!(
            calls().await,
            json!([
                {"trends": "VGltZWxpbmU6DAC2CwABAAAAB2Zvcl95b3UAAA=="},
                {"closed": "VGltZWxpbmU6DAC2CwABAAAAB2Zvcl95b3UAAA=="}
            ])
        );

        // A place's trends come from the endpoint for places, not a tab.
        script(
            json!({ "place": [{"name": "#CRYMUN", "tweet_volume": 11040}, {"name": "Palace"}] }),
        )
        .await;
        let TrendsOutcome::Trends(found) = trends_at(TrendCategory::Trending, Some(44418))
            .await
            .unwrap()
        else {
            panic!("expected trends");
        };
        assert_eq!(
            found
                .iter()
                .map(|t| (t.name.as_str(), t.tweet_volume))
                .collect::<Vec<_>>(),
            [("#CRYMUN", Some(11040)), ("Palace", None)]
        );
        assert_eq!(
            calls().await,
            json!([
                {"queue": "TrendsPlace"},
                {"get": "https://x.com/i/api/1.1/trends/place.json", "params": {"id": "44418"}}
            ])
        );
        // Rate limited, from the lock on the places' queue.
        script(json!({
            "place": "no account",
            "accounts": [{ "active": true, "lock_seconds": 120, "queue": "TrendsPlace" }]
        }))
        .await;
        let TrendsOutcome::RateLimited { retry_after } =
            trends_at(TrendCategory::Trending, Some(44418))
                .await
                .unwrap()
        else {
            panic!("expected a rate limit");
        };
        assert!(retry_after.unwrap().as_secs() <= 120);
        script(json!({ "place": [], "accounts": [{ "active": true }] })).await;

        // The reply has the budget of the queue asked: the tabs', or the
        // places'.
        let budget = async |place: Option<u32>| -> Option<u32> {
            let request = TrendsRequest {
                category: TrendCategory::Trending,
                place,
            };
            let request = serde_json::to_string(&request).unwrap();
            let reply = runtime
                .call(&bridge, "trends", request, WAIT)
                .await
                .unwrap();
            let budget = read_trends_reply(&reply).unwrap().1?;
            Some(budget.remaining)
        };
        script(json!({ "trends": [[trend("a", 1)]] })).await;
        assert_eq!(budget(None).await, None);
        assert_eq!(budget(Some(44418)).await, None);
        script(json!({ "limit": {"limit": 75, "remaining": 75, "reset": 1_800_000_900} })).await;
        assert_eq!(budget(None).await, Some(74));
        assert_eq!(budget(Some(44418)).await, Some(73));
        assert_eq!(budget(None).await, Some(72));
        script(json!({ "limit": null })).await;
        assert_eq!(budget(Some(44418)).await, Some(73));

        // Broadcasts and Spaces: what the cards of the posts read are for,
        // with what X tells of each when asked, and whose each is.
        let value = |key: &str, value: Value| json!({ "key": key, "value": value });
        let text =
            |key: &str, text: &str| value(key, json!({ "string_value": text, "type": "STRING" }));
        let picture = json!({ "url": "https://pbs.twimg.com/t.jpg", "width": 600, "height": 337 });
        script(json!({
            "pages": [[4, 3, 2, 1]],
            "authors": {"1": 90},
            "replies": {},
            "quotes": {},
            "profiles": {"91": "https://pbs.twimg.com/91.jpg"},
            "accounts": [],
            "cards": {
                "1": {"name": "745291183405076480:broadcast", "binding_values": [
                    text("broadcast_id", "1bRoAdCaSt"),
                    text("broadcast_title", "Launch"),
                    text("broadcaster_twitter_id", "90"),
                    value("broadcast_is_high_latency", json!({ "boolean_value": true, "type": "BOOLEAN" })),
                    value("broadcast_thumbnail", json!({ "image_value": picture, "type": "IMAGE" })),
                    value("site", json!({ "user_value": {"id_str": "90"}, "type": "USER" }))
                ]},
                // The Periscope card names its broadcast in its link alone.
                "2": {"name": "3691233323:periscope_broadcast", "binding_values": [
                    text("url", "https://www.pscp.tv/w/1pErIsCoPe?t=1"),
                    text("title", "Old")
                ]},
                "3": {"name": "3691233323:audiospace", "binding_values": [
                    text("id", "1sPaCe"),
                    text("card_url", "https://t.co/s")
                ]},
                "4": {"name": "summary", "binding_values": [text("title", "A page")]}
            },
            "shows": {
                "1bRoAdCaSt": {
                    "state": "RUNNING", "status": "Launch", "media_key": "28_1",
                    "twitter_user_id": "90", "total_watching": "7", "chat_token": "secret"
                },
                "1pErIsCoPe": {"state": "ENDED", "twitter_user_id": "91"}
            },
            "spaces": {"1sPaCe": {
                "state": "Running", "media_key": "28_2", "title": "Talk", "tweet_results": {},
                "creator_results": {"result": {
                    "rest_id": "92", "is_blue_verified": true,
                    "legacy": {
                        "screen_name": "host", "name": "Host",
                        "profile_image_url_https": "https://pbs.twimg.com/92_normal.jpg"
                    }
                }}
            }}
        }))
        .await;
        let request = SearchRequest {
            query: "rust".into(),
            product: Product::Latest,
            max_pages: 1,
            since_id: None,
        };
        let request = serde_json::to_string(&request).unwrap();
        let reply = runtime
            .call(&bridge, "search", request, WAIT)
            .await
            .unwrap();
        assert!(!reply.contains("secret"), "{reply}");
        let told: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(
            told["broadcasts"],
            json!({
                "1": {
                    "kind": "broadcast", "id": "1bRoAdCaSt",
                    "card": {
                        "broadcast_id": "1bRoAdCaSt", "broadcast_title": "Launch",
                        "broadcaster_twitter_id": "90", "broadcast_is_high_latency": true,
                        "broadcast_thumbnail": picture
                    },
                    "info": {
                        "state": "RUNNING", "status": "Launch", "media_key": "28_1",
                        "total_watching": "7", "twitter_user_id": "90"
                    },
                    // Its broadcaster wrote a post read.
                    "user": {
                        "id_str": "90", "username": "user90",
                        "profileImageUrl": "https://pbs.twimg.com/90.jpg"
                    }
                },
                "2": {
                    "kind": "broadcast", "id": "1pErIsCoPe",
                    "card": {"url": "https://www.pscp.tv/w/1pErIsCoPe?t=1", "title": "Old"},
                    "info": {"state": "ENDED", "twitter_user_id": "91"},
                    // Its broadcaster is asked for.
                    "user": {
                        "id_str": "91", "username": "user91",
                        "profileImageUrl": "https://pbs.twimg.com/91.jpg"
                    }
                },
                "3": {
                    "kind": "space", "id": "1sPaCe",
                    "card": {"id": "1sPaCe", "card_url": "https://t.co/s"},
                    "info": {"state": "Running", "title": "Talk", "media_key": "28_2"},
                    "user": {
                        "id_str": "92", "url": "https://x.com/host", "username": "host",
                        "displayname": "Host",
                        "profileImageUrl": "https://pbs.twimg.com/92_normal.jpg",
                        "protected": null, "blue": true, "blueType": null
                    }
                }
            })
        );
        // The posts read know them.
        let SearchOutcome::Tweets(tweets) = parse_search_reply(&reply).unwrap() else {
            panic!("expected tweets");
        };
        let of = |id: &str| -> tweet::Playing {
            let tweet = tweets.iter().find(|tweet| tweet.id == id).unwrap();
            tweet.playing.clone().unwrap_or_default()
        };
        assert_eq!(of("1").state(), tweet::PlayingState::Live);
        assert_eq!(of("1").user.unwrap().username, "user90");
        // Only the card values Overlord reads are kept.
        let mut kept: Vec<String> = of("1").card.into_keys().collect();
        kept.sort_unstable();
        assert_eq!(kept, ["broadcast_thumbnail", "broadcast_title"]);
        assert_eq!(of("3").info.unwrap().title, "Talk");
        assert!(
            tweets
                .iter()
                .find(|tweet| tweet.id == "4")
                .unwrap()
                .playing
                .is_none()
        );
        // The broadcasts were asked about in one request, the Space in another.
        let asked = calls().await;
        let asked = asked.as_array().unwrap();
        let shows: Vec<&Value> = asked
            .iter()
            .filter(|call| {
                call["get"]
                    .as_str()
                    .is_some_and(|url| url.contains("broadcasts/show"))
            })
            .collect();
        assert_eq!(shows.len(), 1, "{asked:?}");
        let mut ids: Vec<&str> = shows[0]["params"]["ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|id| id.as_str().unwrap())
            .collect();
        ids.sort_unstable();
        assert_eq!(ids, ["1bRoAdCaSt", "1pErIsCoPe"]);
        let spaces = |asked: &[Value]| -> Vec<Value> {
            let asked = asked.iter().filter(|call| {
                call["op"]
                    .as_str()
                    .is_some_and(|op| op.ends_with("/AudioSpaceById"))
            });
            asked.map(|call| call["kv"]["id"].clone()).collect()
        };
        assert_eq!(spaces(asked), [json!("1sPaCe")]);

        // Asked again for posts stored while they ran: the broadcasts anew;
        // a Space that had not ended is kept for a minute, X's limit on
        // Spaces stops the asking, and an id that is none is not asked.
        script(json!({
            "pages": [],
            "cards": {},
            "shows": {"1bRoAdCaSt": {"state": "ENDED", "end_ms": 5, "chat_token": "secret"}},
            "spaces": {"1sPaCe": {"state": "Ended"}, "1oThEr": "no account", "1lAtEr": {"state": "Ended"}}
        }))
        .await;
        let request = json!({
            "broadcasts": ["1bRoAdCaSt", "1gOnE", "bad id!", 7],
            "spaces": ["1sPaCe", "1oThEr", "1lAtEr"]
        });
        let reply = runtime
            .call(&bridge, "states", request.to_string(), WAIT)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&reply).unwrap(),
            json!({
                "status": "ok",
                "broadcasts": {"1bRoAdCaSt": {"state": "ENDED", "end_ms": 5}},
                "spaces": {"1sPaCe": {"state": "Running", "title": "Talk", "media_key": "28_2"}},
                // Whose the Space is: a post read before X told of it has no one to name.
                "hosts": {"1sPaCe": told["broadcasts"]["3"]["user"]}
            })
        );
        let states = read_states_reply(&reply).unwrap();
        assert_eq!(states.broadcasts["1bRoAdCaSt"].end, Some(5));
        assert_eq!(states.spaces["1sPaCe"].state, "Running");
        assert_eq!(states.hosts["1sPaCe"].username, "host");
        let asked = calls().await;
        let asked = asked.as_array().unwrap();
        assert_eq!(spaces(asked), [json!("1oThEr")]);
        let show = asked.iter().find(|call| call["get"].is_string()).unwrap();
        assert_eq!(show["params"]["ids"], json!(["1bRoAdCaSt", "1gOnE"]));
        // X's limit on broadcasts leaves them out, and fails nothing.
        script(json!({ "shows": "no account", "spaces": {} })).await;
        let reply = runtime
            .call(
                &bridge,
                "states",
                json!({ "broadcasts": ["1bRoAdCaSt"] }).to_string(),
                WAIT,
            )
            .await
            .unwrap();
        assert_eq!(read_states_reply(&reply).unwrap(), States::default());

        // Not every Space of a read may be asked about: the newest posts'
        // are first, however the page lists them, so that the top of the
        // feed is whole.
        script(json!({
            "pages": [[11, 13, 12]],
            "cards": {
                "11": {"name": "3691233323:audiospace", "binding_values": [text("id", "1oLdEsT")]},
                "12": {"name": "3691233323:audiospace", "binding_values": [text("id", "1mIdDlE")]},
                "13": {"name": "3691233323:audiospace", "binding_values": [text("id", "1nEwEsT")]}
            },
            "shows": {},
            "spaces": {"1nEwEsT": {"state": "Running"}, "1mIdDlE": "no account", "1oLdEsT": {"state": "Running"}}
        }))
        .await;
        let request = serde_json::to_string(&SearchRequest {
            query: "rust".into(),
            product: Product::Latest,
            max_pages: 1,
            since_id: None,
        })
        .unwrap();
        let reply = runtime
            .call(&bridge, "search", request, WAIT)
            .await
            .unwrap();
        let told: Value = serde_json::from_str(&reply).unwrap();
        // X's limit met at the second: the newest is told of, the others wait.
        assert_eq!(
            told["broadcasts"]["13"]["info"],
            json!({"state": "Running"})
        );
        assert_eq!(told["broadcasts"]["12"]["info"], json!(null));
        assert_eq!(told["broadcasts"]["11"]["info"], json!(null));
        assert_eq!(
            spaces(calls().await.as_array().unwrap()),
            [json!("1nEwEsT"), json!("1mIdDlE")]
        );

        // Where a media key plays from now.
        script(json!({
            "streams": {"28_1": "https://prod.video.pscp.tv/live.m3u8?type=live", "28_9": "no account"},
            "accounts": [{ "active": true, "lock_seconds": 120, "queue": "LiveVideoStream" }]
        }))
        .await;
        let stream = async |key: &str| {
            let reply = runtime
                .call(
                    &bridge,
                    "stream",
                    json!({ "media_key": key }).to_string(),
                    WAIT,
                )
                .await
                .unwrap();
            assert!(!reply.contains("secret"), "{reply}");
            read_stream_reply(&reply).unwrap()
        };
        assert_eq!(
            stream("28_1").await,
            StreamOutcome::Stream("https://prod.video.pscp.tv/live.m3u8?type=live".into())
        );
        // X has nothing to play by it.
        assert_eq!(stream("28_404").await, StreamOutcome::Missing);
        let StreamOutcome::RateLimited { retry_after } = stream("28_9").await else {
            panic!("expected a rate limit");
        };
        let wait = retry_after.unwrap().as_secs();
        assert!((110..=120).contains(&wait), "{wait}");
        // A key that is none of X's is not asked about.
        script(json!({})).await;
        assert_eq!(stream("28_1/../../secrets").await, StreamOutcome::Missing);
        assert_eq!(calls().await, json!([]));
        script(json!({ "accounts": [] })).await;

        // The assets posts name by their cashtags: read off the page, by post
        // id, for nothing. A cashtag X knows no asset by has no `tag`.
        let symbol = |text: &str, at: u32, name: Option<&str>| match name {
            Some(name) => json!({
                "indices": [at, at + 5], "text": text,
                "tag": {
                    "rest_id": text,
                    "info": {"info": {"name": name, "ticker": text, "tradable_platforms": [{"name": "E*TRADE"}]}}
                }
            }),
            None => json!({"indices": [at, at + 5], "text": text}),
        };
        script(json!({
            "pages": [[21, 22, 23, 24]],
            "cards": {}, "translations": {},
            "quotes": {"24": 25},
            "symbols": {
                // In the text's order, once each, and only what X knows.
                "21": [symbol("TSLA", 40, Some("Tesla Inc")), symbol("SPCX", 24, Some("SpaceX")),
                       symbol("NOPE", 30, None), symbol("SPCX", 60, Some("SpaceX"))],
                "22": [symbol("NOPE", 0, None)],
                // A long post's are those of its whole text.
                "23": [symbol("NVDA", 3, Some("Nvidia Corp"))],
                // A quoted post has its own.
                "25": [symbol("MU", 0, Some("Micron Technology, Inc")), "odd", {"tag": 7}]
            },
            "long_symbols": {
                "23": [symbol("NVDA", 3, Some("Nvidia Corp")), symbol("INTC", 300, Some("Intel Corp"))]
            }
        }))
        .await;
        let request = serde_json::to_string(&SearchRequest {
            query: "$SPCX".into(),
            product: Product::Latest,
            max_pages: 1,
            since_id: None,
        })
        .unwrap();
        let reply = runtime
            .call(&bridge, "search", request, WAIT)
            .await
            .unwrap();
        let told: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(
            told["stocks"],
            json!({
                "21": [{"symbol": "SPCX", "name": "SpaceX"}, {"symbol": "TSLA", "name": "Tesla Inc"}],
                "23": [{"symbol": "NVDA", "name": "Nvidia Corp"}, {"symbol": "INTC", "name": "Intel Corp"}],
                "25": [{"symbol": "MU", "name": "Micron Technology, Inc"}]
            })
        );
        let SearchOutcome::Tweets(tweets) = parse_search_reply(&reply).unwrap() else {
            panic!("expected tweets");
        };
        let by_id = |id: &str| tweets.iter().find(|tweet| tweet.id == id).unwrap();
        assert_eq!(post::post(by_id("21")).stock.unwrap().symbol, "SPCX");
        assert_eq!(post::post(by_id("22")).stock, None);
        assert_eq!(by_id("24").stocks, []);
        let quoted = by_id("24").quoted_tweet.as_ref().unwrap();
        assert_eq!(quoted.stocks[0].symbol, "MU");
        // No request but the page's.
        let asked = calls().await;
        let ops = asked.as_array().unwrap().iter();
        assert_eq!(ops.filter(|call| call["op"].is_string()).count(), 1);
        script(json!({ "pages": [], "symbols": {}, "long_symbols": {}, "quotes": {} })).await;

        // The label X shows beside an account's name (the organization it
        // belongs to) is read off the page, by user id, for nothing: of a
        // post's author, of a quoted post's, and of the author of the post
        // that one quotes, off the reply asked for anyway.
        let label = |name: &str| {
            json!({"label": {
                "badge": {"url": format!("https://pbs.twimg.com/profile_images/1/{name}_bigger.jpg")},
                "description": name,
                "url": {"url": format!("https://twitter.com/{name}"), "urlType": "DeepLink"},
                "userLabelDisplayType": "Badge",
                "userLabelType": "BusinessLabel"
            }})
        };
        let passed_on = |name: &str| {
            json!({
                "userLabelType": "BusinessLabel",
                "description": name,
                "badge": {"url": format!("https://pbs.twimg.com/profile_images/1/{name}_bigger.jpg")},
                "url": {"url": format!("https://twitter.com/{name}"), "urlType": "DeepLink"}
            })
        };
        script(json!({
            "pages": [[31, 32, 33]],
            "authors": {"31": 310, "32": 320, "33": 330, "34": 340, "35": 350},
            "quotes": {"33": 34, "34": 35},
            "labels": {
                "310": label("Acme"),
                // An account without one, and one whose label is no object.
                "320": {},
                "330": {"label": "odd"},
                "340": label("Globex"),
                "350": label("Initech")
            }
        }))
        .await;
        let request = serde_json::to_string(&SearchRequest {
            query: "from:acme".into(),
            product: Product::Latest,
            max_pages: 1,
            since_id: None,
        })
        .unwrap();
        let reply = runtime
            .call(&bridge, "search", request.clone(), WAIT)
            .await
            .unwrap();
        let told: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(
            told["affiliations"],
            json!({
                "310": passed_on("Acme"), "340": passed_on("Globex"), "350": passed_on("Initech")
            })
        );
        assert_eq!(details().await, [json!(35)]);
        let SearchOutcome::Tweets(tweets) = parse_search_reply(&reply).unwrap() else {
            panic!("expected tweets");
        };
        let by_id = |id: &str| tweets.iter().find(|tweet| tweet.id == id).unwrap();
        let labelled = |tweet: &Tweet| Some(tweet.user.affiliation.as_ref()?.description.clone());
        assert_eq!(labelled(by_id("31")).as_deref(), Some("Acme"));
        assert_eq!(labelled(by_id("32")), None);
        assert_eq!(labelled(by_id("33")), None);
        let quoted = by_id("33").quoted_tweet.as_deref().unwrap();
        assert_eq!(labelled(quoted).as_deref(), Some("Globex"));
        let nested = quoted.quoted_tweet.as_deref().unwrap();
        assert_eq!(labelled(nested).as_deref(), Some("Initech"));
        // The badge is the organization's picture as it uploaded it, and its
        // account.
        assert_eq!(
            serde_json::to_value(post::post(by_id("31")).author.badges).unwrap(),
            json!([{
                "label": "Acme", "image": "https://pbs.twimg.com/profile_images/1/Acme.jpg",
                "handle": "Acme", "url": "https://x.com/Acme"
            }])
        );
        // A post asked for is remembered with its author's label; nothing is
        // asked for the sake of one.
        script(json!({ "labels": {} })).await;
        let reply = runtime
            .call(&bridge, "search", request, WAIT)
            .await
            .unwrap();
        let told: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(told["affiliations"], json!({"350": passed_on("Initech")}));
        assert_eq!(details().await, [] as [Value; 0]);
        script(json!({ "pages": [], "authors": {}, "quotes": {} })).await;

        // What is disclosed about posts is read off the page, by post id,
        // for nothing: a post's, a quoted post's, and that of the post that
        // one quotes, off the reply asked for anyway, which is remembered.
        let ai = json!({"ai_generated_disclosure": {
            "ai_generated_detection_source": "C2paClient", "can_edit": false,
            "has_ai_generated_media": true
        }});
        let paid = json!({"advertising_disclosure": {"is_paid_promotion": true}});
        script(json!({
            "pages": [[41, 42, 43, 44]],
            "quotes": {"43": 45, "45": 46},
            "disclosures": {"41": ai, "42": {}, "44": {"ai_generated_disclosure": 7}, "45": paid, "46": ai}
        }))
        .await;
        let request = serde_json::to_string(&SearchRequest {
            query: "ai".into(),
            product: Product::Latest,
            max_pages: 1,
            since_id: None,
        })
        .unwrap();
        for lookups in [vec![json!(46)], vec![]] {
            let reply = runtime
                .call(&bridge, "search", request.clone(), WAIT)
                .await
                .unwrap();
            assert_eq!(details().await, lookups);
            let told: Value = serde_json::from_str(&reply).unwrap();
            assert_eq!(
                told["disclosures"],
                json!({"41": ai, "44": {"ai_generated_disclosure": 7}, "45": paid, "46": ai})
            );
            let SearchOutcome::Tweets(tweets) = parse_search_reply(&reply).unwrap() else {
                panic!("expected tweets");
            };
            let shown = |id: &str| {
                let tweet = tweets.iter().find(|tweet| tweet.id == id).unwrap();
                serde_json::to_value(post::post(tweet)).unwrap()
            };
            let made_with_ai = json!([{"label": "Made with AI", "kind": "ai"}]);
            assert_eq!(shown("41")["disclosures"], made_with_ai);
            // One that cannot be read costs only itself.
            for none in ["42", "43", "44"] {
                assert!(shown(none).get("disclosures").is_none());
            }
            let quote = &shown("43")["quote"];
            assert_eq!(
                quote["disclosures"],
                json!([{"label": "Paid partnership", "kind": "paid"}])
            );
            assert_eq!(quote["quote"]["disclosures"], made_with_ai);
            // Forgotten by the script, remembered by the bridge.
            script(json!({ "pages": [[41, 42, 43, 44]] })).await;
        }
        script(json!({ "pages": [], "quotes": {}, "disclosures": {} })).await;

        // So are the accounts tagged in posts' pictures, each once however
        // many of a post's pictures they are in.
        let tag = |name: &str, handle: &str| json!({"type": "user", "user_id": "9", "name": name, "screen_name": handle});
        let grey = tag("GREY FIVE NINE", "G59RECORDS");
        script(json!({
            "pages": [[51, 52, 53, 54]],
            "quotes": {"53": 55, "55": 56},
            "tags": {
                "51": [[grey], [tag("Ada", "ada"), grey]],
                "52": [[]],
                "54": [[{"type": "place", "screen_name": "x"}, {"type": "user"}, 7]],
                "55": [[tag("Ada", "ada")]],
                "56": [[grey]]
            }
        }))
        .await;
        let request = serde_json::to_string(&SearchRequest {
            query: "tags".into(),
            product: Product::Latest,
            max_pages: 1,
            since_id: None,
        })
        .unwrap();
        for lookups in [vec![json!(56)], vec![]] {
            let reply = runtime
                .call(&bridge, "search", request.clone(), WAIT)
                .await
                .unwrap();
            assert_eq!(details().await, lookups);
            let SearchOutcome::Tweets(tweets) = parse_search_reply(&reply).unwrap() else {
                panic!("expected tweets");
            };
            let shown = |id: &str| {
                let tweet = tweets.iter().find(|tweet| tweet.id == id).unwrap();
                serde_json::to_value(post::post(tweet)).unwrap()
            };
            let grey = json!({
                "name": "GREY FIVE NINE", "handle": "G59RECORDS", "url": "https://x.com/G59RECORDS"
            });
            let ada = json!({"name": "Ada", "handle": "ada", "url": "https://x.com/ada"});
            assert_eq!(shown("51")["tagged"], json!([grey, ada]));
            for none in ["52", "53", "54"] {
                assert!(shown(none).get("tagged").is_none());
            }
            let quote = &shown("53")["quote"];
            assert_eq!(quote["tagged"], json!([ada]));
            assert_eq!(quote["quote"]["tagged"], json!([grey]));
            // Forgotten by the script, remembered by the bridge.
            script(json!({ "pages": [[51, 52, 53, 54]] })).await;
        }
        script(json!({ "pages": [], "quotes": {}, "tags": {} })).await;

        // What an asset trades at: X's card for a cashtag, one request.
        script(json!({
            "assets": {
                "SPCX": {
                    "finance_asset_data": {"asset": {
                        "background_url": "https://abs.twimg.com/finance/v1/stock/SPCX_background.png",
                        "logo_url": "https://abs.twimg.com/finance/v1/stock/SPCX.png",
                        "name": "SpaceX", "ticker": "SPCX",
                        "quote": {
                            "change_24h_percent": -0.9356,
                            "price": {"currency_code": "USD", "nanos": 349999999, "units": "150"}
                        },
                        "stock": {"currency": "USD", "exchange_short_name": "NASDAQ"}
                    }},
                    "finance_chart_data": {
                        "data_points": [
                            {"open": {"units": "151"}, "price": {"currency_code": "USD", "nanos": 0, "units": "151"},
                             "timestamp": 1797930000000u64, "volume": 12},
                            {"open": {"units": "151"}, "price": {"nanos": 349999999, "units": "150"},
                             "timestamp": 1797930300000u64, "volume": 7},
                            "odd"
                        ],
                        "gaps": [], "sessions": []
                    },
                    "smart_tag_by_rest_id": {"info": {"info": {"tradable_platforms": [{"name": "E*TRADE", "url": "https://trade.example/secret"}]}}}
                },
                "TSLA": "no account"
            },
            "accounts": [{ "active": true, "lock_seconds": 240, "queue": "smartTagAttachmentCardQuery" }],
            "limit": {"limit": 50, "remaining": 45, "reset": 1_797_996_589u64}
        }))
        .await;
        let stock = async |symbol: Value| {
            runtime
                .call(
                    &bridge,
                    "stock",
                    json!({ "symbol": symbol }).to_string(),
                    WAIT,
                )
                .await
                .unwrap()
        };
        let reply = stock(json!("SPCX")).await;
        // Only what is shown is passed on, and the queue's budget with it.
        assert!(
            !reply.contains("secret") && !reply.contains("background"),
            "{reply}"
        );
        assert_eq!(
            serde_json::from_str::<Value>(&reply).unwrap(),
            json!({
                "status": "ok",
                "stock": {
                    "quote": {
                        "change_24h_percent": -0.9356,
                        "price": {"currency_code": "USD", "nanos": 349999999, "units": "150"}
                    },
                    "logo": "https://abs.twimg.com/finance/v1/stock/SPCX.png",
                    "points": [
                        {"timestamp": 1797930000000u64, "price": {"currency_code": "USD", "nanos": 0, "units": "151"}},
                        {"timestamp": 1797930300000u64, "price": {"nanos": 349999999, "units": "150"}}
                    ]
                },
                "budget": {"limit": 50, "remaining": 44, "reset": 1_797_996_589u64}
            })
        );
        let StockOutcome::Quote(quote) = read_stock_reply(&reply).unwrap() else {
            panic!("expected a quote");
        };
        assert!((quote.price.unwrap() - 150.35).abs() < 1e-6);
        assert_eq!(quote.points.len(), 2);
        let asked = calls().await;
        assert_eq!(
            asked[0],
            json!({
                "op": "9TIRBdXgl0dKVtaZtaCXqg/smartTagAttachmentCardQuery",
                "kv": {"assetSymbol": "SPCX", "timeframe": "1D", "candleSize": "5m"}
            })
        );
        // A symbol X knows no asset by.
        let reply = stock(json!("ZZZZQ")).await;
        assert_eq!(read_stock_reply(&reply).unwrap(), StockOutcome::Missing);
        // X's limit on the card's queue: how long for comes from its lock.
        let reply = stock(json!("TSLA")).await;
        let StockOutcome::RateLimited { retry_after } = read_stock_reply(&reply).unwrap() else {
            panic!("expected a rate limit");
        };
        let wait = retry_after.unwrap().as_secs();
        assert!((230..=240).contains(&wait), "{wait}");
        // What is no symbol is not asked about.
        script(json!({})).await;
        for odd in [
            json!("SP CX"),
            json!("../SPCX"),
            json!(""),
            json!("ABCDEFGHIJKLM"),
            json!(7),
        ] {
            let reply = stock(odd).await;
            assert_eq!(read_stock_reply(&reply).unwrap(), StockOutcome::Missing);
        }
        assert_eq!(calls().await, json!([]));
        script(json!({ "accounts": [], "limit": null })).await;

        // Who an account is, for a profile preview. One a page told of is known
        // without asking, in any case, with its label; so is one looked up.
        let label = json!({"label": {
            "userLabelType": "BusinessLabel",
            "description": "Initech",
            "badge": {"url": "https://pbs.twimg.com/initech_bigger.jpg"}
        }});
        script(json!({
            "pages": [[900]],
            "authors": {"900": 901},
            "labels": {"901": label, "903": label},
            "handles": {"user903": 903, "user904": "no account"},
            "accounts": [{ "active": true, "lock_seconds": 240, "queue": "UserByScreenName" }],
            "limit": {"limit": 150, "remaining": 146, "reset": 1_797_996_589u64}
        }))
        .await;
        search(1, None).await.unwrap();
        script(json!({})).await;
        let look_up = async |function: &'static str, handle: Value| {
            let request = json!({ "handle": handle }).to_string();
            runtime
                .call(&bridge, function, request, WAIT)
                .await
                .unwrap()
        };
        let found = |reply: &str| match read_profile_reply(reply, &Hashflags::default()).unwrap() {
            ProfileOutcome::Profile(profile) => {
                let badges = profile.user.badges.into_iter().map(|badge| badge.label);
                Some((profile.user.handle.unwrap(), badges.collect::<Vec<_>>()))
            }
            ProfileOutcome::Missing => None,
            limited => panic!("{limited:?}"),
        };
        let labelled = |handle: &str| Some((handle.to_owned(), vec!["Initech".to_owned()]));
        let reply = look_up("known_profile", json!("USER901")).await;
        assert_eq!(found(&reply), labelled("user901"));
        let reply = look_up("profile", json!("user901")).await;
        assert_eq!(found(&reply), labelled("user901"));
        assert_eq!(
            found(&look_up("known_profile", json!("user903")).await),
            None
        );
        assert_eq!(calls().await, json!([]));

        // Any other costs a request, and is known from then on.
        let reply = look_up("profile", json!("user903")).await;
        assert_eq!(found(&reply), labelled("user903"));
        let told: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(
            told["budget"],
            json!({"limit": 150, "remaining": 144, "reset": 1_797_996_589u64})
        );
        let reply = look_up("known_profile", json!("user903")).await;
        assert_eq!(found(&reply), labelled("user903"));
        assert_eq!(found(&look_up("profile", json!("nobody")).await), None);
        assert_eq!(
            calls().await,
            json!([{"user_by_login": "user903"}, {"user_by_login": "nobody"}])
        );
        // X's limit on the queue: how long for comes from its lock.
        let reply = look_up("profile", json!("user904")).await;
        let ProfileOutcome::RateLimited { retry_after } =
            read_profile_reply(&reply, &Hashflags::default()).unwrap()
        else {
            panic!("expected a rate limit");
        };
        let wait = retry_after.unwrap().as_secs();
        assert!((230..=240).contains(&wait), "{wait}");
        // What is no handle is not asked about.
        script(json!({})).await;
        for odd in [
            json!("ada byte"),
            json!("../ada"),
            json!(""),
            json!("ABCDEFGHIJKLMNOP"),
        ] {
            assert_eq!(found(&look_up("profile", odd).await), None);
        }
        assert_eq!(calls().await, json!([]));
        script(json!({ "accounts": [], "limit": null })).await;

        // X's hashflags: the list as X gives it, asked past twscrape's own
        // client. A refusal is an error, and touches no account.
        let list = json!([{
            "hashtag": "GoVols", "starting_timestamp_ms": 0,
            "ending_timestamp_ms": 4_102_444_800_000u64,
            "asset_url": "https://abs.twimg.com/hashflags/a.png",
            "animations": [{
                "asset_url": "https://abs.twimg.com/hashflags/a.json",
                "context": "Like", "priority": 1
            }]
        }]);
        script(json!({ "hashflags": list })).await;
        let hashflags = async || runtime.call(&bridge, "hashflags", "{}".into(), WAIT).await;
        let reply = hashflags().await.unwrap();
        let read = read_hashflags_reply(&reply).unwrap();
        let icon = read.icon("govols").unwrap();
        assert_eq!(icon.url, "https://abs.twimg.com/hashflags/a.png");
        let animation = read.like_animation("Go #GoVols!").unwrap();
        assert_eq!(animation.url, "https://abs.twimg.com/hashflags/a.json");
        assert_eq!(
            calls().await,
            json!([
                {"queue": "Hashflags"},
                {"asked": "https://x.com/i/api/1.1/hashflags.json", "method": "GET", "json": null}
            ])
        );
        script(json!({ "hashflags": 403 })).await;
        assert!(hashflags().await.unwrap_err().to_string().contains("403"));
        assert!(read_hashflags_reply(r#"{"hashflags": {}}"#).is_err());

        // No page at all.
        script(json!({ "trends": [] })).await;
        assert_eq!(
            trends(TrendCategory::Trending).await.unwrap(),
            TrendsOutcome::Trends(Vec::new())
        );

        // Rate limited: how long for comes from the lock on the trends' queue.
        script(json!({
            "trends": ["no account"],
            "accounts": [
                { "active": true, "lock_seconds": 300, "queue": "GenericTimelineById" },
                { "active": true, "lock_seconds": 900 }
            ]
        }))
        .await;
        let TrendsOutcome::RateLimited { retry_after } =
            trends(TrendCategory::Trending).await.unwrap()
        else {
            panic!("expected a rate limit");
        };
        let wait = retry_after.unwrap().as_secs();
        assert!((290..=300).contains(&wait), "{wait}");

        // A rejected session fails it.
        script(json!({ "accounts": [{ "active": false, "error_msg": "gone" }] })).await;
        assert!(trends(TrendCategory::Trending).await.is_err());
    }

    #[tokio::test]
    async fn the_accounts_directory_is_made_anew() {
        let dir = std::env::temp_dir().join(format!("overlord-x-unit-{}", std::process::id()));
        // What an earlier run, or someone else, left there.
        tokio::fs::create_dir_all(dir.join("nested")).await.unwrap();
        tokio::fs::write(dir.join("accounts.db"), "stale")
            .await
            .unwrap();
        tokio::fs::write(dir.join("nested").join("file"), "stale")
            .await
            .unwrap();

        prepare_dir(&dir).await.unwrap();
        let mut entries = tokio::fs::read_dir(&dir).await.unwrap();
        assert!(entries.next_entry().await.unwrap().is_none());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&dir).unwrap().permissions().mode();
            assert_eq!(mode & 0o077, 0, "{mode:o}");
        }

        // Again, with nothing to delete but the directory itself.
        prepare_dir(&dir).await.unwrap();
        tokio::fs::remove_dir(&dir).await.unwrap();
        // And with nothing there at all.
        prepare_dir(&dir).await.unwrap();
        tokio::fs::remove_dir(&dir).await.unwrap();
    }

    #[tokio::test]
    async fn without_cookies_nothing_starts() {
        let api = TwscrapeApi::new(None, Vec::new());
        let request = SearchRequest {
            query: "rust".into(),
            product: Product::Latest,
            max_pages: 1,
            since_id: None,
        };
        let err = api.search(&request).await.unwrap_err();
        assert!(err.to_string().starts_with("X_COOKIES is not set"), "{err}");
    }
}
