//! WebSocket protocol (`GET /api/v1/ws`). All frames are JSON text frames with
//! a `type` discriminator.
//!
//! Flow: the client sends `subscribe` with feed ids; for each feed the server
//! answers `subscribed` (with the current status) once live delivery is set up,
//! and the client then (re)loads the newest items over REST. Afterwards the
//! server pushes `items` (new or changed items) and `status` frames. `resync`
//! means the client fell behind and must reload the feed head over REST. A
//! list source's feed gets `list` frames instead of `items`: the whole list,
//! each replacing the one before (`GET /feeds/{id}/list` loads it).
//!
//! Dashboards follow the same pattern: `subscribe_dashboard` is answered with
//! `dashboard_subscribed`, after which the client loads the dashboard over
//! REST. Every saved change to the dashboard or its widgets is then announced
//! with `dashboard_changed`, and the client reloads it (unless it made the
//! change itself: `origin` is the `X-Overlord-Client` header of the request).

use axum::extract::ws::Utf8Bytes;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use crate::{
    models::{FeedItem, FeedStatus},
    sources::list::FeedList,
};

/// Bumped on incompatible protocol changes.
pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, Deserialize, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum ClientMessage {
    Subscribe { feeds: Vec<Uuid> },
    Unsubscribe { feeds: Vec<Uuid> },
    SubscribeDashboard { dashboard_id: Uuid },
    UnsubscribeDashboard { dashboard_id: Uuid },
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum ServerMessage {
    /// First frame of every connection.
    Hello {
        protocol: u32,
    },
    /// Live delivery for the feed is active; load the feed head now.
    Subscribed {
        feed_id: Uuid,
        status: FeedStatus,
    },
    /// New or updated items, newest first. Merge by `id`.
    Items {
        feed_id: Uuid,
        items: Vec<FeedItem>,
    },
    /// The feed's list changed (list sources only): replace it whole.
    List {
        feed_id: Uuid,
        list: FeedList,
    },
    Status {
        feed_id: Uuid,
        status: FeedStatus,
    },
    /// Messages were dropped for this feed; reload the head over REST.
    Resync {
        feed_id: Uuid,
    },
    Error {
        message: String,
        feed_id: Option<Uuid>,
    },
    /// Changes to the dashboard are announced from now on; load it now.
    DashboardSubscribed {
        dashboard_id: Uuid,
    },
    /// The dashboard or its widgets were saved; reload it. `origin` is the
    /// client that saved them (its `X-Overlord-Client` header), if it said.
    DashboardChanged {
        dashboard_id: Uuid,
        origin: Option<String>,
    },
}

impl ServerMessage {
    pub fn encode(&self) -> Utf8Bytes {
        serde_json::to_string(self)
            .expect("ServerMessage serializes")
            .into()
    }
}
