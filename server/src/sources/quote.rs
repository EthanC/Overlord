//! Quoted posts: a child post referenced inside an item. A source whose item
//! quotes (embeds, shares with a comment) another post puts that post in its
//! payload as `quote: Option<FeedQuote>`; the web app shows it as a bordered
//! card inside the item, below its text and gallery
//! (`web/src/lib/sources/kit/QuotedPost.svelte`), and `GenericItem` does so for
//! any payload with such a `quote` field.
//!
//! A quoted post may quote a post in turn: its own `quote`, shown inside its
//! card as a smaller post behind a rule. That one holds none, so an item shows
//! three posts at most: its own, the one it quotes and the one that one quotes.
//!
//! A long-form post (an article) has a `title`: the web app then shows its
//! media (the cover) first, then the title, then its text clipped to a few
//! lines with an ellipsis.
//!
//! A quote may be something other than a post: a `kind` names it (a
//! broadcast, an audio room), and the web app then says "Broadcast by ..."
//! where it would say "Quoted post by ...". It is laid out the same: with a
//! title as an article is, its media (the video, or the cover) first.
//!
//! A quoted post that cannot be shown (deleted, private, hidden by a block) is
//! a quote marked [`FeedQuote::unavailable`]: the web app shows "Quoted post
//! unavailable" in its place, with the reason when there is one.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{FeedDisclosure, FeedMedia, FeedText, FeedTranslation, FeedUser};

/// Longest quoted text the web app shows, in characters; it cuts longer text
/// short. Keep in step with `MAX_QUOTE_TEXT` in `web/src/lib/sources/kit/quote.ts`.
pub const MAX_QUOTE_TEXT: usize = 1000;

/// Longest title the web app shows, in characters; it cuts longer titles
/// short. Keep in step with `MAX_QUOTE_TITLE` in `web/src/lib/sources/kit/quote.ts`.
pub const MAX_QUOTE_TITLE: usize = 200;

/// A post quoted inside an item. Its text is plain or formatted
/// ([`FeedText`]), never HTML. A quote marked `unavailable`, or one the web
/// app cannot show (no author with a name or handle, or neither text nor
/// media), shows as "Quoted post unavailable".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedQuote {
    /// Who wrote the quoted post; absent when it is unavailable and unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub author: Option<FeedUser>,
    /// What it is, when it is no post or article: the web app names it so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<FeedQuoteKind>,
    /// When the quoted post was published; shown as its age.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub published_at: Option<DateTime<Utc>>,
    /// The title of a long-form post, such as an article. With one, the card
    /// shows the media first and clips the text to a few lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    /// The quoted post's text, plain or formatted. Line breaks are kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text: Option<FeedText>,
    /// The text in another language, as the upstream translated it: shown in
    /// the text's place, which a button brings back ([`FeedTranslation`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub translation: Option<FeedTranslation>,
    /// The quoted post's pictures and videos, in order, shown as a gallery.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<FeedMedia>>")]
    pub media: Vec<FeedMedia>,
    /// The people tagged in its pictures and videos, named below its gallery.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<FeedUser>>")]
    pub tagged: Vec<FeedUser>,
    /// What is stated about the quoted post, such as "Made with AI", shown
    /// below its text and gallery ([`FeedDisclosure`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<FeedDisclosure>>")]
    pub disclosures: Vec<FeedDisclosure>,
    /// The post the quoted post quotes in turn, shown inside its card. It
    /// holds no quote of its own ([`FeedQuote::quote`] sees to it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quote: Option<Box<FeedQuote>>,
    /// Link to the quoted post (`http(s)`); the card's link opens it in a new tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
    /// Set when the quoted post cannot be shown, and why; the web app then
    /// shows "Quoted post unavailable" (and the reason) instead of the rest.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub unavailable: Option<FeedQuoteUnavailable>,
}

/// What a quote is, when it is no post or article. Its `author` is whoever
/// broadcasts or hosts it, its `media` the video or recording (or a cover).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum FeedQuoteKind {
    /// A video broadcast, live or recorded.
    Broadcast,
    /// An audio room (X's Spaces), live or recorded.
    Space,
}

/// Why a quoted post cannot be shown; picks the icon and the line under
/// "Quoted post unavailable".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum FeedQuoteUnavailable {
    /// No reason given.
    #[default]
    Unknown,
    /// Its author deleted it.
    Deleted,
    /// Its author shares posts only with approved followers.
    Private,
    /// A block between the account the source reads with and its author hides it.
    Blocked,
}

impl FeedQuote {
    pub fn new(author: FeedUser) -> Self {
        Self {
            author: Some(author),
            kind: None,
            published_at: None,
            title: None,
            text: None,
            translation: None,
            media: Vec::new(),
            tagged: Vec::new(),
            disclosures: Vec::new(),
            quote: None,
            url: None,
            unavailable: None,
        }
    }

    /// A quoted post that cannot be shown, for `reason`. Add its `url` if known.
    pub fn unavailable(reason: FeedQuoteUnavailable) -> Self {
        Self {
            author: None,
            kind: None,
            published_at: None,
            title: None,
            text: None,
            translation: None,
            media: Vec::new(),
            tagged: Vec::new(),
            disclosures: Vec::new(),
            quote: None,
            url: None,
            unavailable: Some(reason),
        }
    }

    /// Names it as something other than a post (see [`FeedQuote::kind`]).
    pub fn kind(mut self, kind: FeedQuoteKind) -> Self {
        self.kind = Some(kind);
        self
    }

    pub fn published_at(mut self, at: DateTime<Utc>) -> Self {
        self.published_at = Some(at);
        self
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn text(mut self, text: impl Into<FeedText>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// The text in another language, shown in its place.
    pub fn translation(mut self, translation: FeedTranslation) -> Self {
        self.translation = Some(translation);
        self
    }

    pub fn media(mut self, media: impl IntoIterator<Item = FeedMedia>) -> Self {
        self.media = media.into_iter().collect();
        self
    }

    /// The people tagged in its pictures and videos.
    pub fn tagged(mut self, tagged: impl IntoIterator<Item = FeedUser>) -> Self {
        self.tagged = tagged.into_iter().collect();
        self
    }

    /// What is stated about it, such as "Made with AI".
    pub fn disclosures(mut self, disclosures: impl IntoIterator<Item = FeedDisclosure>) -> Self {
        self.disclosures = disclosures.into_iter().collect();
        self
    }

    /// The post this one quotes in turn. Whatever `quote` quotes itself is
    /// dropped: the web app shows no post inside it.
    pub fn quote(mut self, mut quote: FeedQuote) -> Self {
        quote.quote = None;
        self.quote = Some(Box::new(quote));
        self
    }

    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::FeedImage;
    use serde_json::json;

    #[test]
    fn serializes_only_what_is_set() {
        let quote = FeedQuote::new(FeedUser::new("Ada Byte")).text("Hello");
        assert_eq!(
            serde_json::to_value(&quote).unwrap(),
            json!({"author": {"name": "Ada Byte"}, "text": "Hello"})
        );

        let at = DateTime::parse_from_rfc3339("2026-12-01T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let quote = FeedQuote::new(FeedUser::new("Ada Byte").handle("adabyte"))
            .published_at(at)
            .title("Notes")
            .media([FeedImage::new("https://example.com/a.png").into()])
            .tagged([FeedUser::new("Grace")])
            .disclosures([FeedDisclosure::new("Satire")])
            .url("https://example.com/posts/1");
        assert_eq!(
            serde_json::to_value(&quote).unwrap(),
            json!({
                "author": {"name": "Ada Byte", "handle": "adabyte"},
                "published_at": "2026-12-01T10:00:00Z",
                "title": "Notes",
                "media": [{"type": "image", "url": "https://example.com/a.png"}],
                "tagged": [{"name": "Grace"}],
                "disclosures": [{"label": "Satire"}],
                "url": "https://example.com/posts/1"
            })
        );
    }

    #[test]
    fn a_quote_holds_the_translation_of_its_text() {
        let quote = FeedQuote::new(FeedUser::new("Ada Byte"))
            .text("Hallo")
            .translation(FeedTranslation::new("Hello").source_language("de"));
        let value = serde_json::to_value(&quote).unwrap();
        assert_eq!(
            value,
            json!({
                "author": {"name": "Ada Byte"},
                "text": "Hallo",
                "translation": {"text": "Hello", "source_language": "de"}
            })
        );
        assert_eq!(serde_json::from_value::<FeedQuote>(value).unwrap(), quote);
    }

    #[test]
    fn a_quote_says_what_it_is_when_it_is_no_post() {
        let quote = FeedQuote::new(FeedUser::new("Ada Byte"))
            .kind(FeedQuoteKind::Broadcast)
            .title("Launch day");
        let value = serde_json::to_value(&quote).unwrap();
        assert_eq!(
            value,
            json!({"author": {"name": "Ada Byte"}, "kind": "broadcast", "title": "Launch day"})
        );
        assert_eq!(serde_json::from_value::<FeedQuote>(value).unwrap(), quote);
        let space: FeedQuote =
            serde_json::from_value(json!({"author": {"name": "Ada"}, "kind": "space"})).unwrap();
        assert_eq!(space.kind, Some(FeedQuoteKind::Space));
    }

    #[test]
    fn serializes_an_unavailable_quote() {
        let quote = FeedQuote::unavailable(FeedQuoteUnavailable::Deleted)
            .url("https://example.com/posts/1");
        assert_eq!(
            serde_json::to_value(&quote).unwrap(),
            json!({"url": "https://example.com/posts/1", "unavailable": "deleted"})
        );
        let back: FeedQuote = serde_json::from_value(json!({"unavailable": "unknown"})).unwrap();
        assert_eq!(back, FeedQuote::unavailable(FeedQuoteUnavailable::Unknown));
    }

    #[test]
    fn a_quote_holds_one_quote_which_holds_none() {
        let innermost = FeedQuote::new(FeedUser::new("Cy")).text("Third");
        let inner = FeedQuote::new(FeedUser::new("Bo"))
            .text("Second")
            .quote(innermost);
        let quote = FeedQuote::new(FeedUser::new("Ada"))
            .text("First")
            .quote(inner);
        let value = serde_json::to_value(&quote).unwrap();
        assert_eq!(
            value,
            json!({
                "author": {"name": "Ada"},
                "text": "First",
                "quote": {"author": {"name": "Bo"}, "text": "Second"}
            })
        );
        assert_eq!(serde_json::from_value::<FeedQuote>(value).unwrap(), quote);

        // One that cannot be shown is a quote too.
        let quote = FeedQuote::new(FeedUser::new("Ada"))
            .quote(FeedQuote::unavailable(FeedQuoteUnavailable::Deleted));
        assert_eq!(
            serde_json::to_value(&quote).unwrap(),
            json!({"author": {"name": "Ada"}, "quote": {"unavailable": "deleted"}})
        );
    }

    #[test]
    fn reads_without_optional_fields() {
        let quote: FeedQuote = serde_json::from_value(json!({"author": {"name": "Ada"}})).unwrap();
        assert_eq!(quote, FeedQuote::new(FeedUser::new("Ada")));
    }
}
