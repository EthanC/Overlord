//! Parent posts: the post an item replies to, shown in a card when the reader
//! rests the pointer on the "Replying to" above it
//! (`web/src/lib/sources/kit/PostPreview.svelte`).
//!
//! An item stores no more of its parent than whom it is by and its link
//! ([`FeedReply`](super::FeedReply)): most are never looked at, and a poll's
//! votes go stale. A source that can tell the post registers a
//! [`PostResolver`] (`SourceRegistry::register_posts`), and the source's web
//! half names it (`posts` in `web/src/lib/sources/<id>/index.ts`); the card
//! asks `GET /api/v1/posts/<resolver>?url=<the reply's link>`
//! (`api/posts.rs`) as it opens. The post is often one of the user's stored
//! items, which costs nothing to read; only for another is upstream asked.

use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{FeedMedia, FeedPoll, FeedText, FeedTranslation, FeedUser, NewItem};

/// Longest link a [`PostResolver`] is asked about, in bytes.
pub const MAX_POST_URL: usize = 512;

/// A post by itself: the answer of `GET /posts/{resolver}`. Its fields are
/// named as in the payloads of the sources whose items are posts, so a stored
/// payload reads as one ([`FeedPost::stored`]); what else a payload holds (its
/// counts, a quoted post) is not part of it. Text is never HTML.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedPost {
    /// Who wrote it: name, handle, avatar (the original), badges and the link
    /// to their profile.
    pub author: FeedUser,
    /// When it was published; shown as its age.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub published_at: Option<DateTime<Utc>>,
    /// Its text, plain or formatted. Absent on a media-only post.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub body: Option<FeedText>,
    /// The text in another language, as the upstream translated it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub translation: Option<FeedTranslation>,
    /// Its pictures and videos, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<FeedMedia>>")]
    pub media: Vec<FeedMedia>,
    /// The results of the poll it asks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub poll: Option<FeedPoll>,
    /// Link to its page (`http(s)`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
}

impl FeedPost {
    /// The post of a stored `item`, or `None` when its payload is of none.
    pub fn stored(item: NewItem) -> Option<Self> {
        let post: Self = serde_json::from_value(item.payload).ok()?;
        Some(Self {
            published_at: Some(item.published_at),
            ..post
        })
    }
}

/// Tells the posts that a source's items reply to.
#[async_trait]
pub trait PostResolver: Send + Sync + 'static {
    /// The `external_id` the source's feeds store the post at `url` under;
    /// `None` when `url` is not the link of a post this resolver tells of.
    /// `url` comes from a request, so it may be anything: it is read, and
    /// never requested.
    fn external_id(&self, url: &str) -> Option<String>;

    /// Whether a stored item with this `payload` tells the post, with its
    /// translation, as well as upstream would. Asked where one is wanted. Where it does not, [`Self::post`] is asked, and the
    /// stored one is told only if that tells none.
    fn stands(&self, _payload: &Value) -> bool {
        true
    }

    /// The post at `url`, for which [`Self::external_id`] gave an id, as it
    /// is now or was not long ago. Fails when upstream cannot be asked at all.
    /// With `translate`, its text's translation is wanted too: without, one
    /// that takes asking for is not.
    async fn post(&self, url: &str, translate: bool) -> anyhow::Result<Posted>;
}

/// What a [`PostResolver`] found.
#[derive(Debug, Clone, PartialEq)]
pub enum Posted {
    Post(Box<FeedPost>),
    /// Upstream shows no post there: deleted, private, or never one.
    Nothing,
    /// Upstream's rate limit holds, for about `retry_after` if known.
    Busy {
        retry_after: Option<Duration>,
    },
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use serde_json::json;

    use super::*;

    #[test]
    fn a_stored_payload_reads_as_a_post_without_its_extras() {
        let at = Utc.with_ymd_and_hms(2026, 12, 1, 12, 0, 0).unwrap();
        let stored = |payload| {
            FeedPost::stored(NewItem {
                external_id: "1".into(),
                published_at: at,
                payload,
            })
        };
        let post = stored(json!({
            "author": {"name": "Ada Byte", "handle": "adabyte", "avatar_hue": 12,
                "badges": [{"label": "Verified", "icon": "check", "tone": "info"}]},
            "url": "https://example.com/@adabyte/posts/1",
            "body": "Which one?",
            "media": [{"type": "image", "url": "https://example.com/a.png"}],
            "poll": {"options": [{"label": "A", "votes": 3}]},
            "quote": {"text": "Not this."},
            "metrics": {"likes": 7}
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_value(&post).unwrap(),
            json!({
                "author": {"name": "Ada Byte", "handle": "adabyte", "avatar_hue": 12,
                    "badges": [{"label": "Verified", "icon": "check", "tone": "info"}]},
                "published_at": "2026-12-01T12:00:00Z",
                "url": "https://example.com/@adabyte/posts/1",
                "body": "Which one?",
                "media": [{"type": "image", "url": "https://example.com/a.png"}],
                "poll": {"options": [{"label": "A", "votes": 3}]}
            })
        );

        // An item that is no post, or whose post cannot be read, is none.
        assert_eq!(stored(json!({"title": "A story"})), None);
        assert_eq!(stored(json!("text")), None);
    }
}
