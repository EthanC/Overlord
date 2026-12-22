//! twscrape's models as the bridge returns them (`Tweet.dict()` as JSON):
//! only the fields Overlord shows. Reading is lenient, since X omits things
//! freely: every field has a default, `null` counts as absent, and a card of
//! a kind Overlord does not show is skipped.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, de::DeserializeOwned};

/// A post. `id_str` is the id: X's ids exceed what a JSON number holds safely.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tweet {
    #[serde(rename = "id_str", deserialize_with = "nullable")]
    pub id: String,
    #[serde(deserialize_with = "nullable")]
    pub url: String,
    pub date: Option<DateTime<Utc>>,
    #[serde(deserialize_with = "nullable")]
    pub user: User,
    /// The text as X sends it: HTML-escaped, with `t.co` links.
    #[serde(deserialize_with = "nullable")]
    pub raw_content: String,
    #[serde(deserialize_with = "nullable")]
    pub reply_count: u64,
    #[serde(deserialize_with = "nullable")]
    pub retweet_count: u64,
    #[serde(deserialize_with = "nullable")]
    pub like_count: u64,
    #[serde(deserialize_with = "nullable")]
    pub quote_count: u64,
    #[serde(deserialize_with = "nullable")]
    pub bookmarked_count: u64,
    pub view_count: Option<u64>,
    #[serde(deserialize_with = "nullable")]
    pub mentioned_users: Vec<UserRef>,
    #[serde(deserialize_with = "nullable")]
    pub links: Vec<TextLink>,
    #[serde(deserialize_with = "nullable")]
    pub media: Media,
    pub retweeted_tweet: Option<Box<Tweet>>,
    pub quoted_tweet: Option<Box<Tweet>>,
    /// Set even when X did not send the quoted post itself.
    pub quoted_tweet_id_str: Option<String>,
    pub in_reply_to_tweet_id_str: Option<String>,
    pub in_reply_to_user: Option<UserRef>,
    #[serde(deserialize_with = "lenient")]
    pub card: Option<Card>,
    /// The X Article (a long-form post) the post publishes.
    #[serde(deserialize_with = "lenient")]
    pub article: Option<Article>,
    /// The code points of `full_text` that X displays: `[start, end]`.
    pub display_text_range: Option<Vec<usize>>,
}

impl Tweet {
    /// Gives the people this post, and the post it reposts, reply to their
    /// profiles from `profiles` (by user id), where known.
    pub fn attach_reply_profiles(&mut self, profiles: &HashMap<String, User>) {
        if let Some(to) = &mut self.in_reply_to_user {
            to.profile = profiles.get(&to.id).cloned();
        }
        if let Some(original) = &mut self.retweeted_tweet {
            original.attach_reply_profiles(profiles);
        }
    }

    /// Gives the post this one quotes, and the one the post it reposts
    /// quotes, the post it quotes in turn from `quotes` (by post id), where
    /// X sent only that post's id.
    pub fn attach_nested_quotes(&mut self, quotes: &HashMap<String, Tweet>) {
        if let Some(quoted) = &mut self.quoted_tweet
            && quoted.quoted_tweet.is_none()
            && let Some(nested) = quoted
                .quoted_tweet_id_str
                .as_ref()
                .and_then(|id| quotes.get(id))
        {
            quoted.quoted_tweet = Some(Box::new(nested.clone()));
        }
        if let Some(original) = &mut self.retweeted_tweet {
            original.attach_nested_quotes(quotes);
        }
    }

    /// Gives this post's poll, and that of the post it reposts, what
    /// twscrape left out of it, from `polls` (by post id): each choice's
    /// picture, by the choices' order, and when voting ends.
    pub fn attach_poll_extras(&mut self, polls: &HashMap<String, PollExtras>) {
        if let Some(Card::Poll(card)) = &mut self.card
            && let Some(extras) = polls.get(&self.id)
        {
            for (option, image) in card.options.iter_mut().zip(&extras.images) {
                option.image = image.clone();
            }
            card.ends_at = extras.ends_at;
        }
        if let Some(original) = &mut self.retweeted_tweet {
            original.attach_poll_extras(polls);
        }
    }
}

/// A post's author. twscrape stands in a placeholder for an author X sent
/// without a profile: no picture, sometimes no name or handle.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct User {
    #[serde(rename = "id_str", deserialize_with = "nullable")]
    pub id: String,
    #[serde(deserialize_with = "nullable")]
    pub url: String,
    #[serde(deserialize_with = "nullable")]
    pub username: String,
    #[serde(deserialize_with = "nullable")]
    pub displayname: String,
    #[serde(deserialize_with = "nullable")]
    pub profile_image_url: String,
    pub protected: Option<bool>,
    /// Verified by subscription (the blue check).
    pub blue: Option<bool>,
    /// `Business` or `Government` for the gold and grey checks.
    pub blue_type: Option<String>,
}

/// A user named by a post: a mention, or the one it replies to.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct UserRef {
    #[serde(rename = "id_str", deserialize_with = "nullable")]
    pub id: String,
    #[serde(deserialize_with = "nullable")]
    pub username: String,
    #[serde(deserialize_with = "nullable")]
    pub displayname: String,
    /// Their profile, which X's search results lack: the bridge finds it
    /// for the one a post replies to ([`Tweet::attach_reply_profiles`]).
    #[serde(skip)]
    pub profile: Option<User>,
}

/// A link in a post's text.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TextLink {
    /// Where it leads.
    #[serde(deserialize_with = "nullable")]
    pub url: String,
    /// How X displays it, e.g. `example.com/a…`.
    pub text: Option<String>,
    /// The `t.co` link standing for it in the text.
    pub tcourl: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Media {
    #[serde(deserialize_with = "nullable")]
    pub photos: Vec<Photo>,
    #[serde(deserialize_with = "nullable")]
    pub videos: Vec<Video>,
    /// GIFs, which X serves as silent MP4 files.
    #[serde(deserialize_with = "nullable")]
    pub animated: Vec<Animated>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Photo {
    #[serde(deserialize_with = "nullable")]
    pub url: String,
    /// The `t.co` link X puts in the text for the post's media.
    pub short_url: Option<String>,
    pub alt_text: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Video {
    #[serde(deserialize_with = "nullable")]
    pub thumbnail_url: String,
    #[serde(deserialize_with = "nullable")]
    pub variants: Vec<VideoVariant>,
    /// Length in milliseconds.
    #[serde(deserialize_with = "nullable")]
    pub duration: u64,
    pub short_url: Option<String>,
    pub alt_text: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// One encoding of a video.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct VideoVariant {
    #[serde(deserialize_with = "nullable")]
    pub content_type: String,
    /// Bits per second.
    #[serde(deserialize_with = "nullable")]
    pub bitrate: u64,
    #[serde(deserialize_with = "nullable")]
    pub url: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Animated {
    #[serde(deserialize_with = "nullable")]
    pub thumbnail_url: String,
    #[serde(deserialize_with = "nullable")]
    pub video_url: String,
    pub short_url: Option<String>,
    pub alt_text: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// What X attaches below a post's text. twscrape tags its cards by `_type`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "_type", rename_all = "snake_case")]
pub enum Card {
    /// A preview of a linked page.
    Summary(SummaryCard),
    Poll(PollCard),
    /// Broadcasts, spaces, app installs and other kinds Overlord does not show.
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SummaryCard {
    #[serde(deserialize_with = "nullable")]
    pub title: String,
    #[serde(deserialize_with = "nullable")]
    pub description: String,
    /// The site as X displays it, e.g. `example.com`.
    #[serde(deserialize_with = "nullable")]
    pub vanity_url: String,
    /// The page, mostly as its `t.co` link.
    #[serde(deserialize_with = "nullable")]
    pub url: String,
    pub photo: Option<Photo>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PollCard {
    #[serde(deserialize_with = "nullable")]
    pub options: Vec<PollOption>,
    /// Whether voting has closed.
    #[serde(deserialize_with = "nullable")]
    pub finished: bool,
    /// When voting closes or closed, which twscrape leaves out: the bridge
    /// reads it off X's page ([`Tweet::attach_poll_extras`]).
    #[serde(skip)]
    pub ends_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PollOption {
    #[serde(deserialize_with = "nullable")]
    pub label: String,
    #[serde(deserialize_with = "nullable")]
    pub votes_count: u64,
    /// The choice's picture, which twscrape leaves out: the bridge reads it
    /// off X's page ([`Tweet::attach_poll_extras`]).
    #[serde(skip)]
    pub image: Option<Photo>,
}

/// What X's card for a poll holds that twscrape's `PollCard` drops, as the
/// bridge reads it off the page (its `polls`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct PollExtras {
    /// Each choice's picture (X's `image_value`: `url`, `width`, `height`),
    /// in the choices' order; none for a choice without one, or for one
    /// that cannot be read.
    #[serde(deserialize_with = "pictures")]
    pub images: Vec<Option<Photo>>,
    /// When voting closes or closed (X's `end_datetime_utc`); none when X
    /// does not say, or says it in a way that cannot be read.
    #[serde(deserialize_with = "lenient")]
    pub ends_at: Option<DateTime<Utc>>,
}

/// Reads a list of pictures, each one that is no picture as none: one odd
/// entry must not cost the others, nor move them to another choice.
fn pictures<'de, D>(deserializer: D) -> Result<Vec<Option<Photo>>, D::Error>
where
    D: Deserializer<'de>,
{
    let entries: Vec<serde_json::Value> = nullable(deserializer)?;
    Ok(entries
        .into_iter()
        .map(|entry| serde_json::from_value(entry).ok())
        .collect())
}

/// An X Article: a long-form post with a title, a cover picture and
/// formatted text, published by a post that links to it.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Article {
    #[serde(rename = "id_str", deserialize_with = "nullable")]
    pub id: String,
    #[serde(deserialize_with = "nullable")]
    pub title: String,
    /// The start of the text, plain (about 200 characters).
    #[serde(deserialize_with = "nullable")]
    pub preview_text: String,
    pub published_at: Option<DateTime<Utc>>,
    /// The text, formatted. X sends it only when asked (`bridge.py`).
    pub content_state: Option<ContentState>,
    pub cover_media: Option<CoverMedia>,
}

/// An article's text as the Draft.js editor's content state: a list of
/// blocks, whose ranges count code points.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ContentState {
    #[serde(deserialize_with = "nullable")]
    pub blocks: Vec<ArticleBlock>,
    /// What the blocks' `entity_ranges` point at, by key.
    #[serde(deserialize_with = "nullable")]
    pub entity_map: HashMap<String, ArticleEntity>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ArticleBlock {
    /// `unstyled` (a paragraph), `header-one`, `header-two`,
    /// `unordered-list-item`, `ordered-list-item`, `blockquote`, or `atomic`
    /// (one entity: a picture, a divider, code, an embedded post).
    #[serde(rename = "type", deserialize_with = "nullable")]
    pub kind: String,
    #[serde(deserialize_with = "nullable")]
    pub text: String,
    /// Addresses, hashtags and mentions X found in the text.
    #[serde(deserialize_with = "nullable")]
    pub data: BlockData,
    /// `Bold`, `Italic`, ...
    #[serde(deserialize_with = "nullable")]
    pub inline_style_ranges: Vec<StyleRange>,
    #[serde(deserialize_with = "nullable")]
    pub entity_ranges: Vec<EntityRange>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct BlockData {
    #[serde(deserialize_with = "nullable")]
    pub urls: Vec<TextRange>,
    #[serde(deserialize_with = "nullable")]
    pub hashtags: Vec<TextRange>,
    /// Handles, without `@`.
    #[serde(deserialize_with = "nullable")]
    pub mentions: Vec<TextRange>,
}

/// A part of a block's text and what it says (e.g. the address).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TextRange {
    #[serde(deserialize_with = "nullable")]
    pub from_index: usize,
    #[serde(deserialize_with = "nullable")]
    pub to_index: usize,
    #[serde(deserialize_with = "nullable")]
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct StyleRange {
    #[serde(deserialize_with = "nullable")]
    pub offset: usize,
    #[serde(deserialize_with = "nullable")]
    pub length: usize,
    #[serde(deserialize_with = "nullable")]
    pub style: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct EntityRange {
    #[serde(deserialize_with = "nullable")]
    pub key: String,
    #[serde(deserialize_with = "nullable")]
    pub offset: usize,
    #[serde(deserialize_with = "nullable")]
    pub length: usize,
}

/// `LINK` (`data.url`), `MARKDOWN` (`data.markdown`, a fenced code block),
/// `MEDIA`, `DIVIDER` or `TWEET`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ArticleEntity {
    #[serde(rename = "type", deserialize_with = "nullable")]
    pub kind: String,
    #[serde(deserialize_with = "nullable")]
    pub data: serde_json::Value,
}

impl ArticleEntity {
    /// A string in `data`.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.data.get(key)?.as_str()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CoverMedia {
    #[serde(deserialize_with = "nullable")]
    pub media_info: CoverInfo,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CoverInfo {
    #[serde(deserialize_with = "nullable")]
    pub original_img_url: String,
    pub original_img_width: Option<u32>,
    pub original_img_height: Option<u32>,
}

/// Reads `null` as the type's default.
pub(super) fn nullable<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

/// A card or an article that cannot be read is none: it must not cost the post.
pub(super) fn lenient<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_twscrape_field_names() {
        let tweet: Tweet = serde_json::from_value(json!({
            "id": 1890000000000000001u64,
            "id_str": "1890000000000000001",
            "url": "https://x.com/ada/status/1890000000000000001",
            "date": "2026-12-01T10:30:00+00:00",
            "user": {
                "id_str": "42", "username": "ada", "displayname": "Ada",
                "profileImageUrl": "https://pbs.twimg.com/profile_images/1/a_normal.jpg",
                "blue": true, "blueType": null, "protected": false,
                "_type": "snscrape.modules.twitter.User"
            },
            "rawContent": "Hello",
            "replyCount": 1, "retweetCount": 2, "likeCount": 3, "quoteCount": 4,
            "bookmarkedCount": 5, "viewCount": 600,
            "mentionedUsers": [{"id_str": "7", "username": "grace", "displayname": "Grace"}],
            "links": [{"url": "https://example.com/a", "text": "example.com/a", "tcourl": "https://t.co/abc"}],
            "media": {
                "photos": [{"url": "https://pbs.twimg.com/media/a.jpg", "shortUrl": "https://t.co/m", "altText": "A", "width": 4, "height": 3}],
                "videos": [{"thumbnailUrl": "https://pbs.twimg.com/v.jpg", "duration": 12500,
                    "variants": [{"contentType": "video/mp4", "bitrate": 832000, "url": "https://video.twimg.com/v.mp4"}]}],
                "animated": []
            },
            "quotedTweetIdStr": "5",
            "inReplyToTweetIdStr": "9",
            "inReplyToUser": {"username": "grace", "displayname": "Grace"},
            "displayTextRange": [0, 5],
            "card": {"_type": "poll", "options": [{"label": "Yes", "votesCount": 3}], "finished": true}
        }))
        .unwrap();

        assert_eq!(tweet.id, "1890000000000000001");
        assert_eq!(
            tweet.date.unwrap().to_rfc3339(),
            "2026-12-01T10:30:00+00:00"
        );
        assert_eq!(tweet.user.username, "ada");
        assert_eq!(tweet.user.blue, Some(true));
        assert_eq!((tweet.reply_count, tweet.like_count), (1, 3));
        assert_eq!(tweet.view_count, Some(600));
        assert_eq!(tweet.mentioned_users[0].username, "grace");
        assert_eq!(tweet.links[0].tcourl.as_deref(), Some("https://t.co/abc"));
        assert_eq!(
            tweet.media.photos[0].short_url.as_deref(),
            Some("https://t.co/m")
        );
        assert_eq!(tweet.media.videos[0].variants[0].bitrate, 832_000);
        assert_eq!(tweet.quoted_tweet_id_str.as_deref(), Some("5"));
        assert_eq!(tweet.in_reply_to_user.unwrap().username, "grace");
        assert_eq!(tweet.display_text_range, Some(vec![0, 5]));
        let Some(Card::Poll(poll)) = tweet.card else {
            panic!("expected a poll");
        };
        assert_eq!(poll.options[0].votes_count, 3);
        assert!(poll.finished);
    }

    #[test]
    fn missing_and_null_fields_are_defaults() {
        let tweet: Tweet = serde_json::from_value(json!({
            "id_str": "1",
            "rawContent": null,
            "replyCount": null,
            "user": null,
            "media": null,
            "links": null,
            "viewCount": null,
            "card": null
        }))
        .unwrap();
        assert_eq!(tweet.id, "1");
        assert_eq!(tweet.raw_content, "");
        assert_eq!(tweet.user, User::default());
        assert_eq!(tweet.media, Media::default());
        assert!(tweet.card.is_none() && tweet.date.is_none());
    }

    #[test]
    fn unknown_or_broken_cards_do_not_fail_the_post() {
        let other: Tweet = serde_json::from_value(json!({
            "id_str": "1",
            "card": {"_type": "audiospace", "url": "https://x.com/i/spaces/1"}
        }))
        .unwrap();
        assert_eq!(other.card, Some(Card::Other));

        let broken: Tweet =
            serde_json::from_value(json!({"id_str": "1", "card": {"title": "no type"}})).unwrap();
        assert_eq!(broken.card, None);

        let summary: Tweet = serde_json::from_value(json!({
            "id_str": "1",
            "card": {"_type": "summary", "title": "T", "description": "D", "vanityUrl": "example.com",
                "url": "https://t.co/x", "photo": {"url": "https://pbs.twimg.com/card.jpg"}, "video": null}
        }))
        .unwrap();
        let Some(Card::Summary(card)) = summary.card else {
            panic!("expected a summary");
        };
        assert_eq!(card.vanity_url, "example.com");
        assert_eq!(card.photo.unwrap().url, "https://pbs.twimg.com/card.jpg");
    }
}
