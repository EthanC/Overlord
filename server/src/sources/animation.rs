//! The animation a count in a post's metrics row plays, such as the one X
//! gives the likes of a campaign's posts in place of its usual heart. A source
//! puts one in a field of its payload and its renderer hands it to the count it
//! is for (`feedAnimation` in `web/src/lib/sources/kit/metric-animation.ts`).
//! The web app plays it over the count's icon, in the source's own colours,
//! when the post is first seen, when the count changes and when the pointer
//! rests on it (`web/src/lib/sources/kit/MetricAnimation.svelte`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A Lottie animation: a Bodymovin JSON file, drawn centred on the icon at
/// about two and a quarter times its size, so its last frame should be a
/// picture as large as the icon in the middle of that. The web app plays none
/// that is longer than 5 seconds, larger than 1 MB, or needs pictures or fonts
/// from elsewhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedAnimation {
    /// `http(s)`, from a host that answers CORS, or a path on the server.
    pub url: String,
    /// When it stops playing, in stored items too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub until: Option<DateTime<Utc>>,
}

impl FeedAnimation {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            until: None,
        }
    }

    /// Plays it no longer than until `at`.
    pub fn until(mut self, at: DateTime<Utc>) -> Self {
        self.until = Some(at);
        self
    }
}
