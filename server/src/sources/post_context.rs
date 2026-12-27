//! Context lines above items. A source whose item answers other posts puts it
//! in its payload as `reply: Option<FeedReply>`, and one whose item was
//! reposted (shared, boosted) as `repost: Option<FeedRepost>`. The web app
//! shows each as one line above the item ("Replying to @ada and 2 others",
//! "Reposted by @grace"), with the avatars of the people named
//! (`web/src/lib/sources/kit/PostContext.svelte`), and `GenericItem` does so
//! for any payload with such fields. A reply to the item before it in the
//! feed, by the same author, is a thread, which a feed of posts shows as one
//! post ([`FeedReply::url`]).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::FeedBadge;

/// What an item replies to: the people it answers and, if known, the parent post.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedReply {
    /// The people replied to, the author of the parent post first. The first is
    /// named; the rest are counted ("and 2 others"). A reply without anyone is
    /// not shown.
    pub to: Vec<FeedUser>,
    /// Link to the parent post (`http(s)`); the line opens it in a new tab.
    /// Give it exactly as the parent's own payload has it in `url`: a feed
    /// takes a thread by it (`web/src/lib/sources/kit/thread.ts`), showing an
    /// item as going on the one before it when it is by the same author and
    /// this link is that item's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
}

/// Who reposted an item into the feed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedRepost {
    /// The people who reposted it, the one that brought it into the feed first.
    /// The first is named; the rest are counted ("and 2 others"). A repost
    /// without anyone is not shown.
    pub by: Vec<FeedUser>,
    /// Link for the line (`http(s)`), such as the repost or the first reposter's
    /// profile; the line opens it in a new tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
}

/// Someone a context line names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedUser {
    /// Display name; the avatar's initials and its accessible name. Empty for
    /// someone known by their `handle` alone: never the handle in its place,
    /// since a display name may be the same word.
    pub name: String,
    /// Handle without the `@`. A context line and the line of those tagged in
    /// media name a person by it, as `@handle`, only without a `name`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub handle: Option<String>,
    /// Avatar picture (`http(s)`, a `data:image/` URL or a path on this server).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub avatar: Option<String>,
    /// Background hue (0-359) of the initials shown without a picture; derived
    /// from the handle (or name) when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub avatar_hue: Option<u16>,
    /// Link to the person's profile (`http(s)`). Where they show as an author (a
    /// quoted post's), their avatar, name and handle open it in a new tab. In a
    /// context line it is unused: the line has its own `url`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
    /// Badges shown after the person's name where they show as an author (a
    /// quoted post's), such as [`FeedBadge::verified`], in order. Unused in a
    /// context line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<FeedBadge>>")]
    pub badges: Vec<FeedBadge>,
}

impl FeedReply {
    pub fn new(to: impl IntoIterator<Item = FeedUser>) -> Self {
        Self {
            to: to.into_iter().collect(),
            url: None,
        }
    }

    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }
}

impl FeedRepost {
    pub fn new(by: impl IntoIterator<Item = FeedUser>) -> Self {
        Self {
            by: by.into_iter().collect(),
            url: None,
        }
    }

    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }
}

impl FeedUser {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            handle: None,
            avatar: None,
            avatar_hue: None,
            url: None,
            badges: Vec::new(),
        }
    }

    pub fn handle(mut self, handle: impl Into<String>) -> Self {
        self.handle = Some(handle.into());
        self
    }

    pub fn avatar(mut self, url: impl Into<String>) -> Self {
        self.avatar = Some(url.into());
        self
    }

    pub fn avatar_hue(mut self, hue: u16) -> Self {
        self.avatar_hue = Some(hue % 360);
        self
    }

    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    pub fn badges(mut self, badges: impl IntoIterator<Item = FeedBadge>) -> Self {
        self.badges = badges.into_iter().collect();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn serializes_only_what_is_set() {
        let reply = FeedReply::new([FeedUser::new("Ada Byte")]);
        assert_eq!(
            serde_json::to_value(&reply).unwrap(),
            json!({"to": [{"name": "Ada Byte"}]})
        );

        let reply = FeedReply::new([FeedUser::new("Ada Byte")
            .handle("adabyte")
            .avatar("https://example.com/ada.png")
            .avatar_hue(400)])
        .url("https://example.com/posts/1");
        assert_eq!(
            serde_json::to_value(&reply).unwrap(),
            json!({
                "to": [{
                    "name": "Ada Byte",
                    "handle": "adabyte",
                    "avatar": "https://example.com/ada.png",
                    "avatar_hue": 40
                }],
                "url": "https://example.com/posts/1"
            })
        );

        let repost = FeedRepost::new([FeedUser::new("Grace").handle("grace")])
            .url("https://example.com/grace");
        assert_eq!(
            serde_json::to_value(&repost).unwrap(),
            json!({
                "by": [{"name": "Grace", "handle": "grace"}],
                "url": "https://example.com/grace"
            })
        );

        let user = FeedUser::new("Grace").url("https://example.com/@grace");
        assert_eq!(
            serde_json::to_value(&user).unwrap(),
            json!({"name": "Grace", "url": "https://example.com/@grace"})
        );

        let user = FeedUser::new("Grace").badges([FeedBadge::verified()]);
        assert_eq!(
            serde_json::to_value(&user).unwrap(),
            json!({"name": "Grace", "badges": [{"label": "Verified", "icon": "check", "tone": "info"}]})
        );
    }

    #[test]
    fn reads_without_optional_fields() {
        let reply: FeedReply =
            serde_json::from_value(json!({"to": [{"name": "Ada"}, {"name": "Grace"}]})).unwrap();
        assert_eq!(
            reply,
            FeedReply::new([FeedUser::new("Ada"), FeedUser::new("Grace")])
        );
        let repost: FeedRepost = serde_json::from_value(json!({"by": [{"name": "Ada"}]})).unwrap();
        assert_eq!(repost, FeedRepost::new([FeedUser::new("Ada")]));
    }
}
