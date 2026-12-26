//! Profile previews: what a person named in an item (its author, someone its
//! text mentions) says of themselves, shown in a card when the reader rests
//! the pointer on their name (`web/src/lib/sources/kit/ProfilePreview.svelte`).
//!
//! A bio and a follower count go stale, and nobody opens the card of most of
//! the people a feed names, so a stored item holds none of this. A source
//! that can tell it registers a [`ProfileResolver`]
//! (`SourceRegistry::register_profiles`), and the source's web half names it
//! (`profiles` in `web/src/lib/sources/<id>/index.ts`); the card asks
//! `GET /api/v1/profiles/<resolver>/<handle>` (`api/profiles.rs`) as it
//! opens. So nothing is asked upstream for a name nobody rests on.

use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{FeedImage, FeedText, FeedUser};

/// Longest handle a [`ProfileResolver`] is asked about, in characters. Keep
/// in step with `MAX_HANDLE` in `web/src/lib/sources/kit/profile.ts`.
pub const MAX_HANDLE: usize = 64;

/// `handle` when it can be one: ASCII letters, digits, `_`, `.` and `-`,
/// starting with none of the last two, [`MAX_HANDLE`] characters at most.
/// What a [`ProfileResolver`] is asked about comes from a request's path, so
/// this is checked before anything is asked upstream.
pub fn profile_handle(handle: &str) -> Option<&str> {
    let bytes = handle.as_bytes();
    let word = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_';
    let starts = bytes.first().is_some_and(word);
    let plain = bytes.iter().all(|b| word(b) || matches!(b, b'.' | b'-'));
    (starts && plain && bytes.len() <= MAX_HANDLE).then_some(handle)
}

/// Someone's profile: the answer of `GET /profiles/{resolver}/{handle}`. Each
/// part is left out when upstream did not tell it. Text is never HTML.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedProfile {
    /// Who it is: name, handle, avatar (the original), badges and the link to
    /// the profile's page.
    pub user: FeedUser,
    /// The wide picture across the top of the profile: the original.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub banner: Option<FeedImage>,
    /// What the person says of themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bio: Option<FeedText>,
    /// Where they say they are, in their words; shown on one line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub location: Option<FeedText>,
    /// When the account was made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub joined_at: Option<DateTime<Utc>>,
    /// How many accounts they follow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub following: Option<u64>,
    /// How many accounts follow them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub followers: Option<u64>,
    /// Link to the page that lists the accounts they follow (`http(s)`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub following_url: Option<String>,
    /// Link to the page that lists the accounts that follow them (`http(s)`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub followers_url: Option<String>,
}

impl FeedProfile {
    pub fn new(user: FeedUser) -> Self {
        Self {
            user,
            banner: None,
            bio: None,
            location: None,
            joined_at: None,
            following: None,
            followers: None,
            following_url: None,
            followers_url: None,
        }
    }

    pub fn banner(mut self, banner: FeedImage) -> Self {
        self.banner = Some(banner);
        self
    }

    pub fn bio(mut self, bio: impl Into<FeedText>) -> Self {
        self.bio = Some(bio.into());
        self
    }

    pub fn location(mut self, location: impl Into<FeedText>) -> Self {
        self.location = Some(location.into());
        self
    }

    pub fn joined_at(mut self, at: DateTime<Utc>) -> Self {
        self.joined_at = Some(at);
        self
    }

    pub fn following(mut self, count: u64) -> Self {
        self.following = Some(count);
        self
    }

    pub fn followers(mut self, count: u64) -> Self {
        self.followers = Some(count);
        self
    }

    pub fn following_url(mut self, url: impl Into<String>) -> Self {
        self.following_url = Some(url.into());
        self
    }

    pub fn followers_url(mut self, url: impl Into<String>) -> Self {
        self.followers_url = Some(url.into());
        self
    }
}

/// Tells who the people are that a source's items name.
#[async_trait]
pub trait ProfileResolver: Send + Sync + 'static {
    /// The profile of the account with `handle` (without its `@`), as it is
    /// now or was not long ago. `handle` comes from a request's path: it is
    /// plain ([`profile_handle`]), and otherwise anything. Fails when
    /// upstream cannot be asked at all.
    async fn profile(&self, handle: &str) -> anyhow::Result<Profiled>;
}

/// What a [`ProfileResolver`] found.
#[derive(Debug, Clone, PartialEq)]
pub enum Profiled {
    Profile(Box<FeedProfile>),
    /// Upstream shows no account by that handle.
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
    fn serializes_only_what_is_set() {
        let profile = FeedProfile::new(FeedUser::new("Ada Byte").handle("adabyte"));
        let bare = json!({"user": {"name": "Ada Byte", "handle": "adabyte"}});
        assert_eq!(serde_json::to_value(&profile).unwrap(), bare);
        assert_eq!(
            serde_json::from_value::<FeedProfile>(bare).unwrap(),
            profile
        );

        let profile = profile
            .banner(FeedImage::new("https://example.com/banner.png").size(1500, 500))
            .bio("Counts things.")
            .location("London")
            .joined_at(Utc.with_ymd_and_hms(2015, 12, 10, 8, 0, 0).unwrap())
            .following(12)
            .followers(3_400_000);
        assert_eq!(
            serde_json::to_value(&profile).unwrap(),
            json!({
                "user": {"name": "Ada Byte", "handle": "adabyte"},
                "banner": {"url": "https://example.com/banner.png", "width": 1500, "height": 500},
                "bio": "Counts things.",
                "location": "London",
                "joined_at": "2015-12-10T08:00:00Z",
                "following": 12,
                "followers": 3_400_000
            })
        );
    }

    #[test]
    fn a_handle_is_plain_and_short() {
        for handle in ["ada", "ada_b", "_ada", "Ada.Byte", "ada-b", "42"] {
            assert_eq!(profile_handle(handle), Some(handle));
        }
        assert!(profile_handle(&"a".repeat(MAX_HANDLE)).is_some());
        assert!(profile_handle(&"a".repeat(MAX_HANDLE + 1)).is_none());
        for none in [
            "", "@ada", ".ada", "-ada", "a/b", "a b", "..", "ådå", "a%2Fb",
        ] {
            assert_eq!(profile_handle(none), None, "{none:?}");
        }
    }
}
