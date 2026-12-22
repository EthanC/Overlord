//! `GET /api/v1/ws`: realtime feed and dashboard updates. See `realtime::protocol`.

use std::{collections::HashSet, time::Duration};

use axum::{
    extract::{
        State, WebSocketUpgrade,
        ws::{CloseFrame, Message, Utf8Bytes, WebSocket},
    },
    http::{HeaderMap, header},
    response::Response,
};
use futures::{SinkExt, StreamExt, stream::SplitSink};
use tokio_stream::{
    StreamMap,
    wrappers::{BroadcastStream, errors::BroadcastStreamRecvError},
};
use uuid::Uuid;

use crate::{
    auth::CurrentUser,
    db,
    error::{AppError, AppResult},
    realtime::{
        FeedSubscription,
        protocol::{ClientMessage, PROTOCOL_VERSION, ServerMessage},
    },
    state::AppState,
};

const HEARTBEAT: Duration = Duration::from_secs(25);
/// How long a frame may take to go out. A client that stopped reading (a
/// laptop put to sleep, a phone out of range) fills its connection's buffers,
/// and a send would then wait until the system gives the connection up, many
/// minutes later, with the heartbeat unable to run meanwhile.
const SEND_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_SUBSCRIPTIONS: usize = 512;
const MAX_DASHBOARD_SUBSCRIPTIONS: usize = 16;
const MAX_MESSAGE_BYTES: usize = 64 * 1024;

pub async fn handler(
    State(state): State<AppState>,
    user: CurrentUser,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> AppResult<Response> {
    check_origin(&headers, &state.config.allowed_origins)?;
    Ok(ws
        .max_message_size(MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| connection(socket, state, user)))
}

/// Rejects cross-site WebSocket connections: browsers send `Origin`, which must
/// match the request's host (or an explicitly allowed origin). The host itself
/// was checked against the allowed host names by `api::host::guard`, so a
/// DNS-rebound name cannot match. Non-browser clients without an `Origin`
/// header are allowed.
fn check_origin(headers: &HeaderMap, allowed: &[String]) -> AppResult<()> {
    let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        return Ok(());
    };
    let origin = origin.trim_end_matches('/').to_ascii_lowercase();
    if allowed.contains(&origin) {
        return Ok(());
    }
    let origin_host = origin
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(&origin);
    let host_matches = |name: header::HeaderName| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|h| {
                h.split(',')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .eq_ignore_ascii_case(origin_host)
            })
    };
    if host_matches(header::HOST)
        || host_matches(header::HeaderName::from_static("x-forwarded-host"))
    {
        Ok(())
    } else {
        Err(AppError::Forbidden(
            "WebSocket origin not allowed; set OVERLORD_ALLOWED_ORIGINS if Overlord is behind a proxy".into(),
        ))
    }
}

type Sink = SplitSink<WebSocket, Message>;

/// A connection's streams, by feed or dashboard id. A feed is watched, and
/// so polled, for as long as some connection holds a stream of it here.
#[derive(Default)]
struct Subscriptions {
    feeds: StreamMap<Uuid, FeedSubscription>,
    dashboards: StreamMap<Uuid, BroadcastStream<Utf8Bytes>>,
}

async fn connection(socket: WebSocket, state: AppState, user: CurrentUser) {
    let (mut sink, mut stream) = socket.split();
    let mut subscriptions = Subscriptions::default();
    let mut heartbeat =
        tokio::time::interval_at(tokio::time::Instant::now() + HEARTBEAT, HEARTBEAT);
    let mut awaiting_pong = false;

    if send(
        &mut sink,
        &ServerMessage::Hello {
            protocol: PROTOCOL_VERSION,
        },
    )
    .await
    .is_err()
    {
        return;
    }

    loop {
        tokio::select! {
            _ = state.shutdown.cancelled() => {
                let frame = CloseFrame { code: 1001, reason: "server shutting down".into() };
                let _ = deliver(&mut sink, Message::Close(Some(frame))).await;
                break;
            }
            incoming = stream.next() => {
                awaiting_pong = false;
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        if handle_client_message(&state, user, &text, &mut subscriptions, &mut sink).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                    Some(Ok(_)) => {}
                }
            }
            Some((feed_id, event)) = subscriptions.feeds.next() => {
                let out = match event {
                    Ok(text) => Message::Text(text),
                    Err(BroadcastStreamRecvError::Lagged(_)) => {
                        Message::Text(ServerMessage::Resync { feed_id }.encode())
                    }
                };
                if deliver(&mut sink, out).await.is_err() {
                    break;
                }
            }
            Some((dashboard_id, event)) = subscriptions.dashboards.next() => {
                let out = match event {
                    Ok(text) => text,
                    // Every message means "reload", so one stands for those dropped.
                    Err(BroadcastStreamRecvError::Lagged(_)) => {
                        ServerMessage::DashboardChanged { dashboard_id, origin: None }.encode()
                    }
                };
                if deliver(&mut sink, Message::Text(out)).await.is_err() {
                    break;
                }
            }
            _ = heartbeat.tick() => {
                if awaiting_pong {
                    tracing::debug!("websocket heartbeat timed out");
                    break;
                }
                awaiting_pong = true;
                if deliver(&mut sink, Message::Ping(Default::default())).await.is_err() {
                    break;
                }
            }
        }
    }
}

/// Sends a frame, giving up after [`SEND_TIMEOUT`]. `Err` means the
/// connection is broken (or as good as).
async fn deliver(sink: &mut Sink, frame: Message) -> Result<(), axum::Error> {
    within(sink.send(frame)).await
}

async fn within(sending: impl Future<Output = Result<(), axum::Error>>) -> Result<(), axum::Error> {
    tokio::time::timeout(SEND_TIMEOUT, sending)
        .await
        .unwrap_or_else(|elapsed| Err(axum::Error::new(elapsed)))
}

async fn send(sink: &mut Sink, message: &ServerMessage) -> Result<(), axum::Error> {
    deliver(sink, Message::Text(message.encode())).await
}

/// Handles one client frame. `Err` means the connection is broken.
async fn handle_client_message(
    state: &AppState,
    user: CurrentUser,
    text: &str,
    subscriptions: &mut Subscriptions,
    sink: &mut Sink,
) -> Result<(), axum::Error> {
    let message = match serde_json::from_str::<ClientMessage>(text) {
        Ok(message) => message,
        Err(err) => {
            let message = format!("invalid message: {err}");
            return send(
                sink,
                &ServerMessage::Error {
                    message,
                    feed_id: None,
                },
            )
            .await;
        }
    };

    match message {
        ClientMessage::Subscribe { feeds } => {
            let requested: Vec<Uuid> = feeds
                .into_iter()
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
            let owned: HashSet<Uuid> =
                match db::feeds::owned_ids(&state.db, user.id, &requested).await {
                    Ok(ids) => ids.into_iter().collect(),
                    Err(err) => {
                        tracing::error!(%err, "subscribe lookup failed");
                        let message = "subscription failed".to_owned();
                        return send(
                            sink,
                            &ServerMessage::Error {
                                message,
                                feed_id: None,
                            },
                        )
                        .await;
                    }
                };
            // The replies are queued and written out together: a dashboard
            // subscribes to all its feeds at once, and a write per reply
            // would send each in a packet (and a system call) of its own.
            let mut replies = Vec::with_capacity(requested.len());
            for feed_id in requested {
                if !owned.contains(&feed_id) {
                    replies.push(ServerMessage::Error {
                        message: "feed not found".to_owned(),
                        feed_id: Some(feed_id),
                    });
                    continue;
                }
                if !subscriptions.feeds.contains_key(&feed_id)
                    && subscriptions.feeds.len() >= MAX_SUBSCRIPTIONS
                {
                    replies.push(ServerMessage::Error {
                        message: "too many subscriptions".to_owned(),
                        feed_id: Some(feed_id),
                    });
                    continue;
                }
                // Re-subscribing replaces the stream, so the reply's status is
                // current. The new one is taken before the old one goes, so the
                // feed stays watched throughout.
                let (events, status) = state.hub.subscribe(feed_id);
                subscriptions.feeds.insert(feed_id, events);
                replies.push(ServerMessage::Subscribed { feed_id, status });
            }
            within(async {
                for reply in &replies {
                    sink.feed(Message::Text(reply.encode())).await?;
                }
                sink.flush().await
            })
            .await?;
        }
        ClientMessage::Unsubscribe { feeds } => {
            for feed_id in feeds {
                subscriptions.feeds.remove(&feed_id);
            }
        }
        ClientMessage::SubscribeDashboard { dashboard_id } => {
            let error = match db::dashboards::get(&state.db, user.id, dashboard_id).await {
                Ok(Some(_)) => None,
                Ok(None) => Some("dashboard not found"),
                Err(err) => {
                    tracing::error!(%err, "dashboard subscribe lookup failed");
                    Some("subscription failed")
                }
            };
            let error = error.or_else(|| {
                (!subscriptions.dashboards.contains_key(&dashboard_id)
                    && subscriptions.dashboards.len() >= MAX_DASHBOARD_SUBSCRIPTIONS)
                    .then_some("too many dashboard subscriptions")
            });
            if let Some(message) = error {
                let message = message.to_owned();
                return send(
                    sink,
                    &ServerMessage::Error {
                        message,
                        feed_id: None,
                    },
                )
                .await;
            }
            // Re-subscribing replaces the stream; the client reloads either way.
            let rx = state.hub.subscribe_dashboard(dashboard_id);
            subscriptions
                .dashboards
                .insert(dashboard_id, BroadcastStream::new(rx));
            send(sink, &ServerMessage::DashboardSubscribed { dashboard_id }).await?;
        }
        ClientMessage::UnsubscribeDashboard { dashboard_id } => {
            subscriptions.dashboards.remove(&dashboard_id);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn headers(origin: Option<&str>, host: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(header::HOST, HeaderValue::from_str(host).unwrap());
        if let Some(o) = origin {
            h.insert(header::ORIGIN, HeaderValue::from_str(o).unwrap());
        }
        h
    }

    #[test]
    fn origin_rules() {
        assert!(check_origin(&headers(None, "localhost:8080"), &[]).is_ok());
        assert!(
            check_origin(
                &headers(Some("http://localhost:8080"), "localhost:8080"),
                &[]
            )
            .is_ok()
        );
        assert!(
            check_origin(
                &headers(Some("https://evil.example"), "localhost:8080"),
                &[]
            )
            .is_err()
        );
        let allowed = vec!["https://overlord.example".to_owned()];
        assert!(
            check_origin(
                &headers(Some("https://overlord.example"), "backend:8080"),
                &allowed
            )
            .is_ok()
        );
    }
}
