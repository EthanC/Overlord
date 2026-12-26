mod common;

use axum::http::StatusCode;
use common::{call, dashboard_id, setup};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test]
async fn bootstraps_default_dashboard_idempotently(pool: PgPool) {
    let (_, app) = setup(pool.clone(), common::registry()).await;
    let (status, body) = call(&app, "GET", "/api/v1/dashboards", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.as_array().unwrap().len(), 1);
    assert_eq!(body[0]["name"], "Main");

    // A second startup must not create another user or dashboard.
    let (_, app) = setup(pool, common::registry()).await;
    let (_, body) = call(&app, "GET", "/api/v1/dashboards", None).await;
    assert_eq!(body.as_array().unwrap().len(), 1);
}

#[sqlx::test]
async fn health_and_sources(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let (status, body) = call(&app, "GET", "/api/v1/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");

    let (status, body) = call(&app, "GET", "/api/v1/sources", None).await;
    assert_eq!(status, StatusCode::OK);
    let demo = body
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "demo")
        .expect("demo source");
    assert_eq!(demo["fields"], json!([]));
}

#[sqlx::test]
async fn widget_lifecycle(pool: PgPool) {
    let (state, app) = setup(pool.clone(), common::registry()).await;
    let dash = dashboard_id(&app).await;

    // Create: config is normalized (defaults applied, unknown keys dropped).
    let (status, widget) = call(
        &app,
        "POST",
        &format!("/api/v1/dashboards/{dash}/widgets"),
        Some(json!({
            "kind": "feed",
            "title": "  Demo  ",
            "layout": { "x": 0, "y": 0, "w": 6, "h": 8 },
            "settings": { "density": "compact" },
            "feed": { "source": "topics", "config": { "topic": "Rust", "bogus": true } }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{widget}");
    assert_eq!(widget["title"], "Demo");
    assert_eq!(widget["settings"]["density"], "compact");
    let config = &widget["feed"]["config"];
    assert_eq!(config["topic"], "Rust");
    assert_eq!(config["interval_seconds"], 5);
    assert!(config.get("bogus").is_none());
    let widget_id = widget["id"].as_str().unwrap().to_owned();
    let feed_id: Uuid = widget["feed"]["id"].as_str().unwrap().parse().unwrap();
    assert!(state.supervisor.is_running(feed_id));

    // Read back through the dashboard.
    let (status, detail) = call(&app, "GET", &format!("/api/v1/dashboards/{dash}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(detail["widgets"].as_array().unwrap().len(), 1);

    // Partial update keeps the feed.
    let (status, updated) = call(
        &app,
        "PATCH",
        &format!("/api/v1/widgets/{widget_id}"),
        Some(json!({ "title": "Renamed" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["title"], "Renamed");
    assert_eq!(updated["icon"], "");
    assert_eq!(updated["feed"]["id"], feed_id.to_string());

    // The icon override is per widget; an empty string resets it.
    let (status, updated) = call(
        &app,
        "PATCH",
        &format!("/api/v1/widgets/{widget_id}"),
        Some(json!({ "icon": "rocket" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["icon"], "rocket");
    assert_eq!(updated["title"], "Renamed");
    let (_, updated) = call(
        &app,
        "PATCH",
        &format!("/api/v1/widgets/{widget_id}"),
        Some(json!({ "icon": "" })),
    )
    .await;
    assert_eq!(updated["icon"], "");

    // Bulk layout save.
    let (status, _) = call(
        &app,
        "PUT",
        &format!("/api/v1/dashboards/{dash}/layout"),
        Some(
            json!({ "items": [{ "id": widget_id, "layout": { "x": 2, "y": 3, "w": 5, "h": 9 } }] }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, detail) = call(&app, "GET", &format!("/api/v1/dashboards/{dash}"), None).await;
    assert_eq!(
        detail["widgets"][0]["layout"],
        json!({ "x": 2, "y": 3, "w": 5, "h": 9 })
    );

    // Changing the config moves the widget to a new feed; the old one is removed.
    let (status, updated) = call(
        &app,
        "PATCH",
        &format!("/api/v1/widgets/{widget_id}"),
        Some(json!({ "feed": { "source": "topics", "config": { "topic": "Svelte" } } })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let new_feed_id: Uuid = updated["feed"]["id"].as_str().unwrap().parse().unwrap();
    assert_ne!(new_feed_id, feed_id);
    assert!(!state.supervisor.is_running(feed_id));
    assert!(state.supervisor.is_running(new_feed_id));
    let old_exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM feeds WHERE id = $1)")
        .bind(feed_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!old_exists);

    // Delete removes the widget and its now-unused feed.
    let (status, _) = call(
        &app,
        "DELETE",
        &format!("/api/v1/widgets/{widget_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(!state.supervisor.is_running(new_feed_id));
    let (status, _) = call(
        &app,
        "DELETE",
        &format!("/api/v1/widgets/{widget_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let feeds: i64 = sqlx::query_scalar("SELECT count(*) FROM feeds")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(feeds, 0);

    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn identical_configs_share_a_feed(pool: PgPool) {
    let (state, app) = setup(pool, common::registry()).await;
    let dash = dashboard_id(&app).await;
    let create = |topic: &'static str| {
        let app = app.clone();
        let dash = dash.clone();
        async move {
            let (status, widget) = call(
                &app,
                "POST",
                &format!("/api/v1/dashboards/{dash}/widgets"),
                Some(json!({
                    "kind": "feed",
                    "layout": { "x": 0, "y": 0, "w": 4, "h": 4 },
                    // Key order and defaults must not matter.
                    "feed": { "source": "topics", "config": { "tone": "neutral", "topic": topic } }
                })),
            )
            .await;
            assert_eq!(status, StatusCode::CREATED);
            widget
        }
    };
    let a = create("Same").await;
    let b = create("Same").await;
    assert_eq!(a["feed"]["id"], b["feed"]["id"]);

    let feed_id: Uuid = a["feed"]["id"].as_str().unwrap().parse().unwrap();
    let (status, _) = call(
        &app,
        "DELETE",
        &format!("/api/v1/widgets/{}", a["id"].as_str().unwrap()),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(
        state.supervisor.is_running(feed_id),
        "feed still used by the other widget"
    );

    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn unshared_sources_give_each_widget_its_own_feed(pool: PgPool) {
    let (state, app) = setup(pool, common::registry()).await;
    let dash = dashboard_id(&app).await;
    let demo = json!({ "source": "demo", "config": {} });
    let mut feeds = Vec::new();
    let mut widget = Value::Null;
    for _ in 0..2 {
        let (status, body) = call(
            &app,
            "POST",
            &format!("/api/v1/dashboards/{dash}/widgets"),
            Some(json!({
                "kind": "feed",
                "layout": { "x": 0, "y": 0, "w": 4, "h": 4 },
                "feed": demo
            })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        feeds.push(body["feed"]["id"].clone());
        widget = body;
    }
    assert_ne!(feeds[0], feeds[1]);

    // Saving the same source and config again keeps the widget's own feed.
    let url = format!("/api/v1/widgets/{}", widget["id"].as_str().unwrap());
    let (status, body) = call(&app, "PATCH", &url, Some(json!({ "feed": demo }))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["feed"]["id"], feeds[1]);

    // Switching to a shared source and back gives it a new one.
    let topics = json!({ "feed": { "source": "topics", "config": {} } });
    call(&app, "PATCH", &url, Some(topics)).await;
    let (_, body) = call(&app, "PATCH", &url, Some(json!({ "feed": demo }))).await;
    assert_ne!(body["feed"]["id"], feeds[0]);
    assert_ne!(body["feed"]["id"], feeds[1]);

    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn rejects_invalid_requests_with_json_errors(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let dash = dashboard_id(&app).await;
    let url = format!("/api/v1/dashboards/{dash}/widgets");
    let layout = json!({ "x": 0, "y": 0, "w": 4, "h": 4 });

    let cases = [
        json!({ "kind": "Bad Kind", "layout": layout }),
        json!({ "kind": "feed", "layout": { "x": 190, "y": 0, "w": 10, "h": 4 } }),
        json!({ "kind": "feed", "layout": { "x": 0, "y": 20, "w": 4, "h": 5 } }),
        json!({ "kind": "feed", "layout": layout, "icon": "Not An Icon" }),
        json!({ "kind": "feed", "layout": layout, "icon": "-rocket" }),
        json!({ "kind": "feed", "layout": { "x": 2147483647, "y": 0, "w": 1, "h": 1 } }),
        json!({ "kind": "feed", "layout": layout, "settings": [] }),
        json!({ "kind": "feed", "layout": layout, "feed": { "source": "nope" } }),
        json!({ "kind": "feed", "layout": layout, "feed": { "source": "topics", "config": { "interval_seconds": 0 } } }),
        json!({ "kind": "feed" }),
    ];
    for body in cases {
        let (status, error) = call(&app, "POST", &url, Some(body.clone())).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(error["error"]["code"], "bad_request", "{body}");
    }

    let missing = Uuid::now_v7();
    let (status, error) = call(
        &app,
        "POST",
        &format!("/api/v1/dashboards/{missing}/widgets"),
        Some(json!({ "kind": "feed", "layout": layout })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(error["error"]["code"], "not_found");

    // Huge coordinates are rejected, not wrapped around (or a panic in debug builds).
    let (status, error) = call(
        &app,
        "PUT",
        &format!("/api/v1/dashboards/{dash}/layout"),
        Some(json!({ "items": [{ "id": missing, "layout": { "x": 2147483647, "y": 0, "w": 1, "h": 1 } }] })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["error"]["code"], "bad_request");

    let (status, error) = call(
        &app,
        "PATCH",
        &format!("/api/v1/widgets/{missing}"),
        Some(json!({ "title": "x" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(error["error"]["code"], "not_found");

    let (status, error) = call(&app, "GET", "/api/v1/dashboards/not-a-uuid", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["error"]["code"], "bad_request");

    let (status, error) = call(&app, "GET", "/api/v1/nope", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(error["error"]["code"], "not_found");
}

#[sqlx::test]
async fn widgets_without_feeds(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let dash = dashboard_id(&app).await;
    let (status, widget) = call(
        &app,
        "POST",
        &format!("/api/v1/dashboards/{dash}/widgets"),
        Some(json!({ "kind": "note", "layout": { "x": 0, "y": 0, "w": 3, "h": 3 } })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert!(widget["feed"].is_null());
    assert_eq!(widget["settings"], json!({}));
}

#[sqlx::test]
async fn rejects_unknown_host_names(pool: PgPool) {
    use axum::{body::Body, http::Request};
    use tower::ServiceExt;

    let (_, app) = setup(pool, common::registry()).await;
    let request = |headers: &[(&str, &str)]| {
        let mut builder = Request::builder().uri("/api/v1/dashboards");
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        builder.body(Body::empty()).unwrap()
    };
    let status = |headers: &'static [(&'static str, &'static str)]| {
        let app = app.clone();
        let request = request(headers);
        async move { app.oneshot(request).await.unwrap().status() }
    };

    // IP addresses and localhost are always fine.
    assert_eq!(status(&[("host", "127.0.0.1:8080")]).await, StatusCode::OK);
    assert_eq!(status(&[("host", "[::1]:8080")]).await, StatusCode::OK);
    assert_eq!(status(&[("host", "localhost:5173")]).await, StatusCode::OK);
    // A name the DNS of a malicious site could point at Overlord is not.
    assert_eq!(
        status(&[("host", "evil.example:8080")]).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        status(&[
            ("host", "127.0.0.1:8080"),
            ("x-forwarded-host", "evil.example")
        ])
        .await,
        StatusCode::FORBIDDEN
    );
    // The WebSocket is guarded the same way.
    let ws = Request::builder()
        .uri("/api/v1/ws")
        .header("host", "evil.example:8080")
        .header("origin", "http://evil.example:8080")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.clone().oneshot(ws).await.unwrap().status(),
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test]
async fn concurrent_feed_switches_leave_no_orphaned_feed(pool: PgPool) {
    let (state, app) = setup(pool.clone(), common::registry()).await;
    let dash = dashboard_id(&app).await;
    let (status, widget) = call(
        &app,
        "POST",
        &format!("/api/v1/dashboards/{dash}/widgets"),
        Some(json!({
            "kind": "feed",
            "layout": { "x": 0, "y": 0, "w": 6, "h": 8 },
            "feed": { "source": "topics", "config": { "topic": "start" } }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{widget}");
    let url = format!("/api/v1/widgets/{}", widget["id"].as_str().unwrap());

    for round in 0..10 {
        let switch = |topic: String| {
            let (app, url) = (app.clone(), url.clone());
            async move {
                call(
                    &app,
                    "PATCH",
                    &url,
                    Some(json!({ "feed": { "source": "topics", "config": { "topic": topic } } })),
                )
                .await
                .0
            }
        };
        let (a, b) = tokio::join!(switch(format!("a{round}")), switch(format!("b{round}")));
        assert_eq!((a, b), (StatusCode::OK, StatusCode::OK));
    }

    // Exactly the feed the widget ended on survives, and only it is running.
    let feeds: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM feeds")
        .fetch_all(&pool)
        .await
        .unwrap();
    let current: Uuid = sqlx::query_scalar("SELECT feed_id FROM widgets")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(feeds, vec![current]);
    assert!(state.supervisor.is_running(current));
}

#[sqlx::test]
async fn a_feed_taken_up_while_its_last_widget_goes_is_kept(pool: PgPool) {
    let (state, app) = setup(pool.clone(), common::registry()).await;
    let dash = dashboard_id(&app).await;
    let widgets = format!("/api/v1/dashboards/{dash}/widgets");
    let add = || {
        let (app, widgets) = (app.clone(), widgets.clone());
        async move {
            let body = json!({
                "kind": "feed",
                "layout": { "x": 0, "y": 0, "w": 6, "h": 8 },
                "feed": { "source": "topics", "config": { "topic": "shared" } }
            });
            call(&app, "POST", &widgets, Some(body)).await
        }
    };
    let (status, mut widget) = add().await;
    assert_eq!(status, StatusCode::CREATED, "{widget}");

    // One tab removes the feed's only widget as another adds one with the
    // same config: whichever comes first, both succeed.
    for round in 0..20 {
        let url = format!("/api/v1/widgets/{}", widget["id"].as_str().unwrap());
        let remove = async { call(&app, "DELETE", &url, None).await.0 };
        let (removed, (added, next)) = tokio::join!(remove, add());
        assert_eq!(removed, StatusCode::NO_CONTENT, "round {round}");
        assert_eq!(added, StatusCode::CREATED, "round {round}: {next}");
        widget = next;
    }

    // The widget left has its feed, the only one, and it is running.
    let feeds: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM feeds")
        .fetch_all(&pool)
        .await
        .unwrap();
    let current: Uuid = sqlx::query_scalar("SELECT feed_id FROM widgets")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(feeds, vec![current]);
    assert!(state.supervisor.is_running(current));
}

#[sqlx::test]
async fn concurrent_layout_saves_all_succeed(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let dash = dashboard_id(&app).await;
    let mut ids = Vec::new();
    for x in [0, 6] {
        let (status, widget) = call(
            &app,
            "POST",
            &format!("/api/v1/dashboards/{dash}/widgets"),
            Some(json!({ "kind": "clock", "layout": { "x": x, "y": 0, "w": 6, "h": 4 } })),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{widget}");
        ids.push(widget["id"].as_str().unwrap().to_owned());
    }
    let path = format!("/api/v1/dashboards/{dash}/layout");

    // Two tabs save at the same moment, each a move of its own widget.
    for round in 1..=10 {
        let save = |index: usize| {
            let (app, path) = (app.clone(), path.clone());
            let layout = json!({ "x": index * 6, "y": round, "w": 6, "h": 4 });
            let body = json!({ "items": [{ "id": ids[index], "layout": layout }] });
            async move { call(&app, "PUT", &path, Some(body)).await.0 }
        };
        let (a, b) = tokio::join!(save(0), save(1));
        assert_eq!(
            (a, b),
            (StatusCode::NO_CONTENT, StatusCode::NO_CONTENT),
            "round {round}"
        );
    }

    let (_, detail) = call(&app, "GET", &format!("/api/v1/dashboards/{dash}"), None).await;
    for widget in detail["widgets"].as_array().unwrap() {
        assert_eq!(widget["layout"]["y"], 10, "{widget}");
    }
}

#[sqlx::test]
async fn renames_dashboards(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let dash = dashboard_id(&app).await;
    let path = format!("/api/v1/dashboards/{dash}");

    let (status, body) = call(&app, "PATCH", &path, Some(json!({ "name": "  Work  " }))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["name"], "Work");
    let (_, detail) = call(&app, "GET", &path, None).await;
    assert_eq!(detail["dashboard"]["name"], "Work");

    // An empty body changes nothing.
    let (status, body) = call(&app, "PATCH", &path, Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], "Work");

    for name in [json!("   "), json!("x".repeat(101))] {
        let (status, _) = call(&app, "PATCH", &path, Some(json!({ "name": name }))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{name}");
    }

    let missing = Uuid::now_v7();
    let (status, _) = call(
        &app,
        "PATCH",
        &format!("/api/v1/dashboards/{missing}"),
        Some(json!({ "name": "Nope" })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test]
async fn locks_dashboards(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let dash = dashboard_id(&app).await;
    let path = format!("/api/v1/dashboards/{dash}");

    let (_, detail) = call(&app, "GET", &path, None).await;
    assert_eq!(detail["dashboard"]["locked"], false);

    let (status, body) = call(&app, "PATCH", &path, Some(json!({ "locked": true }))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["locked"], true);
    let (_, detail) = call(&app, "GET", &path, None).await;
    assert_eq!(detail["dashboard"]["locked"], true);

    // Renaming leaves the lock alone.
    let (_, body) = call(&app, "PATCH", &path, Some(json!({ "name": "Wall" }))).await;
    assert_eq!(body["locked"], true);

    let (_, body) = call(&app, "PATCH", &path, Some(json!({ "locked": false }))).await;
    assert_eq!(body["locked"], false);
    assert_eq!(body["name"], "Wall");

    let (status, _) = call(&app, "PATCH", &path, Some(json!({ "locked": "yes" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn sets_widget_margins(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let dash = dashboard_id(&app).await;
    let path = format!("/api/v1/dashboards/{dash}");

    let (_, detail) = call(&app, "GET", &path, None).await;
    assert_eq!(detail["dashboard"]["widget_margin"], "small");

    for margin in ["small", "medium", "large", "none"] {
        let body = json!({ "widget_margin": margin });
        let (status, body) = call(&app, "PATCH", &path, Some(body)).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["widget_margin"], margin);
        let (_, detail) = call(&app, "GET", &path, None).await;
        assert_eq!(detail["dashboard"]["widget_margin"], margin);
    }

    // Other updates leave the margin alone.
    call(
        &app,
        "PATCH",
        &path,
        Some(json!({ "widget_margin": "medium" })),
    )
    .await;
    let (_, body) = call(&app, "PATCH", &path, Some(json!({ "locked": true }))).await;
    assert_eq!(body["widget_margin"], "medium");

    for margin in [json!("huge"), json!(8), json!(null), json!("Small")] {
        let body = json!({ "widget_margin": margin });
        let (status, _) = call(&app, "PATCH", &path, Some(body)).await;
        // `null` means "unchanged", like an absent field.
        let expected = if margin.is_null() {
            StatusCode::OK
        } else {
            StatusCode::BAD_REQUEST
        };
        assert_eq!(status, expected, "{margin}");
    }
}

#[sqlx::test]
async fn sets_widget_radii(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let dash = dashboard_id(&app).await;
    let path = format!("/api/v1/dashboards/{dash}");

    let (_, detail) = call(&app, "GET", &path, None).await;
    assert_eq!(detail["dashboard"]["widget_radius"], "small");

    for radius in ["medium", "large", "none", "small"] {
        let body = json!({ "widget_radius": radius });
        let (status, body) = call(&app, "PATCH", &path, Some(body)).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["widget_radius"], radius);
        let (_, detail) = call(&app, "GET", &path, None).await;
        assert_eq!(detail["dashboard"]["widget_radius"], radius);
    }

    // Other updates leave the radius alone, and it leaves them alone.
    call(
        &app,
        "PATCH",
        &path,
        Some(json!({ "widget_radius": "large", "widget_margin": "none" })),
    )
    .await;
    let (_, body) = call(&app, "PATCH", &path, Some(json!({ "locked": true }))).await;
    assert_eq!(body["widget_radius"], "large");
    let (_, body) = call(
        &app,
        "PATCH",
        &path,
        Some(json!({ "widget_radius": "small" })),
    )
    .await;
    assert_eq!(body["widget_margin"], "none");

    for radius in [json!("round"), json!(4), json!(null), json!("Large")] {
        let body = json!({ "widget_radius": radius });
        let (status, _) = call(&app, "PATCH", &path, Some(body)).await;
        // `null` means "unchanged", like an absent field.
        let expected = if radius.is_null() {
            StatusCode::OK
        } else {
            StatusCode::BAD_REQUEST
        };
        assert_eq!(status, expected, "{radius}");
    }
}

#[sqlx::test]
async fn sets_themes(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let dash = dashboard_id(&app).await;
    let path = format!("/api/v1/dashboards/{dash}");

    let (_, detail) = call(&app, "GET", &path, None).await;
    assert_eq!(detail["dashboard"]["theme"], "obsidian");

    for theme in ["system", "obsidian"] {
        let body = json!({ "theme": theme });
        let (status, body) = call(&app, "PATCH", &path, Some(body)).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["theme"], theme);
        let (_, detail) = call(&app, "GET", &path, None).await;
        assert_eq!(detail["dashboard"]["theme"], theme);
    }

    // Other updates leave the theme alone, and it leaves them alone.
    call(&app, "PATCH", &path, Some(json!({ "theme": "obsidian" }))).await;
    let (_, body) = call(
        &app,
        "PATCH",
        &path,
        Some(json!({ "widget_radius": "large" })),
    )
    .await;
    assert_eq!(body["theme"], "obsidian");
    let (_, body) = call(&app, "PATCH", &path, Some(json!({ "theme": "system" }))).await;
    assert_eq!(body["widget_radius"], "large");

    for theme in [json!("dark"), json!(1), json!(null), json!("Obsidian")] {
        let body = json!({ "theme": theme });
        let (status, _) = call(&app, "PATCH", &path, Some(body)).await;
        // `null` means "unchanged", like an absent field.
        let expected = if theme.is_null() {
            StatusCode::OK
        } else {
            StatusCode::BAD_REQUEST
        };
        assert_eq!(status, expected, "{theme}");
    }
}

#[sqlx::test]
async fn sets_arrival_animation(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let dash = dashboard_id(&app).await;
    let path = format!("/api/v1/dashboards/{dash}");

    let (_, detail) = call(&app, "GET", &path, None).await;
    assert_eq!(detail["dashboard"]["animate_arrivals"], false);
    assert_eq!(detail["dashboard"]["arrival_ms"], 300);

    let body = json!({ "animate_arrivals": true, "arrival_ms": 650 });
    let (status, body) = call(&app, "PATCH", &path, Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["animate_arrivals"], true);
    assert_eq!(body["arrival_ms"], 650);
    let (_, detail) = call(&app, "GET", &path, None).await;
    assert_eq!(detail["dashboard"]["animate_arrivals"], true);
    assert_eq!(detail["dashboard"]["arrival_ms"], 650);

    // Each field changes alone, and other updates leave both alone.
    let (_, body) = call(&app, "PATCH", &path, Some(json!({ "arrival_ms": 100 }))).await;
    assert_eq!(body["animate_arrivals"], true);
    assert_eq!(body["arrival_ms"], 100);
    let body = json!({ "animate_arrivals": false });
    let (_, body) = call(&app, "PATCH", &path, Some(body)).await;
    assert_eq!(body["animate_arrivals"], false);
    assert_eq!(body["arrival_ms"], 100);
    let (_, body) = call(&app, "PATCH", &path, Some(json!({ "locked": true }))).await;
    assert_eq!(body["arrival_ms"], 100);

    for ms in [json!(99), json!(2001), json!(-1), json!(1.5), json!("300")] {
        let body = json!({ "arrival_ms": ms });
        let (status, _) = call(&app, "PATCH", &path, Some(body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{ms}");
    }
    let body = json!({ "animate_arrivals": "yes" });
    let (status, _) = call(&app, "PATCH", &path, Some(body)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (_, body) = call(&app, "PATCH", &path, Some(json!({ "arrival_ms": 2000 }))).await;
    assert_eq!(body["arrival_ms"], 2000);
}

#[sqlx::test]
async fn sets_animation_autoplay(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let dash = dashboard_id(&app).await;
    let path = format!("/api/v1/dashboards/{dash}");

    let (_, detail) = call(&app, "GET", &path, None).await;
    assert_eq!(detail["dashboard"]["autoplay_animations"], false);

    let body = json!({ "autoplay_animations": true });
    let (status, body) = call(&app, "PATCH", &path, Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["autoplay_animations"], true);
    let (_, detail) = call(&app, "GET", &path, None).await;
    assert_eq!(detail["dashboard"]["autoplay_animations"], true);

    // Other updates leave it alone.
    let body = json!({ "animate_arrivals": true, "locked": true });
    let (_, body) = call(&app, "PATCH", &path, Some(body)).await;
    assert_eq!(body["autoplay_animations"], true);

    let body = json!({ "autoplay_animations": false });
    let (_, body) = call(&app, "PATCH", &path, Some(body)).await;
    assert_eq!(body["autoplay_animations"], false);
    assert_eq!(body["animate_arrivals"], true);

    let body = json!({ "autoplay_animations": "yes" });
    let (status, _) = call(&app, "PATCH", &path, Some(body)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn sets_explicit_media_blur(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let dash = dashboard_id(&app).await;
    let path = format!("/api/v1/dashboards/{dash}");

    // Explicit media is blurred unless the dashboard says otherwise.
    let (_, detail) = call(&app, "GET", &path, None).await;
    assert_eq!(detail["dashboard"]["blur_explicit"], true);

    let body = json!({ "blur_explicit": false });
    let (status, body) = call(&app, "PATCH", &path, Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["blur_explicit"], false);
    let (_, detail) = call(&app, "GET", &path, None).await;
    assert_eq!(detail["dashboard"]["blur_explicit"], false);

    // Other updates leave it alone.
    let body = json!({ "autoplay_animations": true, "locked": true });
    let (_, body) = call(&app, "PATCH", &path, Some(body)).await;
    assert_eq!(body["blur_explicit"], false);

    let body = json!({ "blur_explicit": true });
    let (_, body) = call(&app, "PATCH", &path, Some(body)).await;
    assert_eq!(body["blur_explicit"], true);
    assert_eq!(body["autoplay_animations"], true);

    let body = json!({ "blur_explicit": "yes" });
    let (status, _) = call(&app, "PATCH", &path, Some(body)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn sets_post_translation(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let dash = dashboard_id(&app).await;
    let path = format!("/api/v1/dashboards/{dash}");

    // Posts show their translations unless the dashboard says otherwise.
    let (_, detail) = call(&app, "GET", &path, None).await;
    assert_eq!(detail["dashboard"]["translate_posts"], true);

    let body = json!({ "translate_posts": false });
    let (status, body) = call(&app, "PATCH", &path, Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["translate_posts"], false);
    let (_, detail) = call(&app, "GET", &path, None).await;
    assert_eq!(detail["dashboard"]["translate_posts"], false);

    // Other updates leave it alone, and it leaves them.
    let body = json!({ "blur_explicit": false, "locked": true });
    let (_, body) = call(&app, "PATCH", &path, Some(body)).await;
    assert_eq!(body["translate_posts"], false);

    let body = json!({ "translate_posts": true });
    let (_, body) = call(&app, "PATCH", &path, Some(body)).await;
    assert_eq!(body["translate_posts"], true);
    assert_eq!(body["blur_explicit"], false);

    let body = json!({ "translate_posts": "yes" });
    let (status, _) = call(&app, "PATCH", &path, Some(body)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// The demo's stock cards ask the demo's resolver, which makes a day's prices up.
#[sqlx::test]
async fn tells_what_a_demo_asset_trades_at(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let (status, quote) = call(&app, "GET", "/api/v1/stocks/demo/LMNA", None).await;
    assert_eq!(status, StatusCode::OK, "{quote}");
    let points = quote["points"].as_array().unwrap();
    assert!(
        (12..=288).contains(&points.len()),
        "{} points",
        points.len()
    );
    assert_eq!(quote["price"], points[points.len() - 1]);
    assert_eq!(quote["currency"], "USD");
    assert!(quote["change_percent"].is_number());
    // Asked again, it says the same (within the same five minutes, all but always).
    let (_, again) = call(&app, "GET", "/api/v1/stocks/demo/lmna", None).await;
    assert_eq!(again["points"][0], quote["points"][0]);

    for path in [
        "/api/v1/stocks/demo/SPCX",
        "/api/v1/stocks/demo/LMNA%2F..",
        "/api/v1/stocks/nope/LMNA",
    ] {
        let (status, body) = call(&app, "GET", path, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(body["error"]["code"], "not_found");
    }
}

/// The previews of the demo's authors ask the demo's resolver, which makes them up.
#[sqlx::test]
async fn tells_who_a_demo_author_is(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let (status, profile) = call(&app, "GET", "/api/v1/profiles/demo/GraceLoop", None).await;
    assert_eq!(status, StatusCode::OK, "{profile}");
    assert_eq!(profile["user"]["handle"], "graceloop");
    assert_eq!(profile["banner"]["width"], 1500);
    assert_eq!(profile["bio"][1]["text"], "@adabyte");
    assert_eq!(profile["bio"][1]["link"], "https://example.com/@adabyte");
    assert!(profile["followers"].is_number());

    for path in [
        "/api/v1/profiles/demo/nobody",
        "/api/v1/profiles/demo/adabyte%2F..",
        "/api/v1/profiles/nope/adabyte",
    ] {
        let (status, body) = call(&app, "GET", path, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(body["error"]["code"], "not_found");
    }
}

/// The previews of the posts that demo posts reply to ask the demo's resolver, which makes
/// one up from its link alone: the same each time.
#[sqlx::test]
async fn tells_what_a_demo_post_replies_to(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let path = |id: u32| {
        format!("/api/v1/posts/demo?url=https%3A%2F%2Fexample.com%2F%40graceloop%2Fposts%2F{id}")
    };
    let mut told = 0;
    for id in 1_797_000_000..1_797_000_020 {
        let (status, post) = call(&app, "GET", &path(id), None).await;
        assert_eq!(call(&app, "GET", &path(id), None).await.1, post);
        // Some are not to be had.
        if status == StatusCode::NOT_FOUND {
            continue;
        }
        assert_eq!(status, StatusCode::OK, "{post}");
        assert_eq!(post["author"]["handle"], "graceloop");
        assert_eq!(
            post["url"],
            format!("https://example.com/@graceloop/posts/{id}")
        );
        assert!(post["published_at"].is_string());
        told += 1;
    }
    assert!((10..20).contains(&told), "{told} of 20");

    for path in [
        path(7),
        "/api/v1/posts/demo?url=https%3A%2F%2Fexample.com%2F%40graceloop".into(),
        "/api/v1/posts/nope?url=https%3A%2F%2Fexample.com%2F%40graceloop%2Fposts%2F1797000000"
            .into(),
    ] {
        let (status, body) = call(&app, "GET", &path, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
        assert_eq!(body["error"]["code"], "not_found");
    }
}

/// Layouts are in the cells of one grid: 24 rows and, from the left, as many columns as
/// the widest screen shows.
#[sqlx::test]
async fn checks_layouts_against_the_grid(pool: PgPool) {
    let (_, app) = setup(pool, common::registry()).await;
    let dash = dashboard_id(&app).await;
    let path = format!("/api/v1/dashboards/{dash}");
    let widgets = format!("{path}/widgets");
    let layout_path = format!("{path}/layout");

    // A dashboard has no grid size any more.
    let (_, detail) = call(&app, "GET", &path, None).await;
    assert!(detail["dashboard"].get("grid_size").is_none(), "{detail}");

    let create = |layout: Value| {
        let (app, widgets) = (app.clone(), widgets.clone());
        async move {
            let body = json!({ "kind": "clock", "layout": layout });
            call(&app, "POST", &widgets, Some(body)).await
        }
    };
    // Past the columns a 1080p or 1440p screen shows, up to the last one stored.
    let (status, widget) = create(json!({ "x": 180, "y": 0, "w": 12, "h": 24 })).await;
    assert_eq!(status, StatusCode::CREATED, "{widget}");
    let id = widget["id"].as_str().unwrap().to_owned();
    for outside in [
        json!({ "x": 181, "y": 0, "w": 12, "h": 6 }),
        json!({ "x": 0, "y": 0, "w": 193, "h": 6 }),
        json!({ "x": 0, "y": 19, "w": 12, "h": 6 }),
        json!({ "x": 0, "y": 0, "w": 12, "h": 25 }),
    ] {
        let (status, _) = create(outside.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{outside}");

        let body = json!({ "layout": outside });
        let (status, _) = call(&app, "PATCH", &format!("/api/v1/widgets/{id}"), Some(body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{outside}");

        let body = json!({ "items": [{ "id": id, "layout": outside }] });
        let (status, _) = call(&app, "PUT", &layout_path, Some(body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{outside}");
    }

    let inside = json!({ "x": 96, "y": 18, "w": 96, "h": 6 });
    let body = json!({ "layout": inside });
    let (status, widget) = call(&app, "PATCH", &format!("/api/v1/widgets/{id}"), Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{widget}");
    assert_eq!(widget["layout"], inside);

    let inside = json!({ "x": 0, "y": 0, "w": 192, "h": 24 });
    let body = json!({ "items": [{ "id": id, "layout": inside }] });
    let (status, _) = call(&app, "PUT", &layout_path, Some(body)).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, detail) = call(&app, "GET", &path, None).await;
    assert_eq!(detail["widgets"][0]["layout"], inside);
}
