mod common;

use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use axum::http::StatusCode;
use chrono::Utc;
use common::{call, dashboard_id, eventually, setup};
use futures::{SinkExt, StreamExt};
use overlord::{
    models::FeedState,
    realtime::protocol::ServerMessage,
    sources::{
        FeedContext, NewItem, Source, SourceMeta, SourceOutput, SourceRegistry, context::SourceEnv,
    },
};
use serde_json::json;
use sqlx::PgPool;
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest, http::HeaderValue};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

struct Idle;

#[async_trait]
impl Source for Idle {
    fn meta(&self) -> SourceMeta {
        SourceMeta {
            id: "idle".into(),
            name: "Idle".into(),
            description: String::new(),
            fields: vec![],
            output: SourceOutput::Feed,
        }
    }

    async fn run(&self, ctx: FeedContext) -> anyhow::Result<()> {
        ctx.cancelled().await;
        Ok(())
    }
}

/// Emits a post as it starts, and another each time it is told to.
struct Paced {
    runs: Arc<AtomicU32>,
    more: Arc<tokio::sync::Notify>,
}

#[async_trait]
impl Source for Paced {
    fn meta(&self) -> SourceMeta {
        SourceMeta {
            id: "paced".into(),
            name: "Paced".into(),
            description: String::new(),
            fields: vec![],
            output: SourceOutput::Feed,
        }
    }

    async fn run(&self, ctx: FeedContext) -> anyhow::Result<()> {
        let run = self.runs.fetch_add(1, Ordering::SeqCst);
        let mut posts = 0;
        loop {
            ctx.emit(vec![NewItem {
                external_id: format!("{run}-{posts}"),
                published_at: Utc::now(),
                payload: json!({}),
            }])
            .await?;
            posts += 1;
            tokio::select! {
                () = self.more.notified() => {}
                () = ctx.cancelled() => return Ok(()),
            }
        }
    }
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn next_message(socket: &mut Socket) -> ServerMessage {
    loop {
        let frame = tokio::time::timeout(Duration::from_secs(5), socket.next())
            .await
            .expect("timed out waiting for a frame")
            .expect("socket closed")
            .expect("socket error");
        if let Message::Text(text) = frame {
            return serde_json::from_str(&text).expect("valid server message");
        }
    }
}

#[sqlx::test]
async fn subscribe_and_receive_items(pool: PgPool) {
    let mut registry = SourceRegistry::empty();
    registry.register(Idle);
    let (state, app) = setup(pool.clone(), registry).await;

    let dash = dashboard_id(&app).await;
    let (status, widget) = call(
        &app,
        "POST",
        &format!("/api/v1/dashboards/{dash}/widgets"),
        Some(json!({ "kind": "feed", "layout": { "x": 0, "y": 0, "w": 4, "h": 4 }, "feed": { "source": "idle" } })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let feed_id: Uuid = widget["feed"]["id"].as_str().unwrap().parse().unwrap();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    // Cross-site browser connections are refused.
    let mut request = format!("ws://{addr}/api/v1/ws")
        .into_client_request()
        .unwrap();
    request
        .headers_mut()
        .insert("origin", HeaderValue::from_static("https://evil.example"));
    assert!(tokio_tungstenite::connect_async(request).await.is_err());

    let mut request = format!("ws://{addr}/api/v1/ws")
        .into_client_request()
        .unwrap();
    request.headers_mut().insert(
        "origin",
        HeaderValue::from_str(&format!("http://{addr}")).unwrap(),
    );
    let (mut socket, _) = tokio_tungstenite::connect_async(request).await.unwrap();
    assert!(matches!(
        next_message(&mut socket).await,
        ServerMessage::Hello { protocol: 1 }
    ));

    let unknown = Uuid::now_v7();
    let subscribe = json!({ "type": "subscribe", "feeds": [feed_id, unknown] }).to_string();
    socket.send(Message::Text(subscribe.into())).await.unwrap();

    let mut subscribed = false;
    let mut rejected = false;
    for _ in 0..2 {
        match next_message(&mut socket).await {
            ServerMessage::Subscribed { feed_id: id, .. } if id == feed_id => subscribed = true,
            ServerMessage::Error {
                feed_id: Some(id), ..
            } if id == unknown => rejected = true,
            other => panic!("unexpected {other:?}"),
        }
    }
    assert!(subscribed && rejected);

    let env = SourceEnv::new(pool.clone(), state.hub.clone(), 100).unwrap();
    let ctx = FeedContext::new(feed_id, json!({}), env, CancellationToken::new());
    ctx.emit(vec![NewItem {
        external_id: "x1".into(),
        published_at: Utc::now(),
        payload: json!({ "n": 1 }),
    }])
    .await
    .unwrap();

    // The status may flip to `ok` before the items arrive.
    loop {
        match next_message(&mut socket).await {
            ServerMessage::Items { feed_id: id, items } => {
                assert_eq!(id, feed_id);
                assert_eq!(items.len(), 1);
                assert_eq!(items[0].external_id, "x1");
                break;
            }
            ServerMessage::Status { .. } => continue,
            other => panic!("unexpected {other:?}"),
        }
    }

    // Drain frames already queued (the `ok` status follows the items).
    while tokio::time::timeout(Duration::from_millis(200), socket.next())
        .await
        .is_ok()
    {}

    // After unsubscribing nothing more is delivered for the feed.
    let unsubscribe = json!({ "type": "unsubscribe", "feeds": [feed_id] }).to_string();
    socket
        .send(Message::Text(unsubscribe.into()))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    ctx.emit(vec![NewItem {
        external_id: "x2".into(),
        published_at: Utc::now(),
        payload: json!({}),
    }])
    .await
    .unwrap();
    let quiet = tokio::time::timeout(Duration::from_millis(300), socket.next()).await;
    assert!(quiet.is_err(), "no frames after unsubscribe");

    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn a_feed_is_polled_once_a_client_subscribes(pool: PgPool) {
    let runs = Arc::new(AtomicU32::new(0));
    let more = Arc::new(tokio::sync::Notify::new());
    let mut registry = SourceRegistry::empty();
    registry.register(Paced {
        runs: runs.clone(),
        more: more.clone(),
    });
    let (state, app) = setup(pool.clone(), registry).await;

    let dash = dashboard_id(&app).await;
    let (status, widget) = call(
        &app,
        "POST",
        &format!("/api/v1/dashboards/{dash}/widgets"),
        Some(json!({ "kind": "feed", "layout": { "x": 0, "y": 0, "w": 4, "h": 4 }, "feed": { "source": "paced" } })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let feed_id: Uuid = widget["feed"]["id"].as_str().unwrap().parse().unwrap();
    let items_uri = format!("/api/v1/feeds/{feed_id}/items");
    let stored = || async {
        let (_, page) = call(&app, "GET", &items_uri, None).await;
        page["items"].as_array().unwrap().len()
    };

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = app.clone();
    tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });
    let (mut socket, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/api/v1/ws"))
        .await
        .unwrap();
    assert!(matches!(
        next_message(&mut socket).await,
        ServerMessage::Hello { .. }
    ));

    // The widget is saved and a client is connected, but nobody watches the
    // feed: its source is asked nothing, and reading the feed starts nothing.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(stored().await, 0);
    assert_eq!(runs.load(Ordering::SeqCst), 0);
    assert!(state.supervisor.is_running(feed_id));

    // Subscribing starts it. What it brings first is what the feed missed,
    // so the client is told to load the feed, not handed the post as new.
    let subscribe = json!({ "type": "subscribe", "feeds": [feed_id] }).to_string();
    socket.send(Message::Text(subscribe.into())).await.unwrap();
    match next_message(&mut socket).await {
        ServerMessage::Subscribed { status, .. } => assert_eq!(status.state, FeedState::Idle),
        other => panic!("unexpected {other:?}"),
    }
    let mut states = Vec::new();
    loop {
        match next_message(&mut socket).await {
            ServerMessage::Status { status, .. } => states.push(status.state),
            ServerMessage::Resync { feed_id: id } => {
                assert_eq!(id, feed_id);
                break;
            }
            other => panic!("unexpected {other:?}"),
        }
    }
    assert_eq!(states, [FeedState::Starting]);
    assert_eq!(stored().await, 1, "stored before the client is told");
    match next_message(&mut socket).await {
        ServerMessage::Status { status, .. } => assert_eq!(status.state, FeedState::Ok),
        other => panic!("unexpected {other:?}"),
    }

    // From then on a post is pushed as it arrives.
    more.notify_one();
    match next_message(&mut socket).await {
        ServerMessage::Items { items, .. } => assert_eq!(items[0].external_id, "0-1"),
        other => panic!("unexpected {other:?}"),
    }

    // A second subscription to the feed replaces the first, and a closed
    // connection watches nothing.
    let watchers = state.hub.watchers(feed_id);
    let subscribe = json!({ "type": "subscribe", "feeds": [feed_id] }).to_string();
    socket.send(Message::Text(subscribe.into())).await.unwrap();
    assert!(matches!(
        next_message(&mut socket).await,
        ServerMessage::Subscribed { .. }
    ));
    assert_eq!(*watchers.borrow(), 1);
    socket.close(None).await.unwrap();
    assert!(eventually(Duration::from_secs(5), || async { *watchers.borrow() == 0 }).await);
    assert_eq!(runs.load(Ordering::SeqCst), 1);

    state.supervisor.shutdown().await;
}

/// Sends a request as the client `client` (its `X-Overlord-Client` header).
async fn call_as(
    app: &axum::Router,
    client: &str,
    method: &str,
    uri: &str,
    body: Option<serde_json::Value>,
) -> StatusCode {
    use tower::ServiceExt;
    let request = axum::http::Request::builder()
        .method(method)
        .uri(uri)
        .header("x-overlord-client", client)
        .header("content-type", "application/json")
        .body(match body {
            Some(json) => axum::body::Body::from(json.to_string()),
            None => axum::body::Body::empty(),
        })
        .unwrap();
    app.clone().oneshot(request).await.unwrap().status()
}

async fn expect_changed(socket: &mut Socket, dashboard: Uuid, client: &str) {
    match next_message(socket).await {
        ServerMessage::DashboardChanged {
            dashboard_id,
            origin,
        } => {
            assert_eq!(dashboard_id, dashboard);
            assert_eq!(origin.as_deref(), Some(client));
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[sqlx::test]
async fn dashboard_changes_are_announced(pool: PgPool) {
    let mut registry = SourceRegistry::empty();
    registry.register(Idle);
    let (state, app) = setup(pool, registry).await;
    let dash = dashboard_id(&app).await;
    let dashboard: Uuid = dash.parse().unwrap();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = app.clone();
    tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });
    let (mut socket, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/api/v1/ws"))
        .await
        .unwrap();
    assert!(matches!(
        next_message(&mut socket).await,
        ServerMessage::Hello { .. }
    ));

    // Someone else's (or no) dashboard is refused.
    let unknown = json!({ "type": "subscribe_dashboard", "dashboard_id": Uuid::now_v7() });
    socket
        .send(Message::Text(unknown.to_string().into()))
        .await
        .unwrap();
    assert!(matches!(
        next_message(&mut socket).await,
        ServerMessage::Error { feed_id: None, .. }
    ));

    let subscribe = json!({ "type": "subscribe_dashboard", "dashboard_id": dashboard });
    socket
        .send(Message::Text(subscribe.to_string().into()))
        .await
        .unwrap();
    assert!(matches!(
        next_message(&mut socket).await,
        ServerMessage::DashboardSubscribed { dashboard_id } if dashboard_id == dashboard
    ));

    // Every kind of save is announced, naming the client that made it.
    let widgets = format!("/api/v1/dashboards/{dash}/widgets");
    let body = json!({ "kind": "clock", "layout": { "x": 0, "y": 0, "w": 4, "h": 4 } });
    assert_eq!(
        call_as(&app, "tab-a", "POST", &widgets, Some(body)).await,
        StatusCode::CREATED
    );
    expect_changed(&mut socket, dashboard, "tab-a").await;
    let (_, detail) = call(&app, "GET", &format!("/api/v1/dashboards/{dash}"), None).await;
    let widget = detail["widgets"][0]["id"].as_str().unwrap().to_owned();

    let patch = json!({ "title": "Renamed" });
    let uri = format!("/api/v1/widgets/{widget}");
    assert_eq!(
        call_as(&app, "tab-b", "PATCH", &uri, Some(patch)).await,
        StatusCode::OK
    );
    expect_changed(&mut socket, dashboard, "tab-b").await;

    let layout = |x: i32| json!({ "items": [{ "id": widget, "layout": { "x": x, "y": 0, "w": 4, "h": 4 } }] });
    let layout_uri = format!("/api/v1/dashboards/{dash}/layout");
    assert_eq!(
        call_as(&app, "tab-a", "PUT", &layout_uri, Some(layout(2))).await,
        StatusCode::NO_CONTENT
    );
    expect_changed(&mut socket, dashboard, "tab-a").await;
    // A layout that changes nothing is not.
    assert_eq!(
        call_as(&app, "tab-a", "PUT", &layout_uri, Some(layout(2))).await,
        StatusCode::NO_CONTENT
    );

    let dash_uri = format!("/api/v1/dashboards/{dash}");
    assert_eq!(
        call_as(
            &app,
            "tab-b",
            "PATCH",
            &dash_uri,
            Some(json!({ "locked": true }))
        )
        .await,
        StatusCode::OK
    );
    expect_changed(&mut socket, dashboard, "tab-b").await;

    assert_eq!(
        call_as(&app, "tab-a", "DELETE", &uri, None).await,
        StatusCode::NO_CONTENT
    );
    expect_changed(&mut socket, dashboard, "tab-a").await;

    // A malformed client id is dropped, not refused.
    assert_eq!(
        call_as(
            &app,
            "tab a!",
            "PATCH",
            &dash_uri,
            Some(json!({ "locked": false }))
        )
        .await,
        StatusCode::OK
    );
    assert!(matches!(
        next_message(&mut socket).await,
        ServerMessage::DashboardChanged { origin: None, .. }
    ));

    // After unsubscribing nothing more is delivered for the dashboard.
    let unsubscribe = json!({ "type": "unsubscribe_dashboard", "dashboard_id": dashboard });
    socket
        .send(Message::Text(unsubscribe.to_string().into()))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        call_as(
            &app,
            "tab-a",
            "PATCH",
            &dash_uri,
            Some(json!({ "locked": true }))
        )
        .await,
        StatusCode::OK
    );
    let quiet = tokio::time::timeout(Duration::from_millis(300), socket.next()).await;
    assert!(quiet.is_err(), "no frames after unsubscribe");

    state.supervisor.shutdown().await;
}
