//! [`FeedContext`]: everything a running source may use.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use anyhow::Context as _;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use sqlx::PgPool;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::{
    NewItem, Ticker,
    list::{self, FeedList, ListItem},
    ticker::{NextRefresh, from_now},
};
use crate::{
    db,
    models::{FeedState, FeedStatus},
    realtime::Hub,
};

/// Shared services handed to every source task.
#[derive(Clone)]
pub struct SourceEnv {
    pub db: PgPool,
    pub hub: Hub,
    /// Shared HTTP client (connection pooling, timeouts, user agent).
    pub http: reqwest::Client,
    /// Maximum stored items per feed.
    pub retention: i64,
}

impl SourceEnv {
    pub fn new(db: PgPool, hub: Hub, retention: i64) -> anyhow::Result<Self> {
        Ok(Self {
            db,
            hub,
            http: http_client()?,
            retention,
        })
    }
}

/// An HTTP client as [`FeedContext::http`] is one, for what asks upstream
/// outside a feed too (a resolver).
pub(super) fn http_client() -> anyhow::Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(concat!("Overlord/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .build()
        .context("building HTTP client")
}

/// Whether a feed's source has yet to catch up: it was started for a feed
/// that nobody had watched, so the items it emits first are those the feed
/// missed meanwhile, not arrivals. Shared by the contexts of the source's
/// runs until one of them emits.
#[derive(Clone, Default)]
pub(super) struct CatchUp(Arc<AtomicBool>);

impl CatchUp {
    /// One that the next emit settles.
    pub fn pending() -> Self {
        Self(Arc::new(AtomicBool::new(true)))
    }

    /// Whether this emit is the catch-up: the first one asked, and only it.
    fn take(&self) -> bool {
        self.0.swap(false, Ordering::Relaxed)
    }
}

/// Handle given to [`super::Source::run`] for one feed.
#[derive(Clone)]
pub struct FeedContext {
    feed_id: Uuid,
    config: Arc<Value>,
    env: SourceEnv,
    cancel: CancellationToken,
    next: NextRefresh,
    catch_up: CatchUp,
}

impl FeedContext {
    pub fn new(feed_id: Uuid, config: Value, env: SourceEnv, cancel: CancellationToken) -> Self {
        Self {
            feed_id,
            config: Arc::new(config),
            env,
            cancel,
            next: NextRefresh::default(),
            catch_up: CatchUp::default(),
        }
    }

    /// Has the next [`emit`](Self::emit) reach clients as what the feed
    /// missed, not as arrivals, unless `catch_up` is settled already.
    pub(super) fn catching_up(mut self, catch_up: CatchUp) -> Self {
        self.catch_up = catch_up;
        self
    }

    pub fn feed_id(&self) -> Uuid {
        self.feed_id
    }

    /// The feed's normalized configuration.
    pub fn config(&self) -> &Value {
        &self.config
    }

    /// Deserializes the configuration into the source's config struct.
    pub fn config_as<T: DeserializeOwned>(&self) -> anyhow::Result<T> {
        serde_json::from_value(self.config.as_ref().clone()).context("invalid feed configuration")
    }

    /// Shared HTTP client. Prefer it over building clients per request.
    pub fn http(&self) -> &reqwest::Client {
        &self.env.http
    }

    /// Stores items and pushes new/changed ones to subscribers. Items whose
    /// `external_id` already exists are updated in place; unchanged items are
    /// ignored. Returns how many items were inserted or changed.
    ///
    /// The first emit of a source started for a feed nobody had watched is
    /// not pushed: its items were posted while the feed was not polled, so
    /// subscribers are told to load the feed again (`resync`), which
    /// announces nothing as new.
    pub async fn emit(&self, items: Vec<NewItem>) -> anyhow::Result<usize> {
        let stored = db::items::upsert(&self.env.db, self.feed_id, items).await?;
        let mut changed = stored.items;
        // Only a new item can take the feed past its retention: most emits of
        // a polling source only update items, and need no second statement.
        if stored.inserted {
            let pruned = db::items::prune(&self.env.db, self.feed_id, self.env.retention).await?;
            if !pruned.is_empty() {
                changed.retain(|item| !pruned.contains(&item.id));
            }
        }
        let count = changed.len();
        if !self.catch_up.take() {
            self.env.hub.publish_items(self.feed_id, changed);
        } else if count > 0 {
            self.env.hub.resync(self.feed_id);
        }
        self.set_status(FeedState::Ok, None);
        Ok(count)
    }

    /// The item the feed holds under `external_id`, for a source that must
    /// change one it emitted earlier and no longer has (a broadcast that has
    /// since ended): change its payload and [`FeedContext::emit`] it again.
    /// None when the feed holds no such item (any more).
    pub async fn item(&self, external_id: &str) -> anyhow::Result<Option<NewItem>> {
        Ok(db::items::get(&self.env.db, self.feed_id, external_id).await?)
    }

    /// Up to `limit` of the items the feed holds, newest first, after the
    /// `skip` newest: for a source that looks again at what it emitted.
    pub async fn items(&self, skip: usize, limit: usize) -> anyhow::Result<Vec<NewItem>> {
        Ok(db::items::newest(&self.env.db, self.feed_id, skip as i64, limit as i64).await?)
    }

    /// Replaces the feed's list (a source with [`super::SourceOutput::List`])
    /// and pushes it to subscribers if it changed. Keeps the first
    /// [`list::MAX_LIST_ITEMS`] items, drops repeated ids and extra actions
    /// ([`list::normalize`]). Sets the status to `ok`. Returns whether the
    /// list changed.
    pub async fn set_list(&self, items: Vec<ListItem>) -> anyhow::Result<bool> {
        let items = list::normalize(items);
        let value = serde_json::to_value(&items)?;
        let updated_at = db::lists::set(&self.env.db, self.feed_id, &value).await?;
        if let Some(updated_at) = updated_at {
            let list = FeedList {
                items,
                updated_at: Some(updated_at),
            };
            self.env.hub.publish_list(self.feed_id, list);
        }
        self.set_status(FeedState::Ok, None);
        Ok(updated_at.is_some())
    }

    /// Reports the feed's health to clients. The supervisor sets `starting`
    /// and `error` itself; `emit` and `set_list` set `ok`, which comes with
    /// the time of the next refresh if a ticker or [`FeedContext::sleep`]
    /// tells it. For a source held up for a while, see [`FeedContext::stall`].
    pub fn set_status(&self, state: FeedState, message: Option<String>) {
        let due_at = match state {
            FeedState::Ok => self.next.get(),
            _ => None,
        };
        let status = FeedStatus::new(state, message).due_at(due_at);
        self.env.hub.set_status(self.feed_id, status);
    }

    /// Reports (as a `warning`) that the source runs but gets nothing new for
    /// now, such as while a rate limit holds it, and when that ends, if known,
    /// which clients count down to: leave the time out of `message`. The next
    /// `emit` or `set_list` clears it.
    pub fn stall(&self, message: impl Into<String>, ends_in: Option<Duration>) {
        let status = FeedStatus::new(FeedState::Warning, Some(message.into()))
            .due_at(ends_in.and_then(from_now));
        self.env.hub.set_status(self.feed_id, status);
    }

    /// Whether a dashboard showing the feed translates posts: a source that
    /// has to ask its upstream for translations asks for none otherwise.
    pub async fn is_translated(&self) -> anyhow::Result<bool> {
        Ok(db::feeds::is_translated(&self.env.db, self.feed_id).await?)
    }

    /// Loads the source's persisted state, or `T::default()` if none/invalid.
    pub async fn load_state<T: DeserializeOwned + Default>(&self) -> anyhow::Result<T> {
        let raw = db::feeds::load_state(&self.env.db, self.feed_id).await?;
        Ok(serde_json::from_value(raw).unwrap_or_default())
    }

    /// Persists source state (cursors, since-ids, ...) across restarts.
    pub async fn save_state<T: Serialize>(&self, state: &T) -> anyhow::Result<()> {
        let value = serde_json::to_value(state)?;
        db::feeds::save_state(&self.env.db, self.feed_id, &value).await?;
        Ok(())
    }

    /// A ticker for polling sources that fires now and then every `every`;
    /// see [`Ticker`].
    pub fn ticker(&self, every: Duration) -> Ticker {
        Ticker::new(every, self.cancel.clone(), self.next.clone())
    }

    /// Like [`FeedContext::ticker`] but the first tick happens at `start`.
    pub fn ticker_at(&self, start: tokio::time::Instant, every: Duration) -> Ticker {
        Ticker::starting_at(start, every, self.cancel.clone(), self.next.clone())
    }

    /// Sleeps for `duration` until the source's next refresh, which clients
    /// count down to. Returns `false` if the feed was stopped meanwhile.
    pub async fn sleep(&self, duration: Duration) -> bool {
        self.next.set(duration);
        self.env.hub.set_next_refresh(self.feed_id, self.next.get());
        tokio::select! {
            _ = tokio::time::sleep(duration) => true,
            _ = self.cancel.cancelled() => false,
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }

    /// Resolves when the feed is stopped. Useful in `select!` for streaming sources.
    pub async fn cancelled(&self) {
        self.cancel.cancelled().await
    }
}
