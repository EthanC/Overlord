//! Shared helpers for integration tests. Tests use `#[sqlx::test]`, which
//! creates a fresh, migrated database per test from `DATABASE_URL` (see the
//! repository's `.env`; start Postgres with `compose.dev.yaml`).

#![allow(dead_code)]

use std::time::Duration;

use async_trait::async_trait;
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use overlord::{
    AppState,
    config::Config,
    realtime::FeedSubscription,
    sources::{ConfigField, FeedContext, Source, SourceMeta, SourceOutput, SourceRegistry},
};
use serde_json::Value;
use sqlx::PgPool;
use tower::ServiceExt;

/// A configurable source that emits nothing, for tests about feed configs.
pub struct Topics;

#[async_trait]
impl Source for Topics {
    fn meta(&self) -> SourceMeta {
        SourceMeta {
            id: "topics".into(),
            name: "Topics".into(),
            description: String::new(),
            fields: vec![
                ConfigField::text("topic", "Topic").default("Overlord"),
                ConfigField::select(
                    "tone",
                    "Tone",
                    &[("neutral", "Neutral"), ("grumpy", "Grumpy")],
                )
                .default("neutral"),
                ConfigField::integer("interval_seconds", "Interval (seconds)", 1, 3600).default(5),
            ],
            output: SourceOutput::Feed,
        }
    }

    async fn run(&self, ctx: FeedContext) -> anyhow::Result<()> {
        ctx.cancelled().await;
        Ok(())
    }
}

/// The built-in sources plus [`Topics`].
pub fn registry() -> SourceRegistry {
    let mut registry = SourceRegistry::builtin(&test_config(500));
    registry.register(Topics);
    registry
}

pub fn test_config(retention: i64) -> Config {
    Config {
        database_url: None,
        listen: "127.0.0.1:0".parse().unwrap(),
        web_dir: None,
        node: "node".into(),
        feed_retention: retention,
        db_max_connections: 5,
        allowed_origins: Vec::new(),
        allowed_hosts: overlord::config::AllowedHosts::default(),
        python_path: Vec::new(),
        x_cookies: None,
        github_token: None,
    }
}

pub async fn setup(pool: PgPool, registry: SourceRegistry) -> (AppState, Router) {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let state = AppState::new(pool, test_config(500), registry)
        .await
        .expect("state");
    let app = overlord::app(state.clone());
    (state, app)
}

pub async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut request = Request::builder().method(method).uri(uri);
    let body = match body {
        Some(json) => {
            request = request.header("content-type", "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let response = app
        .clone()
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into()))
    };
    (status, json)
}

/// Watches every feed there is, as a client with the dashboard open does: a
/// feed's source runs only while someone watches the feed. Call it once the
/// widgets are created, and hold what it returns for as long as they are to run.
pub async fn watch_feeds(state: &AppState) -> Vec<FeedSubscription> {
    let feeds: Vec<uuid::Uuid> = sqlx::query_scalar("SELECT id FROM feeds")
        .fetch_all(&state.db)
        .await
        .unwrap();
    feeds
        .into_iter()
        .map(|feed_id| state.hub.subscribe(feed_id).0)
        .collect()
}

/// Id of the bootstrap dashboard.
pub async fn dashboard_id(app: &Router) -> String {
    let (status, body) = call(app, "GET", "/api/v1/dashboards", None).await;
    assert_eq!(status, StatusCode::OK);
    body[0]["id"].as_str().unwrap().to_owned()
}

/// Polls `check` until it returns true or the timeout elapses.
pub async fn eventually<F, Fut>(timeout: Duration, mut check: F) -> bool
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    let deadline = tokio::time::Instant::now() + timeout;
    while tokio::time::Instant::now() < deadline {
        if check().await {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}
