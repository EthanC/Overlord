mod common;

use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use axum::{Router, http::StatusCode};
use chrono::{TimeZone, Utc};
use common::{call, dashboard_id, eventually, setup, watch_feeds};
use futures::{FutureExt, StreamExt};
use overlord::{
    AppState,
    models::FeedState,
    realtime::protocol::ServerMessage,
    sources::{
        ConfigField, FeedContext, ListAvatar, ListImage, ListItem, NewItem, Source, SourceMeta,
        SourceOutput, SourceRegistry, context::SourceEnv,
    },
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

/// A source that emits nothing; tests drive a `FeedContext` directly.
struct Manual;

#[async_trait]
impl Source for Manual {
    fn meta(&self) -> SourceMeta {
        SourceMeta {
            id: "manual".into(),
            name: "Manual".into(),
            description: String::new(),
            fields: vec![ConfigField::text("name", "Name").default("x")],
            output: SourceOutput::Feed,
        }
    }

    async fn run(&self, ctx: FeedContext) -> anyhow::Result<()> {
        ctx.cancelled().await;
        Ok(())
    }
}

/// Fails on its first run, then emits one item and idles.
struct Flaky {
    runs: Arc<AtomicU32>,
}

#[async_trait]
impl Source for Flaky {
    fn meta(&self) -> SourceMeta {
        SourceMeta {
            id: "flaky".into(),
            name: "Flaky".into(),
            description: String::new(),
            fields: vec![],
            output: SourceOutput::Feed,
        }
    }

    async fn run(&self, ctx: FeedContext) -> anyhow::Result<()> {
        if self.runs.fetch_add(1, Ordering::SeqCst) == 0 {
            anyhow::bail!("upstream unavailable");
        }
        ctx.emit(vec![item("only", 0, json!({}))]).await?;
        ctx.cancelled().await;
        Ok(())
    }
}

fn item(id: &str, minute: u32, payload: Value) -> NewItem {
    NewItem {
        external_id: id.into(),
        published_at: Utc.with_ymd_and_hms(2026, 1, 1, 12, minute, 0).unwrap(),
        payload,
    }
}

async fn create_feed_widget(app: &Router, source: &str) -> Uuid {
    let dash = dashboard_id(app).await;
    let (status, widget) = call(
        app,
        "POST",
        &format!("/api/v1/dashboards/{dash}/widgets"),
        Some(json!({ "kind": "feed", "layout": { "x": 0, "y": 0, "w": 4, "h": 4 }, "feed": { "source": source } })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{widget}");
    widget["feed"]["id"].as_str().unwrap().parse().unwrap()
}

fn context(state: &AppState, pool: &PgPool, feed_id: Uuid, retention: i64) -> FeedContext {
    let env = SourceEnv::new(pool.clone(), state.hub.clone(), retention).unwrap();
    FeedContext::new(feed_id, json!({}), env, CancellationToken::new())
}

fn manual_registry() -> SourceRegistry {
    let mut registry = SourceRegistry::empty();
    registry.register(Manual);
    registry
}

#[sqlx::test]
async fn emit_dedups_updates_and_paginates(pool: PgPool) {
    let (state, app) = setup(pool.clone(), manual_registry()).await;
    let feed_id = create_feed_widget(&app, "manual").await;
    let ctx = context(&state, &pool, feed_id, 100);

    // A feed without items has an empty page, which is not a missing feed.
    let (status, page) = call(&app, "GET", &format!("/api/v1/feeds/{feed_id}/items"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page, json!({ "items": [], "next_cursor": null }));

    // Duplicate ids within a batch keep the last occurrence.
    let changed = ctx
        .emit(vec![
            item("a", 1, json!({ "v": 1 })),
            item("b", 2, json!({})),
            item("a", 1, json!({ "v": 2 })),
        ])
        .await
        .unwrap();
    assert_eq!(changed, 2);

    // Re-emitting identical items changes nothing; a changed payload updates in place.
    assert_eq!(ctx.emit(vec![item("b", 2, json!({}))]).await.unwrap(), 0);
    assert_eq!(
        ctx.emit(vec![item("b", 2, json!({ "edited": true }))])
            .await
            .unwrap(),
        1
    );

    for i in 0..5 {
        ctx.emit(vec![item(&format!("c{i}"), 10 + i, json!({}))])
            .await
            .unwrap();
    }

    // Newest first, keyset pagination.
    let (status, page) = call(
        &app,
        "GET",
        &format!("/api/v1/feeds/{feed_id}/items?limit=4"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let ids: Vec<&str> = page["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["external_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["c4", "c3", "c2", "c1"]);
    let cursor = page["next_cursor"].as_str().unwrap();

    let (_, page) = call(
        &app,
        "GET",
        &format!("/api/v1/feeds/{feed_id}/items?limit=4&cursor={cursor}"),
        None,
    )
    .await;
    let items = page["items"].as_array().unwrap();
    let ids: Vec<&str> = items
        .iter()
        .map(|i| i["external_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["c0", "b", "a"]);
    assert_eq!(items[1]["payload"]["edited"], true);
    assert_eq!(items[2]["payload"]["v"], 2);
    assert!(page["next_cursor"].is_null());

    let (status, _) = call(
        &app,
        "GET",
        &format!("/api/v1/feeds/{feed_id}/items?cursor=garbage"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = call(
        &app,
        "GET",
        &format!("/api/v1/feeds/{}/items", Uuid::now_v7()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn retention_prunes_oldest_items(pool: PgPool) {
    let (state, app) = setup(pool.clone(), manual_registry()).await;
    let feed_id = create_feed_widget(&app, "manual").await;
    let ctx = context(&state, &pool, feed_id, 3);

    let batch: Vec<NewItem> = (0..6)
        .map(|i| item(&format!("i{i}"), i, json!({})))
        .collect();
    // The three oldest are pruned immediately and not reported as changed.
    assert_eq!(ctx.emit(batch).await.unwrap(), 3);

    let remaining: Vec<String> = sqlx::query_scalar(
        "SELECT external_id FROM feed_items WHERE feed_id = $1 ORDER BY published_at DESC",
    )
    .bind(feed_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(remaining, ["i5", "i4", "i3"]);

    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn updates_alone_prune_nothing(pool: PgPool) {
    let (state, app) = setup(pool.clone(), manual_registry()).await;
    let feed_id = create_feed_widget(&app, "manual").await;
    let stored = || async {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM feed_items WHERE feed_id = $1")
            .bind(feed_id)
            .fetch_one(&pool)
            .await
            .unwrap()
    };

    let batch: Vec<NewItem> = (0..4)
        .map(|i| item(&format!("i{i}"), i, json!({})))
        .collect();
    assert_eq!(
        context(&state, &pool, feed_id, 10)
            .emit(batch)
            .await
            .unwrap(),
        4
    );

    // The feed is over a (now lower) retention, but only a new item makes it
    // grow: an update is stored and pushed without counting the feed.
    let ctx = context(&state, &pool, feed_id, 2);
    // The test is the feed's source here. The one the supervisor would start
    // for a watcher is stopped, so that it reports nothing in between.
    state.supervisor.shutdown().await;
    let (mut events, _) = state.hub.subscribe(feed_id);
    assert_eq!(
        ctx.emit(vec![item("i0", 0, json!({ "edited": true }))])
            .await
            .unwrap(),
        1
    );
    assert_eq!(stored().await, 4);
    let pushed = events.next().await.unwrap().unwrap();
    let pushed: ServerMessage = serde_json::from_str(&pushed).unwrap();
    let ServerMessage::Items { items, .. } = pushed else {
        panic!("expected items, got {pushed:?}");
    };
    assert_eq!(items[0].external_id, "i0");
    assert_eq!(items[0].payload.to_value(), json!({ "edited": true }));

    // The next new item brings it down to the retention.
    assert_eq!(ctx.emit(vec![item("i9", 9, json!({}))]).await.unwrap(), 1);
    assert_eq!(stored().await, 2);
}

#[sqlx::test]
async fn payloads_come_back_as_they_were_emitted(pool: PgPool) {
    let (state, app) = setup(pool.clone(), manual_registry()).await;
    let feed_id = create_feed_widget(&app, "manual").await;
    let payload = json!({
        "body": [{ "text": "caf\u{e9} \u{1f680} \"quoted\"\nline", "bold": true }],
        "metrics": { "likes": 3, "ratio": 0.25, "big": 1_900_000_000_000_000_001u64 },
        "media": [],
        "note": null
    });
    context(&state, &pool, feed_id, 10)
        .emit(vec![item("a", 1, payload.clone())])
        .await
        .unwrap();

    let (status, page) = call(&app, "GET", &format!("/api/v1/feeds/{feed_id}/items"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(page["items"][0]["payload"], payload);

    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn another_users_feed_is_not_found(pool: PgPool) {
    let (state, app) = setup(pool.clone(), manual_registry()).await;
    let (user, feed) = (Uuid::now_v7(), Uuid::now_v7());
    sqlx::query("INSERT INTO users (id, username) VALUES ($1, 'someone-else')")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO feeds (id, user_id, source) VALUES ($1, $2, 'manual')")
        .bind(feed)
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    let ctx = context(&state, &pool, feed, 10);
    ctx.emit(vec![item("theirs", 1, json!({ "secret": true }))])
        .await
        .unwrap();
    ctx.set_list(vec![ListItem::new("theirs")]).await.unwrap();

    for path in ["items", "list"] {
        let (status, body) = call(&app, "GET", &format!("/api/v1/feeds/{feed}/{path}"), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}: {body}");
        assert_eq!(body["error"]["message"], "Feed not found");
    }

    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn set_list_replaces_the_list_and_pushes_changes(pool: PgPool) {
    let (state, app) = setup(pool.clone(), manual_registry()).await;
    let feed_id = create_feed_widget(&app, "manual").await;
    let ctx = context(&state, &pool, feed_id, 10);
    let url = format!("/api/v1/feeds/{feed_id}/list");

    // Empty before the first push.
    let (status, list) = call(&app, "GET", &url, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list, json!({ "items": [], "updated_at": null }));

    // The test is the feed's source here. The one the supervisor would start
    // for a watcher is stopped, so that it reports nothing in between.
    state.supervisor.shutdown().await;
    let (mut events, _) = state.hub.subscribe(feed_id);
    let first = vec![
        ListItem::new("a")
            .title("Ada")
            .avatar(ListAvatar::new("Ada Byte"))
            .action("Profile", "https://example.com/@ada"),
        ListItem::new("b").image(ListImage::new("/b.png")),
        ListItem::new("a").title("repeated id"),
    ];
    assert!(ctx.set_list(first.clone()).await.unwrap());
    // The same list again changes nothing.
    assert!(!ctx.set_list(first).await.unwrap());

    let (_, list) = call(&app, "GET", &url, None).await;
    let ids: Vec<&str> = list["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["a", "b"]);
    assert_eq!(list["items"][0]["media"]["type"], "avatar");
    assert!(list["updated_at"].is_string());

    // A new order replaces the list whole.
    assert!(
        ctx.set_list(vec![ListItem::new("c"), ListItem::new("b")])
            .await
            .unwrap()
    );
    let (_, list) = call(&app, "GET", &url, None).await;
    assert_eq!(list["items"], json!([{ "id": "c" }, { "id": "b" }]));

    // Subscribers got each change once (and the status turning `ok`).
    let mut pushed = Vec::new();
    while let Some(Some(Ok(frame))) = events.next().now_or_never() {
        if let ServerMessage::List { list, .. } = serde_json::from_str(frame.as_str()).unwrap() {
            pushed.push(list.items.len());
        }
    }
    assert_eq!(pushed, [2, 2]);

    let (status, _) = call(
        &app,
        "GET",
        &format!("/api/v1/feeds/{}/list", Uuid::now_v7()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn source_state_persists(pool: PgPool) {
    #[derive(serde::Serialize, serde::Deserialize, Default, PartialEq, Debug)]
    struct Cursor {
        since: u64,
    }

    let (state, app) = setup(pool.clone(), manual_registry()).await;
    let feed_id = create_feed_widget(&app, "manual").await;
    let ctx = context(&state, &pool, feed_id, 10);

    assert_eq!(ctx.load_state::<Cursor>().await.unwrap(), Cursor::default());
    ctx.save_state(&Cursor { since: 42 }).await.unwrap();
    assert_eq!(
        ctx.load_state::<Cursor>().await.unwrap(),
        Cursor { since: 42 }
    );

    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn status_says_what_is_due(pool: PgPool) {
    let (state, app) = setup(pool.clone(), manual_registry()).await;
    let feed_id = create_feed_widget(&app, "manual").await;
    let ctx = context(&state, &pool, feed_id, 10);
    // The test is the feed's source here. The one the supervisor would start
    // for a watcher is stopped, so that it reports nothing in between.
    state.supervisor.shutdown().await;
    let (mut rx, _) = state.hub.subscribe(feed_id);
    let due_in = || {
        let due_at = state.hub.status(feed_id).due_at?;
        Some((due_at - Utc::now()).num_milliseconds())
    };
    let near = |seconds: i64| {
        due_in().is_some_and(|ms| (seconds * 1000 - 2000..=seconds * 1000).contains(&ms))
    };

    // Nothing says when a streaming source refreshes.
    ctx.emit(vec![]).await.unwrap();
    let streaming = state.hub.status(feed_id);
    assert_eq!((streaming.state, streaming.due_at), (FeedState::Ok, None));

    // A ticker does, a whole period after each tick.
    let mut ticker = ctx.ticker(Duration::from_secs(60));
    assert!(ticker.tick().await);
    ctx.emit(vec![]).await.unwrap();
    assert!(near(60), "{:?}", due_in());
    assert_eq!(
        state.hub.status(feed_id).updated_at,
        streaming.updated_at,
        "the feed has been `ok` since then"
    );

    // A stall counts down to its own end, whatever the source sleeps.
    ctx.stall("Held up.", Some(Duration::from_secs(600)));
    let stalled = state.hub.status(feed_id);
    assert_eq!(stalled.state, FeedState::Warning);
    assert_eq!(stalled.message.as_deref(), Some("Held up."));
    assert!(near(600), "{:?}", due_in());
    assert!(ctx.sleep(Duration::from_millis(1)).await);
    assert_eq!(state.hub.status(feed_id), stalled);

    // The next refresh clears it. Then a sleep says when the next one comes.
    ctx.emit(vec![]).await.unwrap();
    assert_eq!(state.hub.status(feed_id).state, FeedState::Ok);
    let sleeping = ctx.clone();
    let sleep = tokio::spawn(async move { sleeping.sleep(Duration::from_secs(30)).await });
    assert!(eventually(Duration::from_secs(2), || async { near(30) }).await);
    sleep.abort();

    // Every change was pushed: ok, its due time, warning, ok, its due time.
    let mut pushed = Vec::new();
    while let Some(Some(Ok(frame))) = rx.next().now_or_never() {
        match serde_json::from_str(frame.as_str()).unwrap() {
            ServerMessage::Status { status, .. } => pushed.push(status.state),
            other => panic!("expected a status, got {other:?}"),
        }
    }
    assert_eq!(
        pushed,
        [
            FeedState::Ok,
            FeedState::Ok,
            FeedState::Warning,
            FeedState::Ok,
            FeedState::Ok
        ]
    );
}

#[sqlx::test]
async fn supervisor_restarts_failed_sources(pool: PgPool) {
    let runs = Arc::new(AtomicU32::new(0));
    let mut registry = SourceRegistry::empty();
    registry.register(Flaky { runs: runs.clone() });
    let (state, app) = setup(pool.clone(), registry).await;
    let feed_id = create_feed_widget(&app, "flaky").await;

    // Nothing is asked of a feed's source until someone watches the feed.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(runs.load(Ordering::SeqCst), 0);
    assert_eq!(state.hub.status(feed_id).state, FeedState::Idle);
    let _watching = watch_feeds(&state).await;

    assert!(
        eventually(Duration::from_secs(2), || async {
            state.hub.status(feed_id).state == FeedState::Error
        })
        .await,
        "first run reports the error"
    );
    assert_eq!(
        state.hub.status(feed_id).message.as_deref(),
        Some("upstream unavailable")
    );
    let status = state.hub.status(feed_id);
    let retry = status.due_at.expect("the next attempt") - status.updated_at;
    assert!((1..=3).contains(&retry.num_seconds()), "{retry}");

    assert!(
        eventually(Duration::from_secs(6), || async {
            state.hub.status(feed_id).state == FeedState::Ok
        })
        .await,
        "second run recovers"
    );
    assert_eq!(runs.load(Ordering::SeqCst), 2);
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM feed_items WHERE feed_id = $1")
        .bind(feed_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 1);

    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn start_all_resumes_active_feeds_and_drops_orphans(pool: PgPool) {
    let (state, app) = setup(pool.clone(), manual_registry()).await;
    let feed_id = create_feed_widget(&app, "manual").await;
    state.supervisor.shutdown().await;

    let orphan = Uuid::now_v7();
    sqlx::query("INSERT INTO feeds (id, user_id, source, config) VALUES ($1, $2, 'manual', '{\"name\":\"o\"}')")
        .bind(orphan)
        .bind(state.default_user)
        .execute(&pool)
        .await
        .unwrap();

    // Simulates a restart.
    let (state, _) = setup(pool.clone(), manual_registry()).await;
    state.supervisor.start_all().await.unwrap();
    assert!(state.supervisor.is_running(feed_id));
    assert!(!state.supervisor.is_running(orphan));
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM feeds WHERE id = $1)")
        .bind(orphan)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!exists);

    state.supervisor.shutdown().await;
}
