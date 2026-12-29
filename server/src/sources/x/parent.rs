//! The posts that posts of X reply to, for the preview of a parent post. A
//! reply stores only whom it is to and the post's link: the card asks when it
//! opens ([`crate::sources::PostResolver`], which [`XPosts`] is for X), and a
//! post that none of the user's feeds hold is asked of X by its id
//! ([`super::XApi::post`]).

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;

use super::{PostOutcome, Tweet, XApi, XPost, post};
use crate::sources::{FeedPost, PostResolver, Posted};

/// The name [`XPosts`] is registered under.
pub const RESOLVER: &str = "x";

/// The most digits of an id of X's: a 64-bit number.
const MAX_ID_DIGITS: usize = 20;

/// Whether `id` can be a post's.
pub(super) fn is_id(id: &str) -> bool {
    (1..=MAX_ID_DIGITS).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
}

/// The id of the post at `url`, a link as a reply gives it
/// (`https://x.com/<handle>/status/<id>`); `None` for any other link.
pub(super) fn status_id(url: &str) -> Option<&str> {
    let (handle, id) = url.strip_prefix("https://x.com/")?.split_once("/status/")?;
    let named = !handle.is_empty()
        && handle
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_');
    (named && is_id(id)).then_some(id)
}

/// `tweet` by itself: what a feed's post shows of it ([`post::post`]), without
/// its extras. The link to what it leaves out (a quoted post, a card) is
/// not in its text either, as in a feed. `None` for one without an id.
pub(super) fn post(tweet: &Tweet) -> Option<FeedPost> {
    if tweet.id.is_empty() {
        return None;
    }
    let XPost {
        author,
        url,
        body,
        translation,
        media,
        poll,
        ..
    } = post::post(tweet);
    Some(FeedPost {
        author,
        published_at: tweet.date,
        body,
        translation,
        media,
        poll,
        url,
    })
}

/// Tells the posts of X that others reply to.
pub struct XPosts {
    api: Arc<dyn XApi>,
}

impl XPosts {
    pub fn new(api: Arc<dyn XApi>) -> Self {
        Self { api }
    }
}

#[async_trait]
impl PostResolver for XPosts {
    fn external_id(&self, url: &str) -> Option<String> {
        status_id(url).map(str::to_owned)
    }

    /// Not one X can translate that no feed has asked it to yet: asking for
    /// the post gives it with its translation.
    fn stands(&self, payload: &Value) -> bool {
        payload.get("untranslated").is_none()
    }

    async fn post(&self, url: &str, translate: bool) -> anyhow::Result<Posted> {
        let Some(id) = status_id(url) else {
            return Ok(Posted::Nothing);
        };
        Ok(match self.api.post(id, translate).await? {
            PostOutcome::Post(post) => Posted::Post(post),
            PostOutcome::Missing => Posted::Nothing,
            PostOutcome::RateLimited { retry_after } => Posted::Busy { retry_after },
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_the_id_of_a_replys_link_alone() {
        for (url, id) in [
            (
                "https://x.com/ada_byte/status/1900000000000000001",
                "1900000000000000001",
            ),
            ("https://x.com/i/status/20", "20"),
        ] {
            assert_eq!(status_id(url), Some(id), "{url}");
        }
        for url in [
            "",
            "20",
            "http://x.com/ada/status/20",
            "https://x.com.example.com/ada/status/20",
            "https://example.com/ada/status/20",
            "https://x.com//status/20",
            "https://x.com/ada/b/status/20",
            "https://x.com/ada/status/",
            "https://x.com/ada/status/20/photo/1",
            "https://x.com/ada/status/20?s=1",
            "https://x.com/ada/status/twenty",
            "https://x.com/ada/status/123456789012345678901",
        ] {
            assert_eq!(status_id(url), None, "{url}");
        }
    }

    #[test]
    fn a_post_is_told_without_its_extras() {
        let tweet: Tweet = serde_json::from_value(json!({
            "id_str": "7",
            "url": "https://x.com/ada/status/7",
            "date": "2026-12-01T10:30:00+00:00",
            "user": {"id_str": "1", "username": "ada", "displayname": "Ada", "blue": true},
            "rawContent": "Which one? https://t.co/q",
            "likeCount": 9,
            "quotedTweetIdStr": "6",
            "links": [{"url": "https://x.com/grace/status/6", "text": "x.com/grace", "tcourl": "https://t.co/q"}],
            "card": {"_type": "poll", "options": [{"label": "A", "votesCount": 3}, {"label": "B", "votesCount": 1}],
                "finished": false}
        }))
        .unwrap();
        let told = serde_json::to_value(post(&tweet).unwrap()).unwrap();
        assert_eq!(told["author"]["handle"], "ada");
        assert_eq!(told["author"]["badges"][0]["label"], "Verified");
        assert_eq!(told["published_at"], "2026-12-01T10:30:00Z");
        assert_eq!(told["body"], "Which one?");
        assert_eq!(told["poll"]["options"][0]["votes"], 3);
        assert_eq!(told["url"], "https://x.com/ada/status/7");
        for extra in ["quote", "metrics", "reply", "stock"] {
            assert_eq!(told.get(extra), None, "{extra}");
        }

        assert_eq!(post(&Tweet::default()), None);
    }
}
