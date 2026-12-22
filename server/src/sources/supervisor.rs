//! Runs one task per active feed. The task runs the feed's source while
//! someone watches the feed (a client is subscribed to it, as the hub counts),
//! starting it again when it fails; a feed nobody watches asks its source
//! nothing.

use std::{
    collections::HashMap,
    panic::AssertUnwindSafe,
    sync::{Arc, Mutex, Weak},
    time::Duration,
};

use futures::FutureExt;
use tokio::{sync::watch, time::Instant};
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use tracing::Instrument;
use uuid::Uuid;

use super::{
    FeedContext, Source, SourceRegistry,
    context::{CatchUp, SourceEnv},
    ticker::from_now,
};
use crate::{
    db,
    models::{Feed, FeedState, FeedStatus},
};

/// How long a feed's source runs on once the feed's last watcher has left. A
/// page loaded again or a connection lost for a moment is back sooner, and
/// finds the feed as it left it.
const IDLE_AFTER: Duration = Duration::from_secs(60);
/// A run lasting at least this long resets the backoff.
const HEALTHY_RUN: Duration = Duration::from_secs(120);
const BACKOFF_BASE: Duration = Duration::from_secs(2);
const BACKOFF_MAX: Duration = Duration::from_secs(300);

#[derive(Clone)]
pub struct Supervisor {
    inner: Arc<Inner>,
}

struct Inner {
    env: SourceEnv,
    registry: Arc<SourceRegistry>,
    tasks: Mutex<HashMap<Uuid, CancellationToken>>,
    shutdown: CancellationToken,
    tracker: TaskTracker,
}

impl Supervisor {
    pub fn new(env: SourceEnv, registry: Arc<SourceRegistry>) -> Self {
        Self {
            inner: Arc::new(Inner {
                env,
                registry,
                tasks: Mutex::new(HashMap::new()),
                shutdown: CancellationToken::new(),
                tracker: TaskTracker::new(),
            }),
        }
    }

    /// Removes feeds no widget uses and starts tasks for all others. No source
    /// runs yet: each waits for its feed to be watched.
    pub async fn start_all(&self) -> anyhow::Result<()> {
        let orphans = db::feeds::delete_orphans(&self.inner.env.db).await?;
        if !orphans.is_empty() {
            tracing::info!(count = orphans.len(), "deleted unused feeds");
        }
        for feed in db::feeds::list_active(&self.inner.env.db).await? {
            self.ensure(&feed);
        }
        Ok(())
    }

    /// Starts the feed's task unless it is already running. The task runs the
    /// feed's source once someone watches the feed.
    pub fn ensure(&self, feed: &Feed) {
        let inner = &self.inner;
        if inner.shutdown.is_cancelled() {
            return;
        }
        let mut tasks = inner.tasks.lock().unwrap();
        if tasks.contains_key(&feed.id) {
            return;
        }
        let Some(source) = inner.registry.get(&feed.source) else {
            tracing::warn!(feed = %feed.id, source = %feed.source, "feed uses an unknown source");
            inner.env.hub.set_status(
                feed.id,
                FeedStatus::new(
                    FeedState::Error,
                    Some(format!("Unknown source '{}'", feed.source)),
                ),
            );
            return;
        };
        let cancel = inner.shutdown.child_token();
        tasks.insert(feed.id, cancel.clone());
        // Taken here, not by the task: a task stopped before it first ran
        // would bring back the channel that `stop` had the hub forget.
        let watch = Watch(inner.env.hub.watchers(feed.id));
        let span = tracing::info_span!("feed", id = %feed.id, source = %feed.source);
        inner.tracker.spawn(
            supervise(
                Arc::downgrade(&self.inner),
                inner.env.clone(),
                feed.clone(),
                source,
                watch,
                cancel,
            )
            .instrument(span),
        );
    }

    /// Stops the feed's task and forgets its realtime channel.
    pub fn stop(&self, feed_id: Uuid) {
        if let Some(cancel) = self.inner.tasks.lock().unwrap().remove(&feed_id) {
            cancel.cancel();
        }
        self.inner.env.hub.remove(feed_id);
    }

    /// Whether the feed has a task. Its source runs only while it is watched.
    pub fn is_running(&self, feed_id: Uuid) -> bool {
        self.inner.tasks.lock().unwrap().contains_key(&feed_id)
    }

    /// Stops every task and waits (bounded) for them to finish.
    pub async fn shutdown(&self) {
        self.inner.shutdown.cancel();
        self.inner.tracker.close();
        if tokio::time::timeout(Duration::from_secs(10), self.inner.tracker.wait())
            .await
            .is_err()
        {
            tracing::warn!("some source tasks did not stop in time");
        }
    }
}

/// Whether anyone watches a feed: the hub's count of its subscriptions.
struct Watch(watch::Receiver<usize>);

impl Watch {
    /// Waits until someone watches the feed.
    async fn watched(&mut self) {
        if self.0.wait_for(|count| *count > 0).await.is_err() {
            forgotten().await;
        }
    }

    /// Waits until nobody has watched the feed for [`IDLE_AFTER`].
    async fn idle(&mut self) {
        loop {
            if self.0.wait_for(|count| *count == 0).await.is_err() {
                forgotten().await;
            }
            let back = tokio::time::timeout(IDLE_AFTER, self.0.wait_for(|count| *count > 0));
            match back.await.map(|watched| watched.is_ok()) {
                Err(_) => return,
                Ok(true) => {}
                Ok(false) => forgotten().await,
            }
        }
    }
}

/// The hub has forgotten the feed, which it does for one whose task is being
/// stopped: there is nothing left to wait for but that.
async fn forgotten() {
    std::future::pending().await
}

/// A feed's task: runs the feed's source while someone watches the feed, and
/// drops it where it waits a minute after the last watcher left.
async fn supervise(
    supervisor: Weak<Inner>,
    env: SourceEnv,
    feed: Feed,
    source: Arc<dyn Source>,
    mut watch: Watch,
    cancel: CancellationToken,
) {
    loop {
        // Nobody watches the feed, so nothing is asked of its source.
        tokio::select! {
            () = watch.watched() => {}
            () = cancel.cancelled() => break,
        }
        tokio::select! {
            () = keep_running(&supervisor, &env, &feed, &*source, &cancel) => break,
            () = watch.idle() => {}
            () = cancel.cancelled() => break,
        }
        if cancel.is_cancelled() {
            break;
        }
        tracing::debug!("nobody watches the feed; its source is stopped");
        env.hub
            .set_status(feed.id, FeedStatus::new(FeedState::Idle, None));
    }
    tracing::debug!("feed task stopped");
}

/// Runs the feed's source, again with backoff whenever it fails, until the
/// feed is stopped or turns out to be gone. Dropped by [`supervise`] once
/// nobody watches the feed, wherever it waits: in the source, or between two
/// attempts. Started again, it starts afresh, as after a restart of the server.
async fn keep_running(
    supervisor: &Weak<Inner>,
    env: &SourceEnv,
    feed: &Feed,
    source: &dyn Source,
    cancel: &CancellationToken,
) {
    // The feed was not polled until now: what its source brings first is
    // what it missed, whichever attempt gets that far.
    let catch_up = CatchUp::pending();
    let mut failures: u32 = 0;
    loop {
        env.hub
            .set_status(feed.id, FeedStatus::new(FeedState::Starting, None));
        let ctx = FeedContext::new(feed.id, feed.config.clone(), env.clone(), cancel.clone())
            .catching_up(catch_up.clone());
        let started = Instant::now();

        let outcome = AssertUnwindSafe(source.run(ctx)).catch_unwind().await;
        if cancel.is_cancelled() {
            return;
        }

        let message = match outcome {
            Ok(Ok(())) => "Source stopped; restarting".to_owned(),
            Ok(Err(err)) => format!("{err:#}"),
            Err(_) => "Source crashed; restarting".to_owned(),
        };
        if started.elapsed() >= HEALTHY_RUN {
            failures = 0;
        }
        let delay = backoff(failures);
        failures = failures.saturating_add(1);
        // A request may have deleted the feed and stopped it just before
        // another one (re)started it. Feed ids are never reused, so a feed
        // that is gone will not come back: end the task instead of retrying.
        if matches!(db::feeds::exists(&env.db, feed.id).await, Ok(false)) {
            tracing::info!("feed no longer exists; stopping its task");
            if let Some(inner) = supervisor.upgrade() {
                inner.tasks.lock().unwrap().remove(&feed.id);
            }
            env.hub.remove(feed.id);
            return;
        }
        tracing::warn!(%message, retry_in = ?delay, "feed source failed");
        env.hub.set_status(
            feed.id,
            FeedStatus::new(FeedState::Error, Some(message)).due_at(from_now(delay)),
        );

        tokio::time::sleep(delay).await;
    }
}

/// Exponential backoff with ±20% jitter.
fn backoff(failures: u32) -> Duration {
    let exp = BACKOFF_BASE.saturating_mul(2u32.saturating_pow(failures.min(16)));
    let capped = exp.min(BACKOFF_MAX);
    let jitter = 0.8 + fastrand::f64() * 0.4;
    capped.mul_f64(jitter)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use async_trait::async_trait;
    use serde_json::json;
    use sqlx::postgres::PgPoolOptions;

    use super::*;
    use crate::{
        realtime::Hub,
        sources::{SourceMeta, SourceOutput},
    };

    #[test]
    fn backoff_grows_and_caps() {
        assert!(backoff(0) <= Duration::from_millis(2400));
        assert!(backoff(3) >= Duration::from_millis(12_800));
        assert!(backoff(30) <= BACKOFF_MAX.mul_f64(1.2));
    }

    /// The runs of a [`Counted`] source: how many it started, and how many
    /// are under way.
    #[derive(Clone, Default)]
    struct Runs {
        started: Arc<AtomicUsize>,
        under_way: Arc<AtomicUsize>,
    }

    impl Runs {
        fn started(&self) -> usize {
            self.started.load(Ordering::SeqCst)
        }

        fn under_way(&self) -> usize {
            self.under_way.load(Ordering::SeqCst)
        }
    }

    /// A run under way, until it is dropped: by ending, or where it waits.
    struct UnderWay(Arc<AtomicUsize>);

    impl Drop for UnderWay {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }

    /// Runs until it is stopped, or fails at once, counting its runs.
    struct Counted {
        runs: Runs,
        fails: bool,
    }

    #[async_trait]
    impl Source for Counted {
        fn meta(&self) -> SourceMeta {
            SourceMeta {
                id: "counted".into(),
                name: "Counted".into(),
                description: String::new(),
                fields: vec![],
                output: SourceOutput::Feed,
            }
        }

        async fn run(&self, ctx: FeedContext) -> anyhow::Result<()> {
            self.runs.started.fetch_add(1, Ordering::SeqCst);
            if self.fails {
                anyhow::bail!("upstream unavailable");
            }
            self.runs.under_way.fetch_add(1, Ordering::SeqCst);
            let _under_way = UnderWay(self.runs.under_way.clone());
            ctx.cancelled().await;
            Ok(())
        }
    }

    /// A supervisor with one feed of a [`Counted`] source, which nobody
    /// watches yet. These tests run on a paused clock, so they wait in no
    /// time and to the second.
    async fn supervised(fails: bool) -> (Supervisor, Hub, Uuid, Runs) {
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        // A closed pool answers every query with an error at once and asks no
        // database: the supervisor only asks whether a failing feed is still
        // there, and takes an error for a yes.
        let db = PgPoolOptions::new()
            .connect_lazy("postgres://localhost/unused")
            .unwrap();
        db.close().await;
        let hub = Hub::new();
        let env = SourceEnv::new(db, hub.clone(), 100).unwrap();
        let runs = Runs::default();
        let mut registry = SourceRegistry::empty();
        registry.register(Counted {
            runs: runs.clone(),
            fails,
        });
        let supervisor = Supervisor::new(env, Arc::new(registry));
        let feed = Feed {
            id: Uuid::now_v7(),
            source: "counted".into(),
            config: json!({}),
            match_terms: Vec::new(),
        };
        supervisor.ensure(&feed);
        (supervisor, hub, feed.id, runs)
    }

    const MOMENT: Duration = Duration::from_millis(1);
    const HOUR: Duration = Duration::from_secs(3600);

    #[tokio::test(start_paused = true)]
    async fn a_source_runs_only_while_its_feed_is_watched() {
        let (supervisor, hub, feed, runs) = supervised(false).await;
        let pass = tokio::time::sleep;

        // However long nobody watches, the source is not started.
        pass(HOUR).await;
        assert_eq!(runs.started(), 0);
        assert!(supervisor.is_running(feed), "the feed has its task");
        assert_eq!(hub.status(feed).state, FeedState::Idle);

        // The first watcher starts it at once.
        let (watching, _) = hub.subscribe(feed);
        pass(MOMENT).await;
        assert_eq!((runs.started(), runs.under_way()), (1, 1));

        // It runs on for a minute after the last one left, so a watcher back
        // within the minute finds it as it was.
        drop(watching);
        pass(IDLE_AFTER - Duration::from_secs(1)).await;
        assert_eq!(runs.under_way(), 1);
        let (first, _) = hub.subscribe(feed);
        let (second, _) = hub.subscribe(feed);
        pass(HOUR).await;
        drop(first);
        pass(HOUR).await;
        assert_eq!((runs.started(), runs.under_way()), (1, 1));

        // A minute with none stops it, where it waits.
        drop(second);
        pass(IDLE_AFTER - Duration::from_secs(1)).await;
        assert_eq!(runs.under_way(), 1);
        pass(Duration::from_secs(2)).await;
        assert_eq!((runs.started(), runs.under_way()), (1, 0));
        assert_eq!(hub.status(feed).state, FeedState::Idle);
        pass(HOUR).await;
        assert_eq!(runs.started(), 1);

        // The next watcher starts it again at once.
        let (_watching, _) = hub.subscribe(feed);
        pass(MOMENT).await;
        assert_eq!((runs.started(), runs.under_way()), (2, 1));
        assert_eq!(hub.status(feed).state, FeedState::Starting);

        supervisor.shutdown().await;
        assert_eq!(runs.under_way(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn a_failing_source_is_not_tried_again_for_nobody() {
        let (supervisor, hub, feed, runs) = supervised(true).await;
        let pass = tokio::time::sleep;

        // Watched, it is tried again and again, with backoff.
        let (watching, _) = hub.subscribe(feed);
        pass(Duration::from_secs(20)).await;
        assert!(runs.started() >= 3, "{} attempts", runs.started());
        assert_eq!(hub.status(feed).state, FeedState::Error);

        // A minute after the last watcher left, the wait for the next attempt
        // is given up too, and the feed says no longer that one is due.
        drop(watching);
        pass(IDLE_AFTER + Duration::from_secs(1)).await;
        let attempts = runs.started();
        let status = hub.status(feed);
        assert_eq!((status.state, status.due_at), (FeedState::Idle, None));
        pass(HOUR).await;
        assert_eq!(runs.started(), attempts);

        // A watcher gets an attempt at once, not what was left of the wait.
        let (_watching, _) = hub.subscribe(feed);
        pass(MOMENT).await;
        assert_eq!(runs.started(), attempts + 1);

        supervisor.shutdown().await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_stopped_feed_is_not_started_by_a_watcher() {
        let (supervisor, hub, feed, runs) = supervised(false).await;
        supervisor.stop(feed);
        let (_watching, _) = hub.subscribe(feed);
        tokio::time::sleep(HOUR).await;
        assert_eq!(runs.started(), 0);
        assert!(!supervisor.is_running(feed));
        supervisor.shutdown().await;
    }
}
