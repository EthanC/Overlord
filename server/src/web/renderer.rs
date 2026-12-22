//! The page renderer: the web app's SvelteKit server (`adapter-node`), which
//! renders every page on the server. It runs as a child process on a local
//! port, and [`Renderer::render`] passes page requests on to it.

use std::{
    net::{Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener},
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};

use anyhow::Context;
use axum::{
    body::Body,
    extract::Request,
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use tokio::{process::Command, task::JoinHandle, time::Instant};
use tokio_util::sync::CancellationToken;

/// Largest request body passed on: pages take no uploads.
const MAX_BODY: usize = 1 << 20;
/// How long a request waits for the renderer to accept connections (while it starts).
const STARTUP_WAIT: Duration = Duration::from_secs(10);
const RETRY_EVERY: Duration = Duration::from_millis(100);
/// Restart backoff: doubles from `MIN_BACKOFF` to `MAX_BACKOFF`, and starts over once
/// the renderer has run for `HEALTHY_AFTER`.
const MIN_BACKOFF: Duration = Duration::from_secs(1);
const MAX_BACKOFF: Duration = Duration::from_secs(30);
const HEALTHY_AFTER: Duration = Duration::from_secs(60);
/// How long a connection to the renderer is kept for the next request. Node
/// closes one that was idle for 5 s (`keepAliveTimeout`), and a request sent
/// just as it does can fail; a connection is therefore given up before Node
/// would.
const IDLE_CONNECTION: Duration = Duration::from_secs(4);

/// Variables the renderer inherits from the server's environment. Everything else
/// (the database password, `X_COOKIES`) stays out of it.
const INHERITED_ENV: &[&str] = &[
    "PATH",
    "HOME",
    "TZ",
    "LANG",
    "LC_ALL",
    "TMPDIR",
    "TEMP",
    "TMP",
    "SYSTEMROOT",
    "NODE_OPTIONS",
    "NODE_EXTRA_CA_CERTS",
];

const X_FORWARDED_HOST: HeaderName = HeaderName::from_static("x-forwarded-host");
const X_FORWARDED_PROTO: HeaderName = HeaderName::from_static("x-forwarded-proto");

/// Whether a header describes one connection, not the message, so it is not passed on.
fn hop_by_hop(name: &HeaderName) -> bool {
    matches!(
        name.as_str(),
        "connection"
            | "keep-alive"
            | "proxy-authenticate"
            | "proxy-authorization"
            | "proxy-connection"
            | "te"
            | "trailer"
            | "transfer-encoding"
            | "upgrade"
    )
}

/// Where page requests go. Cheap to clone.
#[derive(Clone)]
pub struct Renderer {
    inner: Arc<Inner>,
}

struct Inner {
    /// `http://host:port`, without a trailing slash.
    origin: String,
    client: reqwest::Client,
}

impl Renderer {
    /// A renderer that already listens at `origin` (`http://host:port`).
    pub fn at(origin: impl Into<String>) -> anyhow::Result<Self> {
        let client = reqwest::Client::builder()
            // Pass bodies on as they are; the server compresses its responses itself.
            .no_gzip()
            .no_brotli()
            // A redirect is the page's answer, for the browser to follow.
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(2))
            .pool_idle_timeout(IDLE_CONNECTION)
            .build()
            .context("building the page renderer's HTTP client")?;
        Ok(Self {
            inner: Arc::new(Inner {
                origin: origin.into().trim_end_matches('/').to_owned(),
                client,
            }),
        })
    }

    /// Starts the renderer in `web_dir` (`node <web_dir>/index.js`) on a free local port,
    /// pointed at the API on `api`, and restarts it (with backoff) whenever it exits, until
    /// `shutdown` is cancelled. The returned task ends once the renderer has stopped.
    pub fn spawn(
        node: &Path,
        web_dir: &Path,
        api: SocketAddr,
        shutdown: CancellationToken,
    ) -> anyhow::Result<(Self, JoinHandle<()>)> {
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .and_then(|listener| listener.local_addr())
            .context("finding a free port for the page renderer")?
            .port();
        let renderer = Self::at(format!("http://127.0.0.1:{port}"))?;
        let command = RendererCommand {
            node: node.to_owned(),
            entry: web_dir.join("index.js"),
            port,
            api: format!("http://{}", local_address(api)),
        };
        let task = tokio::spawn(supervise(command, shutdown));
        Ok((renderer, task))
    }

    /// Passes a page request on to the renderer and streams its answer back. While the
    /// renderer is starting (or restarting) the request waits for it, up to `STARTUP_WAIT`;
    /// after that, or when the renderer fails, the answer is a 503 page that retries.
    pub async fn render(&self, request: Request) -> Response {
        let (parts, body) = request.into_parts();
        let Ok(body) = axum::body::to_bytes(body, MAX_BODY).await else {
            return StatusCode::PAYLOAD_TOO_LARGE.into_response();
        };
        let path = parts.uri.path_and_query().map_or("/", |p| p.as_str());
        let url = format!("{}{path}", self.inner.origin);
        let headers = forwarded_headers(&parts.headers, parts.uri.authority().map(|a| a.as_str()));

        let deadline = Instant::now() + STARTUP_WAIT;
        let response = loop {
            let sent = self
                .inner
                .client
                .request(parts.method.clone(), &url)
                .headers(headers.clone())
                .body(body.clone())
                .send()
                .await;
            match sent {
                Ok(response) => break response,
                // Nothing reached the renderer, so even a POST is safe to send again.
                Err(error) if error.is_connect() && Instant::now() < deadline => {
                    tokio::time::sleep(RETRY_EVERY).await;
                }
                Err(error) => {
                    tracing::warn!(%error, "the page renderer did not answer");
                    return unavailable();
                }
            }
        };

        let mut builder = Response::builder().status(response.status());
        if let Some(target) = builder.headers_mut() {
            for (name, value) in response.headers() {
                if !hop_by_hop(name) {
                    target.append(name, value.clone());
                }
            }
        }
        builder
            .body(Body::from_stream(response.bytes_stream()))
            .unwrap_or_else(|_| unavailable())
    }
}

/// The request's headers as the renderer gets them: without those of this connection, and
/// with the host and scheme the browser used, from which SvelteKit builds the page's URL.
fn forwarded_headers(incoming: &HeaderMap, authority: Option<&str>) -> HeaderMap {
    let mut headers = HeaderMap::with_capacity(incoming.len() + 2);
    for (name, value) in incoming {
        let skip = hop_by_hop(name)
            || name == header::HOST
            || name == header::CONTENT_LENGTH
            // The renderer's answer is compressed (or not) by this server.
            || name == header::ACCEPT_ENCODING;
        if !skip {
            headers.append(name, value.clone());
        }
    }
    // A proxy in front of Overlord may have set these already; keep its values.
    if !headers.contains_key(X_FORWARDED_HOST) {
        let host = incoming
            .get(header::HOST)
            .cloned()
            .or_else(|| authority.and_then(|a| HeaderValue::from_str(a).ok()));
        if let Some(host) = host {
            headers.insert(X_FORWARDED_HOST, host);
        }
    }
    if !headers.contains_key(X_FORWARDED_PROTO) {
        headers.insert(X_FORWARDED_PROTO, HeaderValue::from_static("http"));
    }
    headers
}

/// The answer while the renderer cannot be reached: a page that tries again shortly.
fn unavailable() -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::RETRY_AFTER, "2"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        concat!(
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">",
            "<meta http-equiv=\"refresh\" content=\"2\"><title>Overlord</title></head>",
            "<body><p>Overlord is starting. This page reloads in a moment.</p></body></html>"
        ),
    )
        .into_response()
}

/// An address the API is reachable at from this machine: the listen address, with a
/// wildcard (`0.0.0.0`, `::`) replaced by the loopback address.
fn local_address(listen: SocketAddr) -> SocketAddr {
    let mut address = listen;
    if address.ip().is_unspecified() {
        address.set_ip(match address {
            SocketAddr::V4(_) => Ipv4Addr::LOCALHOST.into(),
            SocketAddr::V6(_) => Ipv6Addr::LOCALHOST.into(),
        });
    }
    address
}

struct RendererCommand {
    node: PathBuf,
    entry: PathBuf,
    port: u16,
    /// Where the renderer reaches the API (`OVERLORD_API_URL`).
    api: String,
}

impl RendererCommand {
    fn build(&self) -> Command {
        let mut command = Command::new(&self.node);
        command.arg(&self.entry).env_clear();
        for key in INHERITED_ENV {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        command
            .env("NODE_ENV", "production")
            .env("HOST", "127.0.0.1")
            .env("PORT", self.port.to_string())
            // adapter-node builds each page's URL from these (see `forwarded_headers`).
            .env("HOST_HEADER", "x-forwarded-host")
            .env("PROTOCOL_HEADER", "x-forwarded-proto")
            .env("OVERLORD_API_URL", &self.api)
            .stdin(Stdio::null())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .kill_on_drop(true);
        command
    }
}

/// Runs the renderer until `shutdown`, restarting it with backoff whenever it exits.
async fn supervise(command: RendererCommand, shutdown: CancellationToken) {
    let mut backoff = MIN_BACKOFF;
    loop {
        let started = Instant::now();
        match command.build().spawn() {
            Ok(mut child) => {
                tracing::info!(port = command.port, "page renderer started");
                tokio::select! {
                    status = child.wait() => match status {
                        Ok(status) => tracing::error!(%status, "the page renderer exited"),
                        Err(error) => tracing::error!(%error, "lost the page renderer"),
                    },
                    () = shutdown.cancelled() => {
                        let _ = child.kill().await;
                        return;
                    }
                }
            }
            Err(error) => tracing::error!(
                %error,
                node = %command.node.display(),
                "could not start the page renderer; is Node.js installed (OVERLORD_NODE)?"
            ),
        }
        if started.elapsed() >= HEALTHY_AFTER {
            backoff = MIN_BACKOFF;
        }
        let delay = backoff.mul_f64(0.8 + fastrand::f64() * 0.4);
        tracing::info!(?delay, "restarting the page renderer");
        tokio::select! {
            () = tokio::time::sleep(delay) => {}
            () = shutdown.cancelled() => return,
        }
        backoff = (backoff * 2).min(MAX_BACKOFF);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forwards_the_browser_host_and_drops_connection_headers() {
        let mut incoming = HeaderMap::new();
        incoming.insert(header::HOST, HeaderValue::from_static("overlord.lan:8080"));
        incoming.insert(header::CONNECTION, HeaderValue::from_static("keep-alive"));
        incoming.insert(header::ACCEPT_ENCODING, HeaderValue::from_static("br"));
        incoming.insert(
            header::COOKIE,
            HeaderValue::from_static("sidebar_state=true"),
        );
        let headers = forwarded_headers(&incoming, None);
        assert_eq!(headers[X_FORWARDED_HOST], "overlord.lan:8080");
        assert_eq!(headers[X_FORWARDED_PROTO], "http");
        assert_eq!(headers[header::COOKIE], "sidebar_state=true");
        for gone in [header::HOST, header::CONNECTION, header::ACCEPT_ENCODING] {
            assert!(
                !headers.contains_key(&gone),
                "{gone} should not be forwarded"
            );
        }
    }

    #[test]
    fn keeps_what_a_proxy_in_front_forwarded() {
        let mut incoming = HeaderMap::new();
        incoming.insert(header::HOST, HeaderValue::from_static("10.0.0.5:8080"));
        incoming.insert(X_FORWARDED_HOST, HeaderValue::from_static("dash.example"));
        incoming.insert(X_FORWARDED_PROTO, HeaderValue::from_static("https"));
        let headers = forwarded_headers(&incoming, None);
        assert_eq!(headers[X_FORWARDED_HOST], "dash.example");
        assert_eq!(headers[X_FORWARDED_PROTO], "https");
    }

    #[test]
    fn takes_the_host_from_the_uri_without_a_host_header() {
        let headers = forwarded_headers(&HeaderMap::new(), Some("127.0.0.1:8080"));
        assert_eq!(headers[X_FORWARDED_HOST], "127.0.0.1:8080");
    }

    #[test]
    fn reaches_a_wildcard_listen_address_on_loopback() {
        let v4: SocketAddr = "0.0.0.0:8080".parse().unwrap();
        assert_eq!(local_address(v4), "127.0.0.1:8080".parse().unwrap());
        let v6: SocketAddr = "[::]:8080".parse().unwrap();
        assert_eq!(local_address(v6), "[::1]:8080".parse().unwrap());
        let fixed: SocketAddr = "192.168.1.2:9000".parse().unwrap();
        assert_eq!(local_address(fixed), fixed);
    }
}
