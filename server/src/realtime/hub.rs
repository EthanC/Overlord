//! In-process fan-out of feed and dashboard events to WebSocket connections.
//!
//! One broadcast channel per feed; messages are serialized once and shared by
//! every subscriber. The hub also remembers each feed's latest status so new
//! subscribers receive it immediately. Dashboards have channels of their own,
//! which carry `dashboard_changed` whenever a dashboard or its widgets are
//! saved, so every open copy of it reloads.
//!
//! The hub also counts each feed's subscriptions, its watchers: a feed nobody
//! watches is not polled (see `sources::supervisor`).

use std::{
    collections::HashMap,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll},
};

use axum::extract::ws::Utf8Bytes;
use chrono::{DateTime, Utc};
use futures::Stream;
use tokio::sync::{broadcast, watch};
use tokio_stream::wrappers::{BroadcastStream, errors::BroadcastStreamRecvError};
use uuid::Uuid;

use super::protocol::ServerMessage;
use crate::{
    models::{FeedItem, FeedState, FeedStatus},
    sources::list::FeedList,
};

/// Per-feed buffer. Subscribers that fall further behind get a `resync`.
const CHANNEL_CAPACITY: usize = 256;
/// Per-dashboard buffer. Every message means "reload", so a subscriber that
/// falls behind loses nothing: it is sent one `dashboard_changed` instead.
const DASHBOARD_CHANNEL_CAPACITY: usize = 16;

#[derive(Clone, Default)]
pub struct Hub {
    feeds: Arc<Mutex<HashMap<Uuid, Channel>>>,
    dashboards: Arc<Mutex<HashMap<Uuid, broadcast::Sender<Utf8Bytes>>>>,
}

struct Channel {
    tx: broadcast::Sender<Utf8Bytes>,
    status: FeedStatus,
    /// How many [`FeedSubscription`]s the feed has.
    watchers: watch::Sender<usize>,
}

impl Channel {
    fn new() -> Self {
        Self {
            tx: broadcast::channel(CHANNEL_CAPACITY).0,
            status: FeedStatus::new(FeedState::Idle, None),
            watchers: watch::Sender::new(0),
        }
    }

    /// Takes the feed's status and sends it to its subscribers.
    fn set_status(&mut self, feed_id: Uuid, status: FeedStatus) {
        self.status = status;
        if self.tx.receiver_count() > 0 {
            let status = self.status.clone();
            let _ = self
                .tx
                .send(ServerMessage::Status { feed_id, status }.encode());
        }
    }
}

/// A feed's events, as a stream: each is a frame to send as it is, and an
/// error means the subscriber fell behind and missed some. The stream ends
/// when the hub forgets the feed.
///
/// Until it is dropped it counts as a watcher of the feed, whose source runs
/// only while it has one. Dropping is all it takes to stop watching, so a
/// connection that ends in any way stops watching every feed it had.
pub struct FeedSubscription {
    events: BroadcastStream<Utf8Bytes>,
    watchers: watch::Sender<usize>,
}

impl FeedSubscription {
    fn new(channel: &Channel) -> Self {
        channel.watchers.send_modify(|count| *count += 1);
        Self {
            events: BroadcastStream::new(channel.tx.subscribe()),
            watchers: channel.watchers.clone(),
        }
    }
}

impl Stream for FeedSubscription {
    type Item = Result<Utf8Bytes, BroadcastStreamRecvError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.events).poll_next(cx)
    }
}

impl Drop for FeedSubscription {
    fn drop(&mut self) {
        self.watchers.send_modify(|count| *count -= 1);
    }
}

impl Hub {
    pub fn new() -> Self {
        Self::default()
    }

    /// Subscribes to a feed's events, returning them and the current status.
    pub fn subscribe(&self, feed_id: Uuid) -> (FeedSubscription, FeedStatus) {
        let mut feeds = self.feeds.lock().unwrap();
        let channel = feeds.entry(feed_id).or_insert_with(Channel::new);
        (FeedSubscription::new(channel), channel.status.clone())
    }

    /// How many subscriptions the feed has, now and as it changes.
    pub fn watchers(&self, feed_id: Uuid) -> watch::Receiver<usize> {
        let mut feeds = self.feeds.lock().unwrap();
        let channel = feeds.entry(feed_id).or_insert_with(Channel::new);
        channel.watchers.subscribe()
    }

    pub fn status(&self, feed_id: Uuid) -> FeedStatus {
        self.feeds
            .lock()
            .unwrap()
            .get(&feed_id)
            .map(|c| c.status.clone())
            .unwrap_or_else(|| FeedStatus::new(FeedState::Idle, None))
    }

    /// Broadcasts new or changed items (newest first) to the feed's subscribers.
    pub fn publish_items(&self, feed_id: Uuid, items: Vec<FeedItem>) {
        if items.is_empty() {
            return;
        }
        if let Some(tx) = self.listened(feed_id) {
            let _ = tx.send(ServerMessage::Items { feed_id, items }.encode());
        }
    }

    /// Broadcasts the feed's new list to its subscribers.
    pub fn publish_list(&self, feed_id: Uuid, list: FeedList) {
        if let Some(tx) = self.listened(feed_id) {
            let _ = tx.send(ServerMessage::List { feed_id, list }.encode());
        }
    }

    /// Tells the feed's subscribers to load its newest items again: they
    /// changed by more than is pushed as arrivals.
    pub fn resync(&self, feed_id: Uuid) {
        if let Some(tx) = self.listened(feed_id) {
            let _ = tx.send(ServerMessage::Resync { feed_id }.encode());
        }
    }

    /// The feed's channel, if anyone is subscribed to it. The caller encodes
    /// and sends its message once the lock on the feeds is released, so that
    /// writing out a batch of items holds up no other feed.
    fn listened(&self, feed_id: Uuid) -> Option<broadcast::Sender<Utf8Bytes>> {
        let feeds = self.feeds.lock().unwrap();
        feeds
            .get(&feed_id)
            .filter(|channel| channel.tx.receiver_count() > 0)
            .map(|channel| channel.tx.clone())
    }

    /// Records the feed's status and broadcasts it if it changed. One that
    /// only moves `due_at` keeps the `updated_at` of the state it goes on with.
    pub fn set_status(&self, feed_id: Uuid, mut status: FeedStatus) {
        let mut feeds = self.feeds.lock().unwrap();
        let channel = feeds.entry(feed_id).or_insert_with(Channel::new);
        let current = &channel.status;
        if current.state == status.state && current.message == status.message {
            if current.due_at == status.due_at {
                return;
            }
            status.updated_at = current.updated_at;
        }
        channel.set_status(feed_id, status);
    }

    /// Records when a healthy feed refreshes next, and broadcasts it. A feed
    /// in any other state keeps its status: what it waits for is not this.
    pub fn set_next_refresh(&self, feed_id: Uuid, at: Option<DateTime<Utc>>) {
        let mut feeds = self.feeds.lock().unwrap();
        if let Some(channel) = feeds.get_mut(&feed_id)
            && channel.status.state == FeedState::Ok
            && channel.status.due_at != at
        {
            let status = channel.status.clone().due_at(at);
            channel.set_status(feed_id, status);
        }
    }

    /// Subscribes to a dashboard's `dashboard_changed` messages.
    pub fn subscribe_dashboard(&self, dashboard_id: Uuid) -> broadcast::Receiver<Utf8Bytes> {
        self.dashboards
            .lock()
            .unwrap()
            .entry(dashboard_id)
            .or_insert_with(|| broadcast::channel(DASHBOARD_CHANNEL_CAPACITY).0)
            .subscribe()
    }

    /// Tells the dashboard's subscribers that it or its widgets changed. `origin`
    /// is the client that made the change (`ClientId`), which already has it.
    pub fn dashboard_changed(&self, dashboard_id: Uuid, origin: Option<String>) {
        let mut dashboards = self.dashboards.lock().unwrap();
        let Some(tx) = dashboards.get(&dashboard_id) else {
            return;
        };
        if tx.receiver_count() == 0 {
            // Nobody has it open any more.
            dashboards.remove(&dashboard_id);
            return;
        }
        let _ = tx.send(
            ServerMessage::DashboardChanged {
                dashboard_id,
                origin,
            }
            .encode(),
        );
    }

    /// Forgets a feed. Its subscribers' streams end.
    pub fn remove(&self, feed_id: Uuid) {
        self.feeds.lock().unwrap().remove(&feed_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subscriptions_are_counted_as_watchers() {
        let hub = Hub::new();
        let feed = Uuid::now_v7();
        let watchers = hub.watchers(feed);
        assert_eq!(*watchers.borrow(), 0);

        let (first, _) = hub.subscribe(feed);
        let (second, _) = hub.subscribe(feed);
        assert_eq!(*watchers.borrow(), 2);
        drop(first);
        assert_eq!(*watchers.borrow(), 1);

        // Another feed's subscriptions are its own.
        let (_other, _) = hub.subscribe(Uuid::now_v7());
        assert_eq!(*watchers.borrow(), 1);

        drop(second);
        assert_eq!(*watchers.borrow(), 0);
    }

    #[test]
    fn replacing_a_subscription_never_leaves_the_feed_unwatched() {
        let hub = Hub::new();
        let feed = Uuid::now_v7();
        let watchers = hub.watchers(feed);
        let mut held = hub.subscribe(feed).0;

        // As a connection does on subscribing again: the new one is taken
        // before the old one goes.
        let mut lowest = usize::MAX;
        for _ in 0..3 {
            let (next, _) = hub.subscribe(feed);
            lowest = lowest.min(*watchers.borrow());
            held = next;
            lowest = lowest.min(*watchers.borrow());
        }
        assert_eq!(lowest, 1);
        drop(held);
        assert_eq!(*watchers.borrow(), 0);
    }

    #[test]
    fn a_forgotten_feed_starts_over_unwatched() {
        let hub = Hub::new();
        let feed = Uuid::now_v7();
        let (stale, _) = hub.subscribe(feed);
        hub.remove(feed);
        assert_eq!(*hub.watchers(feed).borrow(), 0);
        // The subscription the old channel had counts for nothing now.
        drop(stale);
        assert_eq!(*hub.watchers(feed).borrow(), 0);
    }
}
