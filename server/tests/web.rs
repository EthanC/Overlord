//! The web app: its files are served from `<web_dir>/client`, and every other path is a
//! page, passed on to the page renderer (a fake one here, standing in for SvelteKit's).

mod common;

use std::path::PathBuf;

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, Uri, header},
    routing::any,
};
use http_body_util::BodyExt;
use overlord::{AppState, web::Renderer};
use sqlx::PgPool;
use tokio::net::TcpListener;
use tower::ServiceExt;

/// A built web app: `index.js` and a few files in `client/`.
fn web_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("overlord-web-{}", uuid::Uuid::now_v7()));
    let immutable = dir.join("client/_app/immutable");
    std::fs::create_dir_all(&immutable).unwrap();
    std::fs::create_dir_all(dir.join("client/demo")).unwrap();
    std::fs::write(dir.join("index.js"), "").unwrap();
    std::fs::write(dir.join("client/favicon.svg"), "<svg/>").unwrap();
    std::fs::write(immutable.join("app.js"), "export {};").unwrap();
    // As the build leaves them: compressed copies beside a file (stand-ins here).
    std::fs::write(immutable.join("app.js.br"), "app.js, brotli").unwrap();
    std::fs::write(dir.join("client/favicon.svg.gz"), "favicon.svg, gzip").unwrap();
    dir
}

/// A renderer that answers every request with what it received.
async fn fake_renderer() -> String {
    let echo = any(|uri: Uri, headers: HeaderMap| async move {
        let header = |name: &str| {
            headers
                .get(name)
                .map_or("-", |v| v.to_str().unwrap_or("?"))
                .to_owned()
        };
        (
            [(header::CONTENT_TYPE, "text/html")],
            format!(
                "page {uri} host={} proto={} encoding={} cookie={}",
                header("x-forwarded-host"),
                header("x-forwarded-proto"),
                header("accept-encoding"),
                header("cookie")
            ),
        )
    });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, Router::new().fallback(echo)).await });
    format!("http://{address}")
}

async fn setup(pool: PgPool) -> (Router, PathBuf) {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let dir = web_dir();
    let mut config = common::test_config(500);
    config.web_dir = Some(dir.clone());
    let mut state = AppState::new(pool, config, common::registry())
        .await
        .unwrap();
    state.renderer = Some(Renderer::at(fake_renderer().await).unwrap());
    (overlord::app(state), dir)
}

async fn get(app: &Router, uri: &str, headers: &[(&str, &str)]) -> (StatusCode, HeaderMap, String) {
    let mut request = Request::builder().uri(uri);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = app
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    (
        parts.status,
        parts.headers,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

#[sqlx::test]
async fn serves_files_and_renders_pages(pool: PgPool) {
    let (app, dir) = setup(pool).await;

    let (status, headers, body) = get(&app, "/favicon.svg", &[("host", "localhost")]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "<svg/>");
    assert_eq!(headers[header::CACHE_CONTROL], "no-cache");

    let (status, headers, _) = get(&app, "/_app/immutable/app.js", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        headers[header::CACHE_CONTROL]
            .to_str()
            .unwrap()
            .contains("immutable")
    );

    // A file the build compressed is served as the build left it, to a browser that accepts
    // that encoding; otherwise the file itself is.
    let (status, headers, body) = get(
        &app,
        "/_app/immutable/app.js",
        &[("accept-encoding", "gzip, deflate, br, zstd")],
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_ENCODING], "br");
    assert_eq!(body, "app.js, brotli");
    assert!(
        headers[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .contains("javascript")
    );
    assert!(
        headers[header::CACHE_CONTROL]
            .to_str()
            .unwrap()
            .contains("immutable")
    );
    let (_, headers, body) = get(
        &app,
        "/_app/immutable/app.js",
        &[("accept-encoding", "gzip")],
    )
    .await;
    assert!(!headers.contains_key(header::CONTENT_ENCODING));
    assert_eq!(body, "export {};");
    let (_, headers, body) = get(&app, "/favicon.svg", &[("accept-encoding", "gzip, br")]).await;
    assert_eq!(headers[header::CONTENT_ENCODING], "gzip");
    assert_eq!(body, "favicon.svg, gzip");
    assert_eq!(headers[header::CACHE_CONTROL], "no-cache");

    // Everything else is a page, folders of `client/` included.
    let browser = [
        ("host", "192.168.1.20:8080"),
        // Not passed on: this server compresses the page itself (not with `identity`, so
        // the test can read it).
        ("accept-encoding", "identity"),
        ("cookie", "sidebar_state=true"),
    ];
    let (status, _, body) = get(&app, "/", &browser).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        "page / host=192.168.1.20:8080 proto=http encoding=- cookie=sidebar_state=true"
    );
    let (_, headers, _) = get(&app, "/", &[("accept-encoding", "br")]).await;
    assert_eq!(headers[header::CONTENT_ENCODING], "br");
    let (_, _, body) = get(&app, "/demo/?view=1", &browser).await;
    assert!(body.starts_with("page /demo/?view=1 "), "{body}");
    let (_, _, body) = get(&app, "/dashboards/abc", &browser).await;
    assert!(body.starts_with("page /dashboards/abc "), "{body}");

    // The API is not a page.
    let (status, _, body) = get(&app, "/api/v1/health", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(body.contains("ok"), "{body}");

    std::fs::remove_dir_all(dir).unwrap();
}

#[sqlx::test]
async fn pages_refuse_unknown_host_names(pool: PgPool) {
    let (app, dir) = setup(pool).await;
    // A page holds the dashboard's data, so it is guarded against DNS rebinding as the API is.
    let (status, _, _) = get(&app, "/", &[("host", "evil.example:8080")]).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _, _) = get(
        &app,
        "/",
        &[("host", "127.0.0.1"), ("x-forwarded-host", "evil.example")],
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    std::fs::remove_dir_all(dir).unwrap();
}
