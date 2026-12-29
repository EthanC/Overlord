//! twscrape's models as the bridge returns them (`Tweet.dict()` as JSON):
//! only the fields Overlord shows. Reading is lenient, since X omits things
//! freely: every field has a default, `null` counts as absent, and a card of
//! a kind Overlord does not show is skipped.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use serde_json::Value;

use super::hashflags::Hashflags;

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
    /// Whether X marks the post's media as sensitive. It says so of the post,
    /// not of each picture or video.
    #[serde(rename = "possibly_sensitive")]
    pub possibly_sensitive: Option<bool>,
    /// What X says of the post's edits.
    #[serde(deserialize_with = "lenient")]
    pub edit_control: Option<EditControl>,
    /// The broadcast or the Space the post's card is for, of which twscrape
    /// keeps little: the bridge reads it off X's page and asks X for the rest
    /// ([`Tweet::attach_playing`]).
    #[serde(skip)]
    pub playing: Option<Playing>,
    /// X's translation of the post's text, which twscrape leaves out: the
    /// bridge reads it off X's page ([`Tweet::attach_translations`]).
    #[serde(skip)]
    pub translation: Option<Translation>,
    /// The language the post is in (empty where X names none), when X can
    /// translate it and sent no translation with it
    /// ([`Tweet::attach_untranslated`]): [`super::XApi::translate`] asks for one.
    #[serde(skip)]
    pub untranslated: Option<String>,
    /// The assets the post's cashtags name, in the text's order, which
    /// twscrape leaves out: the bridge reads them off X's page
    /// ([`Tweet::attach_stocks`]).
    #[serde(skip)]
    pub stocks: Vec<Stock>,
    /// What X says is disclosed about the post, which twscrape leaves out:
    /// the bridge reads it off X's page ([`Tweet::attach_disclosures`]).
    #[serde(skip)]
    pub disclosure: Option<Disclosure>,
    /// The accounts tagged in the post's pictures and videos, which twscrape
    /// leaves out: the bridge reads them off X's page
    /// ([`Tweet::attach_tagged`]).
    #[serde(skip)]
    pub tagged: Vec<Tagged>,
    /// Whether the post is an entry of its own in the timeline it was read
    /// from, not part of a conversation: the bridge reads it off X's page.
    #[serde(skip)]
    pub listed: bool,
    /// The pictures X shows after some hashtags, for those in the post's text,
    /// its translation and its article, and the animations of campaigns' likes
    /// ([`Tweet::attach_hashflags`]).
    #[serde(skip)]
    pub hashflags: Hashflags,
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

    /// Gives this post, and every post inside it (the one it reposts, the
    /// one it quotes, and theirs), the broadcast or the Space its card is
    /// for, from `playing` (by post id).
    pub fn attach_playing(&mut self, playing: &HashMap<String, Playing>) {
        self.playing = playing.get(&self.id).cloned();
        for inner in [&mut self.retweeted_tweet, &mut self.quoted_tweet]
            .into_iter()
            .flatten()
        {
            inner.attach_playing(playing);
        }
    }

    /// Gives this post, and every post inside it (the one it reposts, the
    /// one it quotes, and theirs), X's translation of its text, from
    /// `translations` (by post id). After [`Tweet::attach_nested_quotes`], so
    /// that the post a quoted post quotes has its own.
    pub fn attach_translations(&mut self, translations: &HashMap<String, Translation>) {
        self.translation = translations.get(&self.id).cloned();
        for inner in [&mut self.retweeted_tweet, &mut self.quoted_tweet]
            .into_iter()
            .flatten()
        {
            inner.attach_translations(translations);
        }
    }

    /// Tells this post, and every post inside it, that X can translate it and
    /// sent no translation, from `untranslated` (languages by post id).
    pub fn attach_untranslated(&mut self, untranslated: &HashMap<String, String>) {
        self.untranslated = untranslated.get(&self.id).cloned();
        for inner in [&mut self.retweeted_tweet, &mut self.quoted_tweet]
            .into_iter()
            .flatten()
        {
            inner.attach_untranslated(untranslated);
        }
    }

    /// The posts shown of this one (itself or the one it reposts, the one that
    /// quotes, and the one that one quotes) that X can translate and sent no
    /// translation with.
    pub fn untranslated_posts(&self) -> Vec<Untranslated> {
        let mut found = Vec::new();
        let mut next = Some(self.retweeted_tweet.as_deref().unwrap_or(self));
        while let Some(post) = next {
            if let Some(language) = &post.untranslated {
                found.push(Untranslated {
                    id: post.id.clone(),
                    language: language.clone(),
                });
            }
            next = post.quoted_tweet.as_deref();
        }
        found
    }

    /// Takes in what came of asking X to translate the posts `asked`, this
    /// one or any inside it: the translations it made, by post id.
    pub fn translated(&mut self, asked: &[String], made: &HashMap<String, Translation>) {
        if asked.contains(&self.id) && self.untranslated.take().is_some() {
            self.translation = made.get(&self.id).cloned();
        }
        for inner in [&mut self.retweeted_tweet, &mut self.quoted_tweet]
            .into_iter()
            .flatten()
        {
            inner.translated(asked, made);
        }
    }

    /// Gives this post, and every post inside it (the one it reposts, the
    /// one it quotes, and theirs), the assets its cashtags name, from
    /// `stocks` (by post id).
    pub fn attach_stocks(&mut self, stocks: &HashMap<String, Vec<Stock>>) {
        self.stocks = stocks.get(&self.id).cloned().unwrap_or_default();
        for inner in [&mut self.retweeted_tweet, &mut self.quoted_tweet]
            .into_iter()
            .flatten()
        {
            inner.attach_stocks(stocks);
        }
    }

    /// Gives the author of this post, and of every post inside it (the one
    /// it reposts, the one it quotes, and theirs), the label X shows beside
    /// the account's name, from `affiliations` (by user id). After
    /// [`Tweet::attach_nested_quotes`], so that the author of the post a
    /// quoted post quotes has theirs.
    pub fn attach_affiliations(&mut self, affiliations: &HashMap<String, Affiliation>) {
        self.user.affiliation = affiliations.get(&self.user.id).cloned();
        for inner in [&mut self.retweeted_tweet, &mut self.quoted_tweet]
            .into_iter()
            .flatten()
        {
            inner.attach_affiliations(affiliations);
        }
    }

    /// Gives this post, and every post inside it (the one it reposts, the
    /// one it quotes, and theirs), what X says is disclosed about it, from
    /// `disclosures` (by post id). After [`Tweet::attach_nested_quotes`], so
    /// that the post a quoted post quotes has its own.
    pub fn attach_disclosures(&mut self, disclosures: &HashMap<String, Disclosure>) {
        self.disclosure = disclosures.get(&self.id).cloned();
        for inner in [&mut self.retweeted_tweet, &mut self.quoted_tweet]
            .into_iter()
            .flatten()
        {
            inner.attach_disclosures(disclosures);
        }
    }

    /// Gives this post, and every post inside it (the one it reposts, the
    /// one it quotes, and theirs), the accounts tagged in its media, from
    /// `tagged` (by post id). After [`Tweet::attach_nested_quotes`], so that
    /// the post a quoted post quotes has its own.
    pub fn attach_tagged(&mut self, tagged: &HashMap<String, Vec<Tagged>>) {
        self.tagged = tagged.get(&self.id).cloned().unwrap_or_default();
        for inner in [&mut self.retweeted_tweet, &mut self.quoted_tweet]
            .into_iter()
            .flatten()
        {
            inner.attach_tagged(tagged);
        }
    }

    /// Gives this post, and every post inside it (the one it reposts, the
    /// one it quotes, and theirs), X's hashflags.
    pub fn attach_hashflags(&mut self, hashflags: &Hashflags) {
        self.hashflags = hashflags.clone();
        for inner in [&mut self.retweeted_tweet, &mut self.quoted_tweet]
            .into_iter()
            .flatten()
        {
            inner.attach_hashflags(hashflags);
        }
    }
}

/// What X says of a post's edits (its `edit_control`, whose keys twscrape
/// passes on as they are). X makes every edit a post of its own, with its own
/// id and date.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct EditControl {
    /// The post as first published, which X names only on an edit of it.
    pub initial_tweet_id: Option<String>,
}

/// A post's author. twscrape stands in a placeholder for an author X sent
/// without a profile: no picture, sometimes no name or handle.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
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
    /// The label X shows beside the account's name, such as the organization
    /// it belongs to, which twscrape leaves out: the bridge reads it off X's
    /// page ([`Tweet::attach_affiliations`]).
    #[serde(skip)]
    pub affiliation: Option<Affiliation>,
}

/// The label X shows beside an account's name, as the bridge reads it off
/// X's page (its `affiliations`, by user id; the `label` of X's
/// `affiliates_highlighted_label`). An account that belongs to a verified
/// organization is labelled with the organization.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Affiliation {
    /// What the label is for: `BusinessLabel` for an organization the
    /// account belongs to.
    #[serde(rename = "userLabelType", deserialize_with = "nullable")]
    pub kind: String,
    /// What it says: the organization's name, "Dexerto".
    #[serde(deserialize_with = "nullable")]
    pub description: String,
    /// Its picture: the organization's profile picture, 73 px wide.
    #[serde(deserialize_with = "nullable")]
    pub badge: AffiliationUrl,
    /// The link X gives it: `https://twitter.com/<handle>`, the
    /// organization's account.
    #[serde(deserialize_with = "nullable")]
    pub url: AffiliationUrl,
}

/// The address of an [`Affiliation`]'s picture, or of its account.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AffiliationUrl {
    #[serde(deserialize_with = "nullable")]
    pub url: String,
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

/// A post X can translate and sent no translation with, as `bridge.py` takes
/// it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Untranslated {
    pub id: String,
    /// The language X takes it to be in; empty where X names none.
    pub language: String,
}

/// X's own translation of a post's text, as the bridge reads it off X's page
/// (its `translations`, by post id; X's `data` of
/// `grok_translated_post_with_availability`): into the language twscrape
/// reads X in, English. X sends one with a post only when it has made it
/// already; the others are asked for ([`super::XApi::translate`]).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Translation {
    /// The text X displays of the post, translated: without the handles a
    /// reply starts with and without the link for its media, but with the
    /// `t.co` links the text itself holds.
    #[serde(deserialize_with = "nullable")]
    pub translation: String,
    /// The language X took the post to be written in (`zh`, `ja`).
    pub source_language: Option<String>,
    /// The language it translated into (`en`).
    pub destination_language: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub entities: TranslationEntities,
}

/// What X marks in a translated text. Only its links are read: the rest
/// (handles, hashtags) is found in the text as in any post's.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TranslationEntities {
    #[serde(deserialize_with = "nullable")]
    pub urls: Vec<TranslationUrl>,
}

/// A link in a translated text, under the names X's own entities have.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TranslationUrl {
    /// The `t.co` link standing for it in the text.
    #[serde(deserialize_with = "nullable")]
    pub url: String,
    /// Where it leads.
    pub expanded_url: Option<String>,
    /// How X displays it, e.g. `example.com/a…`.
    pub display_url: Option<String>,
}

/// An asset (a share, a fund, a currency) that a cashtag of a post names, as
/// the bridge reads it off X's page (its `stocks`, by post id): X marks the
/// cashtags it knows an asset by, and some words that are none
/// ([`super::stock`] tells them apart). What it trades at is not sent with a post
/// ([`super::XApi::stock`] asks).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Stock {
    /// X's id of the asset, which is its ticker symbol: `SPCX`.
    #[serde(deserialize_with = "nullable")]
    pub symbol: String,
    /// What it stands for: "SpaceX". X names no index (`SPX`) and no word it
    /// merely took for a cashtag.
    pub name: Option<String>,
}

/// What X says is disclosed about a post, as the bridge reads it off X's page
/// (its `disclosures`, by post id; X's `content_disclosure`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Disclosure {
    #[serde(rename = "ai_generated_disclosure", deserialize_with = "nullable")]
    pub ai: AiDisclosure,
    #[serde(rename = "advertising_disclosure", deserialize_with = "nullable")]
    pub advertising: AdvertisingDisclosure,
}

/// An account tagged in a post's media, as the bridge reads it off X's page
/// (its `tagged`, by post id). X tells no more of it with the post.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Tagged {
    #[serde(deserialize_with = "nullable")]
    pub name: String,
    #[serde(deserialize_with = "nullable")]
    pub screen_name: String,
}

/// X's "Made with AI": the author said so, or X read it off the media.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AiDisclosure {
    #[serde(deserialize_with = "nullable")]
    pub has_ai_generated_media: bool,
}

/// X's "Paid partnership".
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AdvertisingDisclosure {
    #[serde(deserialize_with = "nullable")]
    pub is_paid_promotion: bool,
}

/// A broadcast (video) or a Space (an audio room) that a post's card is for,
/// as the bridge tells it (its `broadcasts`, by post id): what X's card
/// holds, and what X says of it when asked. It is kept in a feed's saved
/// state while it has not ended ([`super::timeline`]), so it is written as it
/// is read.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Playing {
    pub kind: PlayingKind,
    /// X's id of the broadcast or the Space: `x.com/i/broadcasts/<id>`,
    /// `x.com/i/spaces/<id>`.
    #[serde(deserialize_with = "nullable")]
    pub id: String,
    /// The card's values as X sends them, by key: a string, a boolean, or a
    /// picture (`url`, `width`, `height`). A broadcast's card has its title,
    /// state, size, pictures, media key and who broadcasts it
    /// ([`PLAYING_CARD_KEYS`] are those Overlord reads); a Space's only its id.
    #[serde(deserialize_with = "nullable")]
    pub card: HashMap<String, Value>,
    /// What X says of it when asked; none when it could not be (X's rate
    /// limit, more Spaces than a poll asks for).
    #[serde(deserialize_with = "lenient")]
    pub info: Option<PlayingInfo>,
    /// Whose it is: the broadcaster's profile, or the Space's host; none when
    /// the bridge did not find it.
    #[serde(deserialize_with = "lenient")]
    pub user: Option<User>,
}

/// The card values [`Playing::card`] is read by; the others are dropped, so a
/// feed's saved state does not carry them.
pub const PLAYING_CARD_KEYS: [&str; 16] = [
    "card_url",
    "title",
    "broadcast_title",
    "broadcast_state",
    "broadcast_media_key",
    "broadcast_width",
    "broadcast_height",
    "broadcast_scheduled_start_time",
    "broadcaster_username",
    "broadcaster_display_name",
    "broadcast_thumbnail_original",
    "broadcast_thumbnail_x_large",
    "broadcast_thumbnail_large",
    "broadcast_thumbnail",
    "broadcast_pre_live_slate",
    "full_size_thumbnail_url",
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PlayingKind {
    /// A video broadcast.
    #[default]
    Broadcast,
    /// A Space: an audio room.
    Space,
}

/// What X says of a broadcast (`broadcasts/show`) or of a Space (the
/// metadata of `AudioSpaceById`), under one set of names: X's own differ
/// between the two, and both are read. Times are milliseconds since the
/// Unix epoch, which X sends as numbers or as strings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayingInfo {
    /// A broadcast's `NOT_STARTED`, `RUNNING` or `ENDED`; a Space's
    /// `NotStarted`, `Running`, `Ended`, `Canceled` or `TimedOut`.
    #[serde(deserialize_with = "nullable")]
    pub state: String,
    #[serde(alias = "status", deserialize_with = "nullable")]
    pub title: String,
    /// What it plays by ([`super::XApi::stream`]).
    #[serde(deserialize_with = "nullable")]
    pub media_key: String,
    /// Whether it can be played after it has ended.
    #[serde(
        alias = "available_for_replay",
        alias = "is_space_available_for_replay"
    )]
    pub replay: Option<bool>,
    #[serde(alias = "start_ms", alias = "started_at", deserialize_with = "number")]
    pub start: Option<i64>,
    #[serde(alias = "end_ms", alias = "ended_at", deserialize_with = "number")]
    pub end: Option<i64>,
    #[serde(
        alias = "scheduled_start_ms",
        alias = "scheduled_start",
        deserialize_with = "number"
    )]
    pub scheduled: Option<i64>,
    /// How many watch or listen now.
    #[serde(
        alias = "total_watching",
        alias = "total_live_listeners",
        deserialize_with = "number"
    )]
    pub watching: Option<i64>,
    /// How many have watched it, or listened to its replay.
    #[serde(
        alias = "total_watched",
        alias = "total_replay_watched",
        deserialize_with = "number"
    )]
    pub watched: Option<i64>,
    #[serde(deserialize_with = "number")]
    pub width: Option<i64>,
    #[serde(deserialize_with = "number")]
    pub height: Option<i64>,
}

/// Where a broadcast or a Space stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayingState {
    /// Announced, not started.
    Scheduled,
    Live,
    /// Over: ended, or called off.
    Ended,
    /// X did not say, or said something Overlord does not know.
    Unknown,
}

impl Playing {
    /// Where it stands: by what X said when asked, else by its card.
    pub fn state(&self) -> PlayingState {
        let told = self.info.as_ref().map(|info| info.state.as_str());
        let state = told
            .filter(|state| !state.is_empty())
            .or_else(|| self.card.get("broadcast_state")?.as_str())
            .unwrap_or_default();
        match state.replace('_', "").to_ascii_lowercase().as_str() {
            "notstarted" | "scheduled" | "prelive" => PlayingState::Scheduled,
            "running" | "live" => PlayingState::Live,
            "ended" | "timedout" | "canceled" | "cancelled" => PlayingState::Ended,
            _ => PlayingState::Unknown,
        }
    }

    /// Whether it is a Space X has not told of: its card gives its id alone,
    /// so nothing shows for it until X has been asked, which a read does
    /// for the Spaces of its newest posts and later polls do for the rest.
    pub fn untold(&self) -> bool {
        self.kind == PlayingKind::Space && self.info.is_none()
    }

    /// Makes its state unknown: for one stored as live or scheduled that is
    /// asked about no longer, and must not say so for good.
    pub fn forget_state(&mut self) {
        self.info.get_or_insert_with(PlayingInfo::default).state = "unknown".into();
    }
}

/// Reads a number that X sends as one or as a string of one; anything else is
/// none.
fn number<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(match Value::deserialize(deserializer)? {
        Value::Number(number) => number.as_i64().or(number.as_f64().map(|n| n as i64)),
        Value::String(text) => text.trim().parse().ok(),
        _ => None,
    })
}

/// Reads a list of pictures, each one that is no picture as none: one odd
/// entry must not cost the others, nor move them to another choice.
fn pictures<'de, D>(deserializer: D) -> Result<Vec<Option<Photo>>, D::Error>
where
    D: Deserializer<'de>,
{
    let entries: Vec<Value> = nullable(deserializer)?;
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
            "editControl": {
                "edit_tweet_ids": ["1889999999999999999", "1890000000000000001"],
                "editable_until_msecs": "1796121000000", "edits_remaining": "4",
                "is_edit_eligible": true, "initial_tweet_id": "1889999999999999999"
            },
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
        assert_eq!(
            tweet.edit_control.unwrap().initial_tweet_id.as_deref(),
            Some("1889999999999999999")
        );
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

    #[test]
    fn reads_what_x_says_of_a_broadcast_and_of_a_space() {
        // A broadcast's record, and a Space's metadata: one set of names.
        let broadcast: PlayingInfo = serde_json::from_value(json!({
            "state": "ENDED", "status": "Launch day", "media_key": "28_1",
            "available_for_replay": true, "start_ms": 1797863400000i64, "end_ms": "1797871787000",
            "total_watching": "31172", "total_watched": "38627", "width": 1920, "height": 1080
        }))
        .unwrap();
        assert_eq!(broadcast.title, "Launch day");
        assert_eq!(broadcast.replay, Some(true));
        assert_eq!(broadcast.start, Some(1_797_863_400_000));
        assert_eq!(broadcast.end, Some(1_797_871_787_000));
        assert_eq!(broadcast.watched, Some(38_627));
        let space: PlayingInfo = serde_json::from_value(json!({
            "state": "Running", "title": null, "media_key": "28_2",
            "is_space_available_for_replay": false, "started_at": 1797933560391i64,
            "ended_at": null, "scheduled_start": "soon", "total_live_listeners": 12
        }))
        .unwrap();
        assert_eq!(space.title, "");
        assert_eq!(space.replay, Some(false));
        assert_eq!(space.start, Some(1_797_933_560_391));
        assert_eq!((space.end, space.scheduled), (None, None));
        assert_eq!(space.watching, Some(12));
        // It is written as it is read: a feed keeps it in its saved state.
        let saved = serde_json::to_value(&broadcast).unwrap();
        assert_eq!(
            serde_json::from_value::<PlayingInfo>(saved).unwrap(),
            broadcast
        );

        let playing =
            |value: serde_json::Value| -> Playing { serde_json::from_value(value).unwrap() };
        let state = |value| playing(value).state();
        assert_eq!(
            state(json!({"info": {"state": "RUNNING"}})),
            PlayingState::Live
        );
        assert_eq!(
            state(json!({"info": {"state": "NotStarted"}})),
            PlayingState::Scheduled
        );
        assert_eq!(
            state(json!({"info": {"state": "TimedOut"}})),
            PlayingState::Ended
        );
        // Without a record, the card's.
        let card = json!({"card": {"broadcast_state": "NOT_STARTED"}, "info": null});
        assert_eq!(state(card.clone()), PlayingState::Scheduled);
        assert_eq!(
            state(json!({"kind": "space", "id": "1"})),
            PlayingState::Unknown
        );
        // A record that cannot be read is none, and costs no card.
        let odd =
            playing(json!({"id": "1", "card": {"broadcast_state": "ENDED"}, "info": 7, "user": 7}));
        assert_eq!((odd.info.clone(), odd.user.clone()), (None, None));
        assert_eq!(odd.state(), PlayingState::Ended);

        let mut live = playing(json!({"card": {"broadcast_state": "RUNNING"}}));
        live.forget_state();
        assert_eq!(live.state(), PlayingState::Unknown);
        let saved = serde_json::to_value(&live).unwrap();
        assert_eq!(serde_json::from_value::<Playing>(saved).unwrap(), live);
    }

    #[test]
    fn a_broadcast_goes_to_the_post_its_card_is_on() {
        let mut tweet: Tweet = serde_json::from_value(json!({
            "id_str": "1",
            "retweetedTweet": {"id_str": "2", "quotedTweet": {"id_str": "3"}},
            "quotedTweet": {"id_str": "4"}
        }))
        .unwrap();
        let of = |id: &str| Playing {
            id: id.into(),
            ..Playing::default()
        };
        let playing = HashMap::from([("3".to_owned(), of("a")), ("4".to_owned(), of("b"))]);
        tweet.attach_playing(&playing);
        assert_eq!(tweet.playing, None);
        let reposted = tweet.retweeted_tweet.as_deref().unwrap();
        assert_eq!(reposted.playing, None);
        assert_eq!(
            reposted.quoted_tweet.as_deref().unwrap().playing,
            Some(of("a"))
        );
        assert_eq!(
            tweet.quoted_tweet.as_deref().unwrap().playing,
            Some(of("b"))
        );
    }

    #[test]
    fn a_translation_goes_to_the_post_it_is_of() {
        // As X sends it: more keys than are read, and some of them null.
        let read =
            |value: serde_json::Value| -> Translation { serde_json::from_value(value).unwrap() };
        let whole = read(json!({
            "translation": "Read https://t.co/abc",
            "source_language": "ja",
            "destination_language": "en",
            "associated_data": {},
            "entities": {
                "hashtags": [], "symbols": [], "user_mentions": [],
                "urls": [{
                    "url": "https://t.co/abc", "expanded_url": "https://example.com/a",
                    "display_url": "example.com/a", "indices": [5, 28]
                }]
            }
        }));
        assert_eq!(whole.translation, "Read https://t.co/abc");
        assert_eq!(whole.source_language.as_deref(), Some("ja"));
        assert_eq!(whole.destination_language.as_deref(), Some("en"));
        assert_eq!(
            whole.entities.urls,
            [TranslationUrl {
                url: "https://t.co/abc".into(),
                expanded_url: Some("https://example.com/a".into()),
                display_url: Some("example.com/a".into()),
            }]
        );
        let bare = read(json!({"translation": "Hello", "source_language": null, "entities": null}));
        assert_eq!(bare.source_language, None);
        assert!(bare.entities.urls.is_empty());

        let of = |text: &str| Translation {
            translation: text.into(),
            ..Translation::default()
        };
        let mut tweet: Tweet = serde_json::from_value(json!({
            "id_str": "1",
            "retweetedTweet": {"id_str": "2", "quotedTweet": {
                "id_str": "3", "quotedTweet": {"id_str": "5"}
            }},
            "quotedTweet": {"id_str": "4"}
        }))
        .unwrap();
        let translations = HashMap::from([
            ("1".to_owned(), of("one")),
            ("3".to_owned(), of("three")),
            ("5".to_owned(), of("five")),
        ]);
        tweet.attach_translations(&translations);
        assert_eq!(tweet.translation, Some(of("one")));
        assert_eq!(tweet.quoted_tweet.as_deref().unwrap().translation, None);
        let reposted = tweet.retweeted_tweet.as_deref().unwrap();
        assert_eq!(reposted.translation, None);
        let quoted = reposted.quoted_tweet.as_deref().unwrap();
        assert_eq!(quoted.translation, Some(of("three")));
        assert_eq!(
            quoted.quoted_tweet.as_deref().unwrap().translation,
            Some(of("five"))
        );
        // A read that finds none takes the one a post had.
        tweet.attach_translations(&HashMap::new());
        assert_eq!(tweet.translation, None);
    }

    #[test]
    fn reads_an_accounts_label_and_gives_it_to_its_posts() {
        // X's label, as the bridge passes it on.
        let label: Affiliation = serde_json::from_value(json!({
            "userLabelType": "BusinessLabel",
            "description": "Dexerto",
            "badge": {"url": "https://pbs.twimg.com/profile_images/1/d_bigger.jpg"},
            "url": {"url": "https://twitter.com/Dexerto", "urlType": "DeepLink"}
        }))
        .unwrap();
        assert_eq!(label.kind, "BusinessLabel");
        assert_eq!(label.description, "Dexerto");
        assert_eq!(
            label.badge.url,
            "https://pbs.twimg.com/profile_images/1/d_bigger.jpg"
        );
        assert_eq!(label.url.url, "https://twitter.com/Dexerto");
        // One that says nothing reads as nothing.
        let bare: Affiliation = serde_json::from_value(
            json!({"userLabelType": null, "description": null, "badge": null, "url": null}),
        )
        .unwrap();
        assert_eq!(bare, Affiliation::default());

        let mut tweet: Tweet = serde_json::from_value(json!({
            "id_str": "1", "user": {"id_str": "10"},
            "retweetedTweet": {"id_str": "2", "user": {"id_str": "20"}, "quotedTweet": {
                "id_str": "3", "user": {"id_str": "30"},
                "quotedTweet": {"id_str": "5", "user": {"id_str": "10"}}
            }},
            "quotedTweet": {"id_str": "4", "user": {"id_str": "40"}}
        }))
        .unwrap();
        let affiliations = HashMap::from([
            ("10".to_owned(), label.clone()),
            ("30".to_owned(), bare.clone()),
        ]);
        tweet.attach_affiliations(&affiliations);
        assert_eq!(tweet.user.affiliation, Some(label.clone()));
        assert_eq!(
            tweet.quoted_tweet.as_deref().unwrap().user.affiliation,
            None
        );
        let reposted = tweet.retweeted_tweet.as_deref().unwrap();
        assert_eq!(reposted.user.affiliation, None);
        let quoted = reposted.quoted_tweet.as_deref().unwrap();
        assert_eq!(quoted.user.affiliation, Some(bare));
        // The same account, wherever it wrote.
        assert_eq!(
            quoted.quoted_tweet.as_deref().unwrap().user.affiliation,
            Some(label)
        );
        // A read that finds none takes the one an account had.
        tweet.attach_affiliations(&HashMap::new());
        assert_eq!(tweet.user.affiliation, None);
    }
}
