//! [`XPost`], the payload of every X source, and how a twscrape [`Tweet`]
//! becomes one. The web renderer is `web/src/lib/sources/x/XItem.svelte`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{
    article::article_text,
    image::original,
    parent::status_id,
    profile::x_handle,
    stock, stream,
    text::{TextContext, feed_text, with_emails},
    tweet::{
        Affiliation, Card, Media, Photo, Playing, PlayingKind, PlayingState, PollCard, SummaryCard,
        TextLink, Tweet, User, UserRef,
    },
};
use crate::sources::{
    FeedAnimation, FeedBadge, FeedBadgeIcon, FeedBadgeTone, FeedDisclosure, FeedDisclosureKind,
    FeedImage, FeedLinkPreview, FeedMedia, FeedPoll, FeedPollOption, FeedQuote, FeedQuoteKind,
    FeedQuoteUnavailable, FeedReply, FeedRepost, FeedStock, FeedText, FeedTranslation, FeedUser,
    FeedVideo, MAX_MEDIA, MAX_QUOTE_TEXT, NewItem,
};

/// A post on X. For a repost it is the original post, with `repost` naming
/// who reposted it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct XPost {
    pub author: FeedUser,
    /// The post on x.com: a click on the post, or its timestamp, opens it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
    /// The post's edit history on x.com, on a post that was edited: a pencil
    /// at the end of the author line opens it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub edit_history: Option<String>,
    /// Whether the post was deleted on X since it was read: the feed keeps it
    /// as it was, with a red border and a trash can on its author line. A
    /// repost goes by the original.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub deleted: bool,
    /// Who reposted the post into the results, shown above it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repost: Option<FeedRepost>,
    /// Whom the post replies to, shown above it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reply: Option<FeedReply>,
    /// The post's text, with its links, handles and hashtags as links. Absent
    /// on a post that is only media, a quote or a card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub body: Option<FeedText>,
    /// X's own translation of the text into English, where X sent one with
    /// the post: shown in the text's place, which a button brings back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub translation: Option<FeedTranslation>,
    /// The language of a post that X can translate and has not yet: a feed
    /// asks for the translation once the post is stored, and a parent post's
    /// preview does while this is there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub untranslated: Option<String>,
    /// The post's pictures, videos and GIFs (as videos), in that order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<FeedMedia>>")]
    pub media: Vec<FeedMedia>,
    /// The accounts the author tagged in the post's pictures and videos.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<FeedUser>>")]
    pub tagged: Vec<FeedUser>,
    /// What X says is disclosed about the post: "Made with AI", "Paid
    /// partnership".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<FeedDisclosure>>")]
    pub disclosures: Vec<FeedDisclosure>,
    /// The post this one quotes (with the post that one quotes, once the
    /// bridge has found it), the X Article it publishes (which has a title),
    /// or the broadcast or the Space its card is for (which has a `kind`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quote: Option<FeedQuote>,
    /// X's card for the page the post links to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub link_preview: Option<FeedLinkPreview>,
    /// The post's poll, with the pictures of its choices and when voting
    /// ends, where X gives them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub poll: Option<FeedPoll>,
    /// The asset the first cashtag X knows one by names, as a stock card:
    /// its name and ticker, and its price when the card is shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stock: Option<FeedStock>,
    /// What the likes play in place of X's usual animation, while a campaign
    /// whose word or phrase is in the post's text runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub like_animation: Option<FeedAnimation>,
    pub metrics: XMetrics,
}

/// A post's counts, as of the last time a search returned it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct XMetrics {
    #[ts(type = "number")]
    pub replies: u64,
    #[ts(type = "number")]
    pub reposts: u64,
    #[ts(type = "number")]
    pub quotes: u64,
    #[ts(type = "number")]
    pub likes: u64,
    #[ts(type = "number")]
    pub bookmarks: u64,
    /// Absent when X does not report views (old posts).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub views: Option<u64>,
}

/// The feed item for `tweet`, or `None` for one without an id or a date.
pub fn item(tweet: &Tweet) -> Option<NewItem> {
    if tweet.id.is_empty() {
        return None;
    }
    Some(NewItem {
        external_id: tweet.id.clone(),
        published_at: tweet.date?,
        payload: serde_json::to_value(post(tweet)).ok()?,
    })
}

pub fn post(tweet: &Tweet) -> XPost {
    // A repost shows the original post; X sends the repost itself as "RT @...".
    let shown = tweet.retweeted_tweet.as_deref().unwrap_or(tweet);
    let repost = tweet.retweeted_tweet.as_ref().map(|_| {
        let repost = FeedRepost::new([user(&tweet.user)]);
        match http(&tweet.url) {
            Some(url) => repost.url(url),
            None => repost,
        }
    });

    // An article takes the quote's place: posts that publish one quote nothing.
    let article = article(shown);
    let (quote, quote_link) = match article {
        Some(_) => (article, article_link(shown)),
        None => (quote(shown), quote_link(shown)),
    };
    // A broadcast or a Space, which a post has in place of a quote.
    let (quote, quote_link) = match quote {
        Some(_) => (quote, quote_link),
        None => (playing(shown), playing_link(shown)),
    };
    let (link_preview, card_link) = match &shown.card {
        Some(Card::Summary(card)) => link_preview(card, shown),
        _ => (None, None),
    };
    let mut hidden: Vec<&str> = media_links(&shown.media);
    hidden.extend(quote_link);
    hidden.extend(card_link);
    let body = text(shown, &hidden);
    let translation = translation(shown, &hidden, body.as_ref());
    let untranslated = body.as_ref().and(shown.untranslated.clone());

    XPost {
        author: user(&shown.user),
        url: http(&shown.url),
        edit_history: edit_history(shown),
        deleted: false,
        repost,
        reply: reply(shown),
        body,
        translation,
        untranslated,
        media: post_media(shown),
        tagged: tagged(shown),
        disclosures: disclosures(shown),
        quote,
        link_preview,
        poll: match &shown.card {
            Some(Card::Poll(card)) => poll(card),
            _ => None,
        },
        stock: stock::card(&shown.stocks, &shown.raw_content),
        like_animation: shown.hashflags.like_animation(&shown.raw_content),
        metrics: XMetrics {
            replies: shown.reply_count,
            reposts: shown.retweet_count,
            quotes: shown.quote_count,
            likes: shown.like_count,
            bookmarks: shown.bookmarked_count,
            views: shown.view_count,
        },
    }
}

/// The id of the post that the stored post `payload` shows: a repost's is the
/// original's.
pub(super) fn shown_id(payload: &Value) -> Option<&str> {
    status_id(payload.get("url")?.as_str()?)
}

/// Whether the stored post `payload` is marked as deleted.
pub(super) fn is_deleted(payload: &Value) -> bool {
    payload.get("deleted") == Some(&true.into())
}

/// Marks the stored post `payload` as deleted, or as there again. Whether that
/// changed it.
pub(super) fn set_deleted(payload: &mut Value, deleted: bool) -> bool {
    let Some(fields) = payload.as_object_mut() else {
        return false;
    };
    if deleted {
        fields.insert("deleted".into(), true.into()) != Some(true.into())
    } else {
        fields.remove("deleted").is_some()
    }
}

/// Gives the stored post `payload` the translations that `tweet`, the post it
/// was made from, has got since: its own, and those of the posts it quotes.
/// The rest of it stays as stored, which may be newer. Whether it changed.
pub(super) fn translate_stored(payload: &mut Value, tweet: &Tweet) -> bool {
    let Ok(mut fresh) = serde_json::to_value(post(tweet)) else {
        return false;
    };
    let mut changed = false;
    if fresh.get("untranslated").is_none()
        && let Some(fields) = payload.as_object_mut()
    {
        changed = fields.remove("untranslated").is_some();
    }
    let (mut stored, mut fresh) = (payload, &mut fresh);
    loop {
        let made = fresh["translation"].take();
        if made.is_object() && stored.get("translation").is_none_or(|held| *held != made) {
            stored["translation"] = made;
            changed = true;
        }
        let (Some(inside), Some(inner)) = (stored.get_mut("quote"), fresh.get_mut("quote")) else {
            return changed;
        };
        // What it shows inside it now may be another (a Space told of since).
        if !inside.is_object() || inside.get("url") != inner.get("url") {
            return changed;
        }
        (stored, fresh) = (inside, inner);
    }
}

/// The page of `tweet`'s versions on x.com, when it is an edit of an earlier
/// one.
fn edit_history(tweet: &Tweet) -> Option<String> {
    let initial = tweet.edit_control.as_ref()?.initial_tweet_id.as_deref()?;
    if initial.is_empty() || initial == tweet.id {
        return None;
    }
    Some(format!("{}/history", http(&tweet.url)?))
}

fn text(tweet: &Tweet, hidden: &[&str]) -> Option<FeedText> {
    // Only a reply's leading handles are named elsewhere (the "Replying to"
    // line); any other post shows the ones it starts with.
    let display_start = parent_id(tweet)
        .and(tweet.display_text_range.as_ref())
        .and_then(|range| range.first().copied())
        .unwrap_or(0);
    feed_text(
        &tweet.raw_content,
        TextContext {
            links: &tweet.links,
            hidden,
            display_start,
            hashflags: Some(&tweet.hashflags),
        },
    )
}

/// X's translation of `tweet`'s text, read as the text is (`hidden` as for
/// [`text`], which gave `original`). None when X sent none, when the post
/// shows no text, when nothing shows of the translation, or when it is none:
/// into the language X took the post to be in, or saying what the text does.
fn translation(
    tweet: &Tweet,
    hidden: &[&str],
    original: Option<&FeedText>,
) -> Option<FeedTranslation> {
    let found = tweet.translation.as_ref()?;
    let original = original?;
    let language = |code: &Option<String>| code.as_deref().map(str::to_ascii_lowercase);
    let from = language(&found.source_language);
    if from.is_some() && from == language(&found.destination_language) {
        return None;
    }
    // X names the links of the translated text itself; the post's own stand
    // in for any it leaves out, being the same `t.co` addresses.
    let mut links: Vec<TextLink> = found
        .entities
        .urls
        .iter()
        .filter_map(|link| {
            Some(TextLink {
                url: http(link.expanded_url.as_deref()?)?,
                text: link.display_url.clone(),
                tcourl: Some(link.url.clone()).filter(|url| !url.is_empty()),
            })
        })
        .collect();
    links.extend(tweet.links.iter().cloned());
    let text = feed_text(
        &found.translation,
        TextContext {
            links: &links,
            hidden,
            // X translates the text it displays: the handles a reply starts
            // with are not in it, and the ones it keeps are the text's own.
            display_start: 0,
            hashflags: Some(&tweet.hashflags),
        },
    )?;
    if &text == original {
        return None;
    }
    let translation = FeedTranslation::new(text);
    Some(match found.source_language.as_deref() {
        Some(code) => translation.source_language(code),
        None => translation,
    })
}

/// The accounts tagged in `tweet`'s media. X tells their names and handles
/// alone, so they have no picture and no badges.
fn tagged(tweet: &Tweet) -> Vec<FeedUser> {
    tweet
        .tagged
        .iter()
        .filter(|tag| !tag.screen_name.is_empty())
        .map(|tag| {
            person(&tag.name, &tag.screen_name).url(format!("https://x.com/{}", tag.screen_name))
        })
        .collect()
}

/// What X says is disclosed about `tweet`, in the words X's own client shows.
fn disclosures(tweet: &Tweet) -> Vec<FeedDisclosure> {
    let Some(told) = &tweet.disclosure else {
        return Vec::new();
    };
    let ai = told.ai.has_ai_generated_media;
    let paid = told.advertising.is_paid_promotion;
    [
        ai.then(|| FeedDisclosure::new("Made with AI").kind(FeedDisclosureKind::Ai)),
        paid.then(|| FeedDisclosure::new("Paid partnership").kind(FeedDisclosureKind::Paid)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// A post's author, or a reposter. twscrape's placeholder for an author X
/// sent without a profile has no picture and maybe no name.
pub(super) fn user(user: &User) -> FeedUser {
    let mut out = person(&user.displayname, &user.username);
    if let Some(avatar) = avatar(&user.profile_image_url) {
        out = out.avatar(avatar);
    }
    if let Some(url) = http(&user.url) {
        out = out.url(url);
    }
    out.badges(badges(user))
}

/// Someone X names. One without a display name has an empty `name`, not their
/// handle in its place: many accounts' name is their handle, and the web app
/// must tell the two apart.
fn person(name: &str, handle: &str) -> FeedUser {
    match (name.trim(), handle) {
        ("", "") => FeedUser::new("Unknown"),
        (name, "") => FeedUser::new(name),
        (name, handle) => FeedUser::new(name).handle(handle),
    }
}

/// The sizes X keeps a profile picture in, each named by a suffix of the
/// file's name: 48 px (what X gives of an account), 73 px (what it gives of
/// the organization an account belongs to), 24, 96, 128, 200 and 400 px.
const AVATAR_SIZES: [&str; 7] = [
    "_normal",
    "_bigger",
    "_mini",
    "_x96",
    "_reasonably_small",
    "_200x200",
    "_400x400",
];

/// X's avatar of some size (its 48 px `_normal`, mostly) as the picture the
/// account uploaded: the same address without the size's suffix. (X answers
/// 404 to `name=orig` on a profile picture, so `original` leaves these
/// alone.)
fn avatar(url: &str) -> Option<String> {
    let url = http(url)?;
    let sized = AVATAR_SIZES.iter().find_map(|size| {
        let (start, end) = url.rsplit_once(size)?;
        (end.is_empty() || end.starts_with('.')).then(|| format!("{start}{end}"))
    });
    Some(sized.unwrap_or(url))
}

fn badges(user: &User) -> Vec<FeedBadge> {
    let mut badges = Vec::new();
    match user.blue_type.as_deref() {
        Some("Business") => badges.push(
            FeedBadge::new("Verified organization")
                .icon(FeedBadgeIcon::Check)
                .tone(FeedBadgeTone::Warning),
        ),
        Some("Government") => {
            badges.push(FeedBadge::new("Government account").icon(FeedBadgeIcon::Check))
        }
        _ if user.blue == Some(true) => badges.push(FeedBadge::verified()),
        _ => {}
    }
    badges.extend(user.affiliation.as_ref().and_then(organization));
    if user.protected == Some(true) {
        badges.push(FeedBadge::new("Protected account").icon(FeedBadgeIcon::Lock));
    }
    badges
}

/// The organization an account belongs to, as a badge after its check: the
/// organization's name, its profile picture as it uploaded it and, where X
/// links to it, its account. X labels such an account `BusinessLabel`; a label
/// for anything else is no badge, and neither is one without a name or a
/// picture.
fn organization(label: &Affiliation) -> Option<FeedBadge> {
    let name = label.description.trim();
    if label.kind != "BusinessLabel" || name.is_empty() {
        return None;
    }
    let picture = avatar(&label.badge.url).filter(|url| url.starts_with("https://"))?;
    let badge = FeedBadge::new(name).image(picture);
    Some(match account_at(&label.url.url) {
        Some(handle) => badge.account(handle, format!("https://x.com/{handle}")),
        None => badge,
    })
}

/// The handle of the account whose page `url` is, on X under either of its
/// names: `https://twitter.com/<handle>`.
fn account_at(url: &str) -> Option<&str> {
    ["https://twitter.com/", "https://x.com/"]
        .iter()
        .find_map(|site| url.strip_prefix(site))
        .and_then(x_handle)
}

/// The post `tweet` replies to. X also names a user as replied to
/// (`in_reply_to_user`) on a post that only starts with their `@handle`: with
/// no parent post, that is a mention, not a reply.
fn parent_id(tweet: &Tweet) -> Option<&str> {
    tweet
        .in_reply_to_tweet_id_str
        .as_deref()
        .filter(|id| !id.is_empty())
}

fn reply(tweet: &Tweet) -> Option<FeedReply> {
    let parent = parent_id(tweet)?;
    let UserRef {
        username,
        displayname,
        profile,
        ..
    } = tweet.in_reply_to_user.as_ref()?;
    if username.is_empty() && displayname.trim().is_empty() {
        return None;
    }
    let mut to = person(displayname, username);
    if let Some(avatar) = profile
        .as_ref()
        .and_then(|user| avatar(&user.profile_image_url))
    {
        to = to.avatar(avatar);
    }
    if !username.is_empty() {
        to = to.url(format!("https://x.com/{username}"));
    }
    // The parent post's author's handle in the path spares a redirect from /i/status.
    let path = if username.is_empty() { "i" } else { username };
    Some(FeedReply::new([to]).url(format!("https://x.com/{path}/status/{parent}")))
}

/// `photo` as a picture at its original size, with that size when X gives it;
/// none without an `http(s)` address.
fn picture(photo: &Photo) -> Option<FeedImage> {
    let image = FeedImage::new(original(&http(&photo.url)?));
    Some(match (photo.width, photo.height) {
        (Some(width), Some(height)) => image.size(width, height),
        _ => image,
    })
}

/// A post's pictures and videos. X marks a post as sensitive, not each of
/// them, so all of such a post's are explicit; a post inside it goes by its
/// own mark.
fn post_media(tweet: &Tweet) -> Vec<FeedMedia> {
    let explicit = tweet.possibly_sensitive == Some(true);
    media(&tweet.media)
        .into_iter()
        .map(|item| item.explicit(explicit))
        .collect()
}

fn media(media: &Media) -> Vec<FeedMedia> {
    let photos = media.photos.iter().filter_map(|photo| {
        let image = picture(photo)?;
        Some(FeedMedia::from(match alt(&photo.alt_text) {
            Some(alt) => image.alt(alt),
            None => image,
        }))
    });
    let videos = media.videos.iter().filter_map(|video| {
        // The best file X has: the MP4 of the highest bitrate (the playlists are
        // HLS, which is played only as a stream).
        let best = video
            .variants
            .iter()
            .filter(|variant| variant.content_type == "video/mp4" && http(&variant.url).is_some())
            .max_by_key(|variant| variant.bitrate)?;
        let mut out = clip(
            &best.url,
            &video.thumbnail_url,
            (video.width, video.height),
            &video.alt_text,
        );
        if video.duration > 0 {
            out = out.duration(video.duration as f64 / 1000.0);
        }
        Some(FeedMedia::from(out))
    });
    let animated = media.animated.iter().filter_map(|gif| {
        http(&gif.video_url)?;
        // X serves GIFs as MP4s; they loop as GIFs do.
        Some(FeedMedia::from(
            clip(
                &gif.video_url,
                &gif.thumbnail_url,
                (gif.width, gif.height),
                &gif.alt_text,
            )
            .looped(true),
        ))
    });
    photos
        .chain(videos)
        .chain(animated)
        .take(MAX_MEDIA)
        .collect()
}

fn clip(
    url: &str,
    poster: &str,
    size: (Option<u32>, Option<u32>),
    alt_text: &Option<String>,
) -> FeedVideo {
    let mut video = FeedVideo::new(url);
    if let Some(poster) = http(poster) {
        video = video.poster(original(&poster));
    }
    sized(video, size, alt_text)
}

fn sized(
    mut video: FeedVideo,
    size: (Option<u32>, Option<u32>),
    alt_text: &Option<String>,
) -> FeedVideo {
    if let (Some(width), Some(height)) = size {
        video = video.size(width, height);
    }
    match alt(alt_text) {
        Some(alt) => video.alt(alt),
        None => video,
    }
}

fn alt(text: &Option<String>) -> Option<&str> {
    text.as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

/// The `t.co` links X appends to the text for the post's media.
fn media_links(media: &Media) -> Vec<&str> {
    let photos = media.photos.iter().map(|photo| &photo.short_url);
    let videos = media.videos.iter().map(|video| &video.short_url);
    let animated = media.animated.iter().map(|gif| &gif.short_url);
    photos
        .chain(videos)
        .chain(animated)
        .filter_map(|url| url.as_deref())
        .filter(|url| !url.is_empty())
        .collect()
}

/// The `t.co` link X appends to the text for the quoted post.
fn quote_link(tweet: &Tweet) -> Option<&str> {
    let id = tweet
        .quoted_tweet_id_str
        .as_deref()
        .filter(|id| !id.is_empty())?;
    let suffix = format!("/status/{id}");
    tweet
        .links
        .iter()
        .find(|link| {
            let path = link.url.split(['?', '#']).next().unwrap_or_default();
            path.ends_with(&suffix)
        })
        .and_then(|link| link.tcourl.as_deref())
}

/// The `t.co` link X puts in the text for the article the post publishes.
fn article_link(tweet: &Tweet) -> Option<&str> {
    let id = tweet.article.as_ref()?.id.as_str();
    let suffix = format!("/article/{id}");
    tweet
        .links
        .iter()
        .find(|link| {
            let path = link.url.split(['?', '#']).next().unwrap_or_default();
            !id.is_empty() && path.ends_with(&suffix)
        })
        .and_then(|link| link.tcourl.as_deref())
}

/// The X Article `tweet` publishes, as a quote with a title: its cover, its
/// title and the start of its text (formatted, else X's plain preview).
fn article(tweet: &Tweet) -> Option<FeedQuote> {
    let article = tweet.article.as_ref()?;
    let title = filled(&article.title);
    let text = article
        .content_state
        .as_ref()
        .and_then(|state| article_text(state, MAX_QUOTE_TEXT, &tweet.hashflags))
        .or_else(|| filled(&article.preview_text).map(with_emails));
    let cover = article.cover_media.as_ref().and_then(|cover| {
        let info = &cover.media_info;
        let image = FeedImage::new(original(&http(&info.original_img_url)?));
        Some(match (info.original_img_width, info.original_img_height) {
            (Some(width), Some(height)) => image.size(width, height),
            _ => image,
        })
    });
    if title.is_none() && text.is_none() && cover.is_none() {
        return None;
    }

    let mut quote = FeedQuote::new(user(&tweet.user)).media(cover.map(FeedMedia::from));
    if let Some(at) = article.published_at.or(tweet.date) {
        quote = quote.published_at(at);
    }
    if let Some(title) = title {
        quote = quote.title(title);
    }
    if let Some(text) = text {
        quote = quote.text(text);
    }
    // The post's own page, which shows the article. The article's id is not the
    // post's, and X finds nothing at `/<handle>/article/<article id>`.
    if let Some(url) = http(&tweet.url) {
        quote = quote.url(url);
    }
    Some(quote)
}

fn quote(tweet: &Tweet) -> Option<FeedQuote> {
    let Some(quoted) = tweet.quoted_tweet.as_deref() else {
        // X names the quoted post but did not send it: deleted, private, ...
        let id = tweet
            .quoted_tweet_id_str
            .as_deref()
            .filter(|id| !id.is_empty())?;
        return Some(
            FeedQuote::unavailable(FeedQuoteUnavailable::Unknown)
                .url(format!("https://x.com/i/status/{id}")),
        );
    };
    // A quoted post that publishes an article shows the article, which quotes
    // nothing.
    if let Some(article) = article(quoted) {
        return Some(article.disclosures(disclosures(quoted)));
    }
    // The post the quoted one quotes in turn, which the bridge finds (X
    // names it by its id alone) unless it could not. As deep as quotes show.
    // A quoted post's broadcast or Space shows in the same place.
    let (inner, inner_link) = match quoted.quoted_tweet.as_deref() {
        Some(nested) => (
            Some(match article(nested) {
                Some(article) => article.disclosures(disclosures(nested)),
                None => quoted_post(nested, None),
            }),
            None,
        ),
        None => (playing(quoted), playing_link(quoted)),
    };
    let quote = quoted_post(quoted, inner_link);
    Some(match inner {
        Some(inner) => quote.quote(inner),
        None => quote,
    })
}

/// `quoted`, a post X sent inside another, as a quote without one of its own.
/// `shown` is the `t.co` link in its text for what shows inside it instead.
fn quoted_post(quoted: &Tweet, shown: Option<&str>) -> FeedQuote {
    let mut hidden = media_links(&quoted.media);
    // The post it quotes shows inside it or not at all: never as a link in
    // its text.
    hidden.extend(quote_link(quoted));
    hidden.extend(shown);
    let mut quote = FeedQuote::new(user(&quoted.user))
        .media(post_media(quoted))
        .tagged(tagged(quoted))
        .disclosures(disclosures(quoted));
    if let Some(at) = quoted.date {
        quote = quote.published_at(at);
    }
    let body = text(quoted, &hidden);
    if let Some(translation) = translation(quoted, &hidden, body.as_ref()) {
        quote = quote.translation(translation);
    }
    if let Some(text) = body {
        quote = quote.text(text);
    }
    if let Some(url) = http(&quoted.url) {
        quote = quote.url(url);
    }
    quote
}

/// The broadcast or the Space `tweet`'s card is for, as a quote.
fn playing(tweet: &Tweet) -> Option<FeedQuote> {
    tweet.playing.as_ref().and_then(playing_quote)
}

/// The `t.co` link in `tweet`'s text for the broadcast or the Space shown in
/// its place; none when none shows.
fn playing_link(tweet: &Tweet) -> Option<&str> {
    let playing = tweet.playing.as_ref()?;
    playing_quote(playing)?;
    let suffix = format!("/{}", playing.id);
    let named = tweet.links.iter().find(|link| {
        let path = link.url.split(['?', '#']).next().unwrap_or_default();
        path.ends_with(&suffix)
    });
    named
        .and_then(|link| link.tcourl.as_deref())
        .or_else(|| playing.card.get("card_url")?.as_str())
        .filter(|link| !link.is_empty())
}

/// The broadcast or the Space of `tweet` that [`post`] shows (its own, or
/// that of the post it quotes) while it has not ended, or would show once X
/// has told of it ([`Playing::untold`]): what a feed asks about again, so
/// that its stored post does not call it live for good, nor keep a bare link
/// to a Space ([`super::timeline`]).
pub(super) fn unfinished(tweet: &Tweet) -> Option<&Playing> {
    let shown = tweet.retweeted_tweet.as_deref().unwrap_or(tweet);
    let own = || {
        let taken = shown.article.is_some()
            || shown
                .quoted_tweet_id_str
                .as_deref()
                .is_some_and(|id| !id.is_empty());
        shown.playing.as_ref().filter(|_| !taken)
    };
    let quoted = || {
        let quoted = shown
            .quoted_tweet
            .as_deref()
            .filter(|_| shown.article.is_none())?;
        let taken = quoted.article.is_some() || quoted.quoted_tweet.is_some();
        quoted.playing.as_ref().filter(|_| !taken)
    };
    own().or_else(quoted).filter(|playing| {
        playing.untold()
            || (playing.state() != PlayingState::Ended && playing_quote(playing).is_some())
    })
}

/// Puts `playing` as it stands now in the place of the quote that shows it
/// in `payload` (an [`XPost`] as stored): the post's quote, or the one inside
/// it. With `missing`, the post was stored without it (a Space X had not
/// told of then): it takes the place [`post`] would have given it (the
/// post's quote, or the quoted post's), and its link leaves the text there.
/// Whether anything changed.
pub(super) fn replace_playing(payload: &mut Value, playing: &Playing, missing: bool) -> bool {
    let Some(quote) = playing_quote(playing) else {
        return false;
    };
    let Ok(new) = serde_json::to_value(&quote) else {
        return false;
    };
    if !payload.is_object() {
        return false;
    }
    let is_it = |quote: &Value| quote["kind"].is_string() && quote["url"] == new["url"];
    // A quoted post: one with an author, and no kind of its own.
    let is_post = |quote: &Value| quote["author"].is_object() && quote["kind"].is_null();
    if payload["quote"].is_null() {
        if missing {
            drop_links(payload, "body", &playing.id);
            payload["quote"] = new;
        }
        return missing;
    }
    let outer = &mut payload["quote"];
    if is_it(outer) {
        let changed = *outer != new;
        *outer = new;
        changed
    } else if is_it(&outer["quote"]) {
        let changed = outer["quote"] != new;
        outer["quote"] = new;
        changed
    } else if missing && is_post(outer) && outer["quote"].is_null() {
        drop_links(outer, "text", &playing.id);
        outer["quote"] = new;
        true
    } else {
        false
    }
}

/// [`drop_link`] for the text in `holder[field]` and for its translation
/// (`holder.translation`, a [`FeedTranslation`] as stored), which holds the
/// same link. A translation goes whole where [`translation`] would make
/// none: when nothing is left of it or of the text, or when both say the same.
fn drop_links(holder: &mut Value, field: &str, id: &str) {
    drop_link(holder, field, id);
    let original = holder.get(field).cloned();
    let Some(translation) = holder
        .get_mut("translation")
        .filter(|held| held.is_object())
    else {
        return;
    };
    drop_link(translation, "text", id);
    let left = translation.get("text");
    if (left.is_none() || original.is_none() || left == original.as_ref())
        && let Some(fields) = holder.as_object_mut()
    {
        fields.remove("translation");
    }
}

/// Takes the link to the broadcast or the Space `id` out of the text in
/// `holder[field]` (a [`FeedText`] as stored), as [`post`] leaves it out of a
/// post that shows one: the space around it goes with it, and a text that
/// was the link alone goes whole.
fn drop_link(holder: &mut Value, field: &str, id: &str) {
    let Some(text) = holder.get(field) else {
        return;
    };
    let Ok(FeedText::Rich(mut spans)) = serde_json::from_value::<FeedText>(text.clone()) else {
        return;
    };
    let (last, inside) = (format!("/{id}"), format!("/{id}/"));
    let plain = |span: &crate::sources::FeedSpan| span.link.is_none();
    let leads_there = |span: &crate::sources::FeedSpan| {
        span.link.as_deref().is_some_and(|link| {
            let path = link.split(['?', '#']).next().unwrap_or_default();
            path.ends_with(&last) || path.contains(&inside)
        })
    };
    let Some(index) = spans.iter().position(leads_there) else {
        return;
    };
    spans.remove(index);
    // As the text is made without the link (`text::feed_text`): the space
    // that set it off goes with it, and the text on either side is one run.
    if index > 0 && plain(&spans[index - 1]) {
        let before = &mut spans[index - 1];
        before.text = before.text.trim_end().to_owned();
        if spans.get(index).is_some_and(plain) {
            let after = spans.remove(index);
            spans[index - 1].text.push_str(&after.text);
        }
    }
    let left = super::text::tidy(spans).and_then(|left| serde_json::to_value(left).ok());
    if let Some(fields) = holder.as_object_mut() {
        match left {
            Some(left) => fields.insert(field.to_owned(), left),
            None => fields.remove(field),
        };
    }
}

/// A broadcast or a Space as a quote with a `kind`: whose it is, its title
/// and what plays it, a video that is a stream (sound alone for a Space),
/// with its length, how many watched and whether it is live. One that cannot
/// play (not started, ended without a replay) shows its cover and says so.
/// None when X told too little to show it: no one to name, or a Space X was
/// not asked about.
pub(super) fn playing_quote(playing: &Playing) -> Option<FeedQuote> {
    let card = |key: &str| playing.card.get(key)?.as_str().and_then(filled);
    let info = playing.info.as_ref();
    let space = playing.kind == PlayingKind::Space;
    if space && info.is_none() {
        return None;
    }

    let author = match playing
        .user
        .as_ref()
        .filter(|user| !user.username.is_empty())
    {
        Some(profile) => user(profile),
        None => {
            let handle = card("broadcaster_username")?;
            person(card("broadcaster_display_name").unwrap_or_default(), handle)
                .url(format!("https://x.com/{handle}"))
        }
    };
    let title = info
        .and_then(|info| filled(&info.title))
        .or_else(|| card("broadcast_title"))
        .or_else(|| card("title"))
        .map(str::to_owned)
        // X names a Space without a title after its host.
        .or_else(|| {
            let host = filled(&author.name).or(author.handle.as_deref());
            space.then(|| format!("{}'s Space", host.unwrap_or_default()))
        });
    let (kind, path) = match playing.kind {
        PlayingKind::Broadcast => (FeedQuoteKind::Broadcast, "broadcasts"),
        PlayingKind::Space => (FeedQuoteKind::Space, "spaces"),
    };
    let mut quote = FeedQuote::new(author)
        .kind(kind)
        .url(format!("https://x.com/i/{path}/{}", playing.id));
    if let Some(title) = title {
        quote = quote.title(title);
    }
    let time = |ms: Option<i64>| {
        ms.filter(|ms| *ms > 0)
            .and_then(DateTime::<Utc>::from_timestamp_millis)
    };
    let started = time(info.and_then(|info| info.start));
    if let Some(at) = started {
        quote = quote.published_at(at);
    }

    let state = playing.state();
    let cover = (!space).then(|| playing_cover(playing)).flatten();
    let key = info
        .and_then(|info| filled(&info.media_key))
        .or_else(|| card("broadcast_media_key"))
        .filter(|key| stream::is_key(key));
    let replay = info.and_then(|info| info.replay);
    let plays = match state {
        PlayingState::Scheduled => false,
        PlayingState::Ended => replay != Some(false),
        PlayingState::Live | PlayingState::Unknown => true,
    };
    let Some(key) = key.filter(|_| plays) else {
        // Nothing to play: the cover, and why.
        let scheduled = time(info.and_then(|info| info.scheduled))
            .or_else(|| time(card("broadcast_scheduled_start_time")?.parse().ok()));
        let why = match (state, scheduled) {
            (PlayingState::Scheduled, Some(at)) => Some(format!(
                "Scheduled for {}.",
                at.format("%-d %B %Y, %H:%M UTC")
            )),
            (PlayingState::Scheduled, None) => Some("Not started.".to_owned()),
            (PlayingState::Ended, _) => Some("Ended. No replay.".to_owned()),
            _ => None,
        };
        if let Some(why) = why {
            quote = quote.text(why);
        }
        let quote = quote.media(cover.and_then(|cover| picture(&cover)).map(FeedMedia::from));
        // A card with nothing to say is none.
        return (quote.title.is_some() || !quote.media.is_empty()).then_some(quote);
    };

    let mut video = FeedVideo::new(stream::path(key)).stream(true);
    if space {
        video = video.audio(true);
    } else {
        let number = |told: Option<i64>, key: &str| {
            told.or_else(|| card(key)?.parse().ok())
                .and_then(|size| u32::try_from(size).ok())
                .filter(|size| *size > 0)
        };
        let width = number(info.and_then(|info| info.width), "broadcast_width");
        let height = number(info.and_then(|info| info.height), "broadcast_height");
        let size = match (width, height, &cover) {
            (Some(_), Some(_), _) => (width, height),
            (_, _, Some(cover)) => (cover.width, cover.height),
            _ => (None, None),
        };
        video = sized(video, size, &None);
        if let Some(poster) = cover.as_ref().and_then(|cover| http(&cover.url)) {
            video = video.poster(original(&poster));
        }
    }
    let count = |count: Option<i64>| count.and_then(|count| u64::try_from(count).ok());
    match state {
        PlayingState::Live => {
            video = video.live(true);
            if let Some(watching) = count(info.and_then(|info| info.watching)) {
                video = video.views(watching);
            }
        }
        PlayingState::Ended => {
            if let Some(watched) = count(info.and_then(|info| info.watched)) {
                video = video.views(watched);
            }
            let length = info.and_then(|info| Some(info.end? - info.start?));
            if let Some(length) = length.filter(|length| *length > 0) {
                video = video.duration(length as f64 / 1000.0);
            }
        }
        PlayingState::Scheduled | PlayingState::Unknown => {}
    }
    Some(quote.media([video.into()]))
}

/// A broadcast's picture: the largest its card has.
fn playing_cover(playing: &Playing) -> Option<Photo> {
    const PICTURES: [&str; 5] = [
        "broadcast_thumbnail_original",
        "broadcast_thumbnail_x_large",
        "broadcast_thumbnail_large",
        "broadcast_thumbnail",
        "broadcast_pre_live_slate",
    ];
    let pictures = PICTURES.iter().filter_map(|key| {
        let photo: Photo = serde_json::from_value(playing.card.get(*key)?.clone()).ok()?;
        http(&photo.url).map(|_| photo)
    });
    // X sends some of them without a size.
    let area =
        |photo: &Photo| u64::from(photo.width.unwrap_or(0)) * u64::from(photo.height.unwrap_or(0));
    let mut best: Option<Photo> = None;
    for photo in pictures {
        if best.as_ref().is_none_or(|best| area(&photo) > area(best)) {
            best = Some(photo);
        }
    }
    best.or_else(|| {
        // The Periscope card's, an address alone.
        let url = http(playing.card.get("full_size_thumbnail_url")?.as_str()?)?;
        Some(Photo {
            url,
            ..Photo::default()
        })
    })
}

/// The preview of the page the post links to, and the `t.co` link in the text
/// that the preview stands for.
fn link_preview<'a>(
    card: &SummaryCard,
    tweet: &'a Tweet,
) -> (Option<FeedLinkPreview>, Option<&'a str>) {
    // The card names the page by its `t.co` link; the post's links know the page.
    let link = tweet
        .links
        .iter()
        .find(|link| link.tcourl.as_deref() == Some(card.url.as_str()) || link.url == card.url);
    let Some(url) = link
        .and_then(|link| http(&link.url))
        .or_else(|| http(&card.url))
    else {
        return (None, None);
    };
    let mut preview = FeedLinkPreview::new(url);
    let title = filled(&card.title);
    // twscrape's title is the longest of the card's title and its picture's alt
    // text, which is often the description over again: say it once.
    let description = filled(&card.description).filter(|description| {
        title.is_none_or(|title| !title.starts_with(description) && !description.starts_with(title))
    });
    if let Some(title) = title {
        preview = preview.title(title);
    }
    if let Some(description) = description {
        preview = preview.description(description);
    }
    if let Some(site) = filled(&card.vanity_url) {
        preview = preview.site_name(site);
    }
    if let Some(image) = card.photo.as_ref().and_then(picture) {
        preview = preview.image(image);
    }
    if preview.title.is_none() && preview.description.is_none() && preview.image.is_none() {
        return (None, None);
    }
    (Some(preview), link.and_then(|link| link.tcourl.as_deref()))
}

fn poll(card: &PollCard) -> Option<FeedPoll> {
    if card.options.is_empty() {
        return None;
    }
    let votes = |count: u64| u32::try_from(count).unwrap_or(u32::MAX);
    let total: u64 = card.options.iter().map(|option| option.votes_count).sum();
    let options = card.options.iter().map(|option| {
        let shown = FeedPollOption::new()
            .label(option.label.trim())
            .votes(votes(option.votes_count));
        // X describes no choice's picture; the web app does, by the label.
        match option.image.as_ref().and_then(picture) {
            Some(image) => shown.image(image),
            None => shown,
        }
    });
    // One choice per voter on X, so the votes add up to the voters.
    let poll = FeedPoll::new(options).total_votes(votes(total));
    Some(match card.ends_at {
        Some(end) => poll.ends_at(end),
        None => poll,
    })
}

fn filled(text: &str) -> Option<&str> {
    Some(text.trim()).filter(|text| !text.is_empty())
}

/// `url` when it is an `http(s)` address.
pub(super) fn http(url: &str) -> Option<String> {
    (url.starts_with("https://") || url.starts_with("http://")).then(|| url.to_owned())
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use serde_json::json;

    use super::super::tweet::{EditControl, Translation};
    use std::collections::HashMap;

    use super::*;
    use crate::sources::FeedSpan;

    /// A response of the bridge, in twscrape's shape (see `fixtures/`).
    fn fixture() -> Vec<Tweet> {
        let reply = include_str!("fixtures/search.json");
        match super::super::read_search_reply(reply).unwrap().0 {
            super::super::SearchOutcome::Tweets(tweets) => tweets,
            outcome => panic!("expected tweets, not {outcome:?}"),
        }
    }

    fn by_id(id: &str) -> Tweet {
        fixture()
            .into_iter()
            .find(|tweet| tweet.id == id)
            .unwrap_or_else(|| panic!("no tweet {id} in the fixture"))
    }

    #[test]
    fn maps_a_plain_post() {
        let tweet = by_id("1900000000000000001");
        let item = item(&tweet).unwrap();
        assert_eq!(item.external_id, "1900000000000000001");
        assert_eq!(
            item.published_at,
            Utc.with_ymd_and_hms(2026, 12, 1, 10, 30, 0).unwrap()
        );
        assert_eq!(
            item.payload,
            json!({
                "author": {
                    "name": "Ada Byte",
                    "handle": "adabyte",
                    "avatar": "https://pbs.twimg.com/profile_images/42/ada.jpg",
                    "url": "https://x.com/adabyte",
                    "badges": [{"label": "Verified", "icon": "check", "tone": "info"}]
                },
                "url": "https://x.com/adabyte/status/1900000000000000001",
                "body": [
                    {"text": "Shipping R&D notes with "},
                    {"text": "@graceloop", "link": "https://x.com/graceloop"},
                    {"text": ": "},
                    {"text": "example.com/notes", "link": "https://example.com/notes?ref=x"},
                    {"text": " "},
                    {"text": "#rustlang", "link": "https://x.com/hashtag/rustlang"}
                ],
                "metrics": {
                    "replies": 3, "reposts": 12, "quotes": 1, "likes": 140,
                    "bookmarks": 9, "views": 5200000000u64
                }
            })
        );
    }

    #[test]
    fn maps_media_and_hides_its_link() {
        let post = post(&by_id("1900000000000000002"));
        assert_eq!(post.body, Some("Photos and a clip".into()));
        assert_eq!(
            serde_json::to_value(&post.media).unwrap(),
            json!([
                {"type": "image", "url": "https://pbs.twimg.com/media/a.jpg?name=orig", "width": 1600, "height": 900, "alt": "A harbour at dusk"},
                {"type": "video", "url": "https://video.twimg.com/ext_tw_video/1/vid/1920x1080/b.mp4",
                    "poster": "https://pbs.twimg.com/ext_tw_video_thumb/1/img/b.jpg?name=orig",
                    "width": 1920, "height": 1080, "duration": 12.5},
                {"type": "video", "url": "https://video.twimg.com/tweet_video/c.mp4",
                    "poster": "https://pbs.twimg.com/tweet_video_thumb/c.jpg?name=orig", "width": 480, "height": 270,
                    "loop": true}
            ])
        );
        // No account badge, no views.
        assert!(post.author.badges.is_empty());
        assert_eq!(post.metrics.views, None);
    }

    #[test]
    fn a_sensitive_posts_media_are_explicit() {
        let explicit = |media: &[FeedMedia]| -> Vec<bool> {
            media
                .iter()
                .map(|item| match item {
                    FeedMedia::Image(image) => image.explicit,
                    FeedMedia::Video(video) => video.explicit,
                })
                .collect()
        };
        // twscrape names the field as X does, not in camel case as its others.
        let read: Tweet = serde_json::from_value(json!({"possibly_sensitive": true})).unwrap();
        assert_eq!(read.possibly_sensitive, Some(true));

        assert_eq!(by_id("1900000000000000001").possibly_sensitive, Some(false));

        let mut tweet = by_id("1900000000000000002");
        assert_eq!(tweet.possibly_sensitive, None);
        assert_eq!(explicit(&post(&tweet).media), [false, false, false]);
        // X marks the post, so every picture and video of it is.
        tweet.possibly_sensitive = Some(true);
        assert_eq!(explicit(&post(&tweet).media), [true, true, true]);

        // A quoted post goes by its own mark, not by that of the post quoting it.
        let mut quoting = by_id("1900000000000000005");
        quoting.possibly_sensitive = Some(true);
        let quoted = quoting.quoted_tweet.as_mut().unwrap();
        quoted.media = tweet.media.clone();
        quoted.possibly_sensitive = None;
        let quote = post(&quoting).quote.unwrap();
        assert_eq!(explicit(&quote.media), [false, false, false]);
        quoting.quoted_tweet.as_mut().unwrap().possibly_sensitive = Some(true);
        let quote = post(&quoting).quote.unwrap();
        assert_eq!(explicit(&quote.media), [true, true, true]);

        // A repost shows the original, and goes by its mark.
        let repost = Tweet {
            retweeted_tweet: Some(Box::new(tweet.clone())),
            possibly_sensitive: Some(false),
            ..by_id("1900000000000000001")
        };
        assert_eq!(explicit(&post(&repost).media), [true, true, true]);
    }

    #[test]
    fn a_media_only_reply_has_no_body() {
        let tweet = by_id("1900000000000000003");
        let post = post(&tweet);
        assert_eq!(post.body, None);
        assert_eq!(post.media.len(), 1);
        // The bridge found the profile of the one it replies to.
        assert_eq!(
            serde_json::to_value(post.reply).unwrap(),
            json!({
                "to": [{
                    "name": "Grace Loop",
                    "handle": "graceloop",
                    "avatar": "https://pbs.twimg.com/profile_images/7/grace.png",
                    "url": "https://x.com/graceloop"
                }],
                "url": "https://x.com/graceloop/status/1899999999999999999"
            })
        );

        // Without it, no picture.
        let mut tweet = tweet;
        tweet.in_reply_to_user.as_mut().unwrap().profile = None;
        let to = &super::post(&tweet).reply.unwrap().to[0];
        assert_eq!(to.avatar, None);
        assert_eq!(to.handle.as_deref(), Some("graceloop"));
    }

    #[test]
    fn a_reply_to_its_authors_own_post_links_that_posts_own_page() {
        // What a feed takes a thread by (`web/src/lib/sources/kit/thread.ts`):
        // the same author, and a reply whose link is the parent's own, to the
        // letter. twscrape makes a post's link from its author's handle, as
        // `reply` makes the parent's from the handle of the one replied to.
        let user = json!({"id_str": "42", "username": "AdaByte", "displayname": "Ada Byte"});
        let parent: Tweet = serde_json::from_value(json!({
            "id_str": "10",
            "url": "https://x.com/AdaByte/status/10",
            "user": user,
            "rawContent": "One"
        }))
        .unwrap();
        let reply: Tweet = serde_json::from_value(json!({
            "id_str": "11",
            "url": "https://x.com/AdaByte/status/11",
            "user": user,
            "rawContent": "@AdaByte Two",
            "inReplyToTweetIdStr": "10",
            "inReplyToUser": user
        }))
        .unwrap();
        let (parent, reply) = (post(&parent), post(&reply));
        assert_eq!(
            parent.url.as_deref(),
            Some("https://x.com/AdaByte/status/10")
        );
        assert_eq!(reply.reply.unwrap().url, parent.url);
        assert_eq!(reply.author.handle, parent.author.handle);
        assert_eq!((reply.repost, parent.repost), (None, None));
    }

    #[test]
    fn a_post_that_starts_with_a_mention_is_no_reply() {
        // X names the one mentioned as replied to, but no parent post.
        let tweet: Tweet = serde_json::from_value(json!({
            "id_str": "1",
            "rawContent": "@graceloop sorry",
            "mentionedUsers": [{"id_str": "7", "username": "graceloop", "displayname": "Grace Loop"}],
            "inReplyToTweetIdStr": null,
            "inReplyToUser": {"id_str": "7", "username": "graceloop", "displayname": "Grace Loop"},
            "quotedTweetIdStr": "2",
            "displayTextRange": [0, 16]
        }))
        .unwrap();
        let post = post(&tweet);
        assert_eq!(post.reply, None);
        assert_eq!(
            serde_json::to_value(post.body).unwrap(),
            json!([{"text": "@graceloop", "link": "https://x.com/graceloop"}, {"text": " sorry"}])
        );

        // Its handle shows even if X were to count it out of the text.
        let mut tweet = tweet;
        tweet.display_text_range = Some(vec![11, 16]);
        assert!(
            super::post(&tweet).body.is_some_and(|body| {
                serde_json::to_string(&body).unwrap().contains("@graceloop")
            })
        );
    }

    #[test]
    fn a_repost_shows_the_original_post() {
        let tweet = by_id("1900000000000000004");
        let item = item(&tweet).unwrap();
        // The repost's own id and time order the feed.
        assert_eq!(item.external_id, "1900000000000000004");
        assert_eq!(
            item.published_at,
            Utc.with_ymd_and_hms(2026, 12, 1, 12, 0, 0).unwrap()
        );
        let post = post(&tweet);
        assert_eq!(post.author.handle.as_deref(), Some("graceloop"));
        assert_eq!(
            post.url.as_deref(),
            Some("https://x.com/graceloop/status/1890000000000000000")
        );
        assert_eq!(post.body, Some("The original thought".into()));
        assert_eq!(post.metrics.likes, 77);
        let repost = post.repost.unwrap();
        assert_eq!(repost.by[0].handle.as_deref(), Some("adabyte"));
        assert_eq!(
            repost.url.as_deref(),
            Some("https://x.com/adabyte/status/1900000000000000004")
        );
        // Badges of the organization that wrote it.
        assert_eq!(
            serde_json::to_value(&post.author.badges).unwrap(),
            json!([
                {"label": "Verified organization", "icon": "check", "tone": "warning"},
                {"label": "Protected account", "icon": "lock"}
            ])
        );
    }

    #[test]
    fn maps_a_quote_and_hides_its_link() {
        let post = post(&by_id("1900000000000000005"));
        assert_eq!(post.body, Some("Worth a read".into()));
        assert_eq!(
            serde_json::to_value(post.quote).unwrap(),
            json!({
                "author": {
                    "name": "Grace Loop", "handle": "graceloop",
                    "avatar": "https://pbs.twimg.com/profile_images/7/grace.png",
                    "url": "https://x.com/graceloop",
                    "badges": [
                        {"label": "Verified organization", "icon": "check", "tone": "warning"},
                        {"label": "Protected account", "icon": "lock"}
                    ]
                },
                "published_at": "2026-11-30T08:00:00Z",
                "text": "The original thought",
                "url": "https://x.com/graceloop/status/1890000000000000000"
            })
        );
    }

    #[test]
    fn a_quote_x_did_not_send_is_unavailable() {
        let post = post(&by_id("1900000000000000006"));
        assert_eq!(
            post.quote,
            Some(
                FeedQuote::unavailable(FeedQuoteUnavailable::Unknown)
                    .url("https://x.com/i/status/1880000000000000000")
            )
        );
        // twscrape's placeholder author: known by handle only.
        assert_eq!(
            post.author,
            FeedUser::new("").handle("ghost").url("https://x.com/ghost")
        );
    }

    #[test]
    fn maps_the_post_a_quoted_post_quotes() {
        let post = post(&by_id("1900000000000000011"));
        assert_eq!(post.body, Some("Both are right".into()));
        let quote = post.quote.unwrap();
        // The link to the post it quotes is not in its text.
        assert_eq!(quote.text, Some("This matches what I hear".into()));
        assert_eq!(
            serde_json::to_value(&quote.quote).unwrap(),
            json!({
                "author": {
                    "name": "Lin Ker", "handle": "linker",
                    "avatar": "https://pbs.twimg.com/profile_images/11/lin.jpg",
                    "url": "https://x.com/linker"
                },
                "published_at": "2026-11-30T20:00:00Z",
                // A reply: without the handle it starts with, and without the
                // link to the post it quotes itself, which is not shown.
                "text": "We saw the gains firsthand",
                "url": "https://x.com/linker/status/1894000000000000000"
            })
        );
    }

    #[test]
    fn a_post_quoted_inside_a_quote_may_be_an_article() {
        let mut tweet = by_id("1900000000000000011");
        let quoted = tweet.quoted_tweet.as_mut().unwrap();
        quoted.quoted_tweet = Some(Box::new(by_id("1900000000000000009")));
        let nested = post(&tweet).quote.unwrap().quote.unwrap();
        assert_eq!(
            nested.title.as_deref(),
            Some("Six months with a borrowed keyboard")
        );
        assert_eq!(nested.quote, None);
    }

    #[test]
    fn a_post_quoted_inside_a_quote_that_x_did_not_send_is_left_out() {
        let mut tweet = by_id("1900000000000000011");
        let quoted = tweet.quoted_tweet.as_mut().unwrap();
        // X names it by its id alone, and the bridge has not found it.
        quoted.quoted_tweet = None;
        let quote = post(&tweet).quote.unwrap();
        assert_eq!(quote.quote, None);
        assert_eq!(quote.text, Some("This matches what I hear".into()));

        // An article quotes nothing, whatever the post publishing it quotes.
        let mut tweet = by_id("1900000000000000010");
        let quoted = tweet.quoted_tweet.as_mut().unwrap();
        quoted.quoted_tweet = Some(Box::new(by_id("1900000000000000001")));
        assert_eq!(post(&tweet).quote.unwrap().quote, None);
    }

    #[test]
    fn a_post_shows_the_asset_its_cashtag_names() {
        let stock = |symbol: &str, name: &str| super::super::tweet::Stock {
            symbol: symbol.into(),
            name: Some(name.into()),
        };
        let mut tweet = by_id("1900000000000000001");
        assert_eq!(post(&tweet).stock, None);
        tweet.stocks = vec![stock("SPCX", "SpaceX"), stock("TSLA", "Tesla Inc")];
        assert_eq!(
            serde_json::to_value(post(&tweet).stock).unwrap(),
            json!({
                "symbol": "SPCX",
                "name": "SpaceX",
                "url": "https://x.com/search?q=%24SPCX&src=cashtag_click",
                "quotes": "x"
            })
        );

        // A repost shows the original's, not what its own "RT @..." names.
        let mut original = by_id("1900000000000000001");
        original.stocks = vec![stock("NVDA", "Nvidia Corp")];
        let repost = Tweet {
            stocks: vec![stock("SPCX", "SpaceX")],
            retweeted_tweet: Some(Box::new(original)),
            ..by_id("1900000000000000001")
        };
        assert_eq!(post(&repost).stock.unwrap().symbol, "NVDA");
    }

    #[test]
    fn an_edited_post_links_to_its_edit_history() {
        let edit_of = |id: &str| {
            Some(EditControl {
                initial_tweet_id: Some(id.into()),
            })
        };
        let history = "https://x.com/adabyte/status/1900000000000000001/history";

        let mut tweet = by_id("1900000000000000001");
        assert_eq!(post(&tweet).edit_history, None);
        // What X says of a post never edited names no earlier one.
        tweet.edit_control = Some(EditControl::default());
        assert_eq!(post(&tweet).edit_history, None);
        tweet.edit_control = edit_of("1900000000000000001");
        assert_eq!(post(&tweet).edit_history, None);
        tweet.edit_control = edit_of("1899999999999999999");
        assert_eq!(post(&tweet).edit_history.as_deref(), Some(history));

        // A repost shows whether the original was edited.
        let repost = Tweet {
            retweeted_tweet: Some(Box::new(tweet)),
            ..by_id("1900000000000000002")
        };
        assert_eq!(post(&repost).edit_history.as_deref(), Some(history));
    }

    #[test]
    fn a_post_says_what_x_discloses_about_it() {
        let told = |value: serde_json::Value| Some(serde_json::from_value(value).unwrap());
        let ai = json!({"ai_generated_disclosure": {
            "ai_generated_detection_source": "C2paClient", "can_edit": false,
            "has_ai_generated_media": true
        }});
        let shown = |tweet: &Tweet| serde_json::to_value(post(tweet)).unwrap();
        let made_with_ai = json!([{"label": "Made with AI", "kind": "ai"}]);

        let mut tweet = by_id("1900000000000000001");
        assert!(shown(&tweet).get("disclosures").is_none());
        tweet.disclosure = told(ai.clone());
        assert_eq!(shown(&tweet)["disclosures"], made_with_ai);
        tweet.disclosure = told(json!({
            "advertising_disclosure": {"is_paid_promotion": true},
            "ai_generated_disclosure": {"has_ai_generated_media": true}
        }));
        assert_eq!(
            shown(&tweet)["disclosures"],
            json!([
                {"label": "Made with AI", "kind": "ai"},
                {"label": "Paid partnership", "kind": "paid"}
            ])
        );
        // What X says does not hold, or says nothing of, is not shown.
        tweet.disclosure = told(json!({
            "advertising_disclosure": {"is_paid_promotion": false},
            "ai_generated_disclosure": null
        }));
        assert!(shown(&tweet).get("disclosures").is_none());

        // A repost shows the original's; a quoted post has its own.
        let mut original = by_id("1900000000000000001");
        original.disclosure = told(ai.clone());
        let repost = Tweet {
            retweeted_tweet: Some(Box::new(original)),
            ..by_id("1900000000000000001")
        };
        assert_eq!(shown(&repost)["disclosures"], made_with_ai);
        let mut tweet = by_id("1900000000000000005");
        tweet.quoted_tweet.as_mut().unwrap().disclosure = told(ai);
        assert!(shown(&tweet).get("disclosures").is_none());
        assert_eq!(shown(&tweet)["quote"]["disclosures"], made_with_ai);
    }

    #[test]
    fn a_post_names_the_accounts_tagged_in_its_media() {
        let tags = |value: serde_json::Value| serde_json::from_value(value).unwrap();
        let shown = |tweet: &Tweet| serde_json::to_value(post(tweet)).unwrap();
        let grey = json!([{
            "name": "GREY FIVE NINE", "handle": "G59RECORDS", "url": "https://x.com/G59RECORDS"
        }]);

        let mut tweet = by_id("1900000000000000001");
        assert!(shown(&tweet).get("tagged").is_none());
        tweet.tagged = tags(json!([{"name": "GREY FIVE NINE", "screen_name": "G59RECORDS"}]));
        assert_eq!(shown(&tweet)["tagged"], grey);
        // A repost shows the original's.
        let repost = Tweet {
            retweeted_tweet: Some(Box::new(tweet)),
            ..by_id("1900000000000000001")
        };
        assert_eq!(shown(&repost)["tagged"], grey);

        // A name that is the handle too is a name, and one X does not tell is
        // left empty; without a handle there is nobody.
        let mut tweet = by_id("1900000000000000005");
        tweet.quoted_tweet.as_mut().unwrap().tagged = tags(json!([
            {"name": "GTANet", "screen_name": "GTANet"},
            {"name": null, "screen_name": "ada"},
            {"name": "Nobody"}
        ]));
        assert!(shown(&tweet).get("tagged").is_none());
        assert_eq!(
            shown(&tweet)["quote"]["tagged"],
            json!([
                {"name": "GTANet", "handle": "GTANet", "url": "https://x.com/GTANet"},
                {"name": "", "handle": "ada", "url": "https://x.com/ada"}
            ])
        );
    }

    #[test]
    fn maps_a_card_to_a_link_preview() {
        let post = post(&by_id("1900000000000000007"));
        // The card stands for the link, so the text drops it.
        assert_eq!(post.body, Some("New post is up".into()));
        assert_eq!(
            serde_json::to_value(post.link_preview).unwrap(),
            json!({
                "url": "https://blog.example.com/release",
                "title": "Release notes",
                "description": "Everything that changed.",
                "site_name": "blog.example.com",
                "image": {"url": "https://pbs.twimg.com/card_img/1/cover.jpg?name=orig"}
            })
        );
        assert_eq!(post.poll, None);
    }

    #[test]
    fn a_card_title_that_repeats_its_description_is_said_once() {
        let mut tweet = by_id("1900000000000000007");
        let Some(Card::Summary(card)) = &mut tweet.card else {
            panic!("expected a summary card");
        };
        // twscrape took the title from the picture's alt text.
        card.title = "Everything that changed.".into();
        let preview = post(&tweet).link_preview.unwrap();
        assert_eq!(preview.title.as_deref(), Some("Everything that changed."));
        assert_eq!(preview.description, None);
    }

    #[test]
    fn maps_a_poll() {
        let post = post(&by_id("1900000000000000008"));
        assert_eq!(post.body, Some("Tabs or spaces?".into()));
        assert_eq!(
            serde_json::to_value(post.poll).unwrap(),
            json!({
                "options": [{"label": "Tabs", "votes": 30}, {"label": "Spaces", "votes": 12}],
                "total_votes": 42
            })
        );
        assert_eq!(post.link_preview, None);
    }

    #[test]
    fn maps_the_pictures_of_a_polls_choices() {
        let mut tweet = by_id("1900000000000000008");
        let Some(Card::Poll(card)) = &mut tweet.card else {
            panic!("expected a poll");
        };
        card.options[0].image = Some(Photo {
            url: "https://pbs.twimg.com/card_img/8/a?format=jpg&name=orig".into(),
            width: Some(1000),
            height: Some(800),
            ..Photo::default()
        });
        // No web address: no picture.
        card.options[1].image = Some(Photo {
            url: "javascript:alert(1)".into(),
            ..Photo::default()
        });
        assert_eq!(
            serde_json::to_value(post(&tweet).poll).unwrap(),
            json!({
                "options": [
                    {"label": "Tabs", "votes": 30, "image": {
                        "url": "https://pbs.twimg.com/card_img/8/a?format=jpg&name=orig",
                        "width": 1000, "height": 800
                    }},
                    {"label": "Spaces", "votes": 12}
                ],
                "total_votes": 42
            })
        );
    }

    #[test]
    fn maps_when_a_polls_voting_ends() {
        let mut tweet = by_id("1900000000000000008");
        let Some(Card::Poll(card)) = &mut tweet.card else {
            panic!("expected a poll");
        };
        card.ends_at = Some(Utc.with_ymd_and_hms(2026, 12, 23, 9, 9, 45).unwrap());
        assert_eq!(
            serde_json::to_value(post(&tweet).poll).unwrap(),
            json!({
                "options": [{"label": "Tabs", "votes": 30}, {"label": "Spaces", "votes": 12}],
                "total_votes": 42,
                "ends_at": "2026-12-23T09:09:45Z"
            })
        );
    }

    #[test]
    fn maps_an_article_to_a_titled_quote() {
        let post = post(&by_id("1900000000000000009"));
        // The article stands for its link, so the text drops it.
        assert_eq!(post.body, Some("My keyboard review is up".into()));
        assert_eq!(
            serde_json::to_value(post.quote).unwrap(),
            json!({
                "author": {
                    "name": "Ada Byte", "handle": "adabyte",
                    "avatar": "https://pbs.twimg.com/profile_images/42/ada.jpg",
                    "url": "https://x.com/adabyte",
                    "badges": [{"label": "Verified", "icon": "check", "tone": "info"}]
                },
                "published_at": "2026-12-01T13:00:00Z",
                "title": "Six months with a borrowed keyboard",
                "text": [
                    {"type": "paragraph", "spans": [
                        {"text": "Pros:", "bold": true},
                        {"text": " the switches. "},
                        {"text": "Cons:", "bold": true},
                        {"text": " the battery."}
                    ]},
                    {"type": "heading", "level": 2, "spans": [{"text": "Verdict"}]},
                    {"type": "list", "items": [[{"type": "paragraph", "spans": [
                        {"text": "Buy it "},
                        {"text": "on sale", "link": "https://shop.example.com/kb"}
                    ]}]]}
                ],
                "media": [{"type": "image", "url": "https://pbs.twimg.com/media/cover.jpg?name=orig", "width": 750, "height": 300}],
                "url": "https://x.com/adabyte/status/1900000000000000009"
            })
        );
    }

    #[test]
    fn a_quoted_article_shows_the_article() {
        let post = post(&by_id("1900000000000000010"));
        assert_eq!(post.body, Some("Agreed".into()));
        let quote = post.quote.unwrap();
        assert_eq!(
            quote.title.as_deref(),
            Some("Six months with a borrowed keyboard")
        );
        // Without its formatted text, X's plain preview.
        assert_eq!(quote.text, Some("Pros: the switches.".into()));
        assert_eq!(
            quote.url.as_deref(),
            Some("https://x.com/adabyte/status/1900000000000000009")
        );
        assert!(quote.media.is_empty());
    }

    #[test]
    fn an_article_with_nothing_to_show_is_no_quote() {
        let mut tweet = by_id("1900000000000000009");
        tweet.article = Some(Default::default());
        let post = post(&tweet);
        assert_eq!(post.quote, None);
    }

    #[test]
    fn skips_what_cannot_be_an_item() {
        let mut tweet = by_id("1900000000000000001");
        tweet.date = None;
        assert!(item(&tweet).is_none());
        let mut tweet = by_id("1900000000000000001");
        tweet.id.clear();
        assert!(item(&tweet).is_none());
    }

    #[test]
    fn picks_the_best_video_file() {
        let media: Media = serde_json::from_value(json!({
            "videos": [{
                "thumbnailUrl": "https://pbs.twimg.com/t.jpg",
                "duration": 0,
                "variants": [
                    {"contentType": "application/x-mpegURL", "bitrate": 0, "url": "https://video.twimg.com/pl.m3u8"},
                    {"contentType": "video/mp4", "bitrate": 832000, "url": "https://video.twimg.com/360.mp4"},
                    {"contentType": "video/mp4", "bitrate": 10368000, "url": "https://video.twimg.com/1080.mp4"},
                    {"contentType": "video/mp4", "bitrate": 5000000, "url": "https://video.twimg.com/900.mp4"}
                ]
            }]
        }))
        .unwrap();
        // The MP4 of the highest bitrate, never the playlist.
        assert_eq!(
            serde_json::to_value(super::media(&media)).unwrap(),
            json!([{"type": "video", "url": "https://video.twimg.com/1080.mp4", "poster": "https://pbs.twimg.com/t.jpg"}])
        );
    }

    #[test]
    fn avatars_are_the_original_picture() {
        assert_eq!(
            avatar("https://pbs.twimg.com/profile_images/1/a_normal.jpg").unwrap(),
            "https://pbs.twimg.com/profile_images/1/a.jpg"
        );
        assert_eq!(
            avatar("https://pbs.twimg.com/profile_images/1/a_normal").unwrap(),
            "https://pbs.twimg.com/profile_images/1/a"
        );
        assert_eq!(
            avatar(
                "https://abs.twimg.com/sticky/default_profile_images/default_profile_normal.png"
            )
            .unwrap(),
            "https://abs.twimg.com/sticky/default_profile_images/default_profile.png"
        );
        assert_eq!(
            avatar("https://pbs.twimg.com/profile_images/1/not_normal_at_all.jpg").unwrap(),
            "https://pbs.twimg.com/profile_images/1/not_normal_at_all.jpg"
        );
        // Whatever size X gives it in.
        for sized in [
            "a_bigger.jpg",
            "a_mini.jpg",
            "a_x96.jpg",
            "a_reasonably_small.jpg",
            "a_200x200.jpg",
            "a_400x400.jpg",
        ] {
            assert_eq!(
                avatar(&format!("https://pbs.twimg.com/profile_images/1/{sized}")).unwrap(),
                "https://pbs.twimg.com/profile_images/1/a.jpg"
            );
        }
        // Only the size: a name that ends like one keeps its end.
        assert_eq!(
            avatar("https://pbs.twimg.com/profile_images/1/a_mini_normal.jpg").unwrap(),
            "https://pbs.twimg.com/profile_images/1/a_mini.jpg"
        );
        assert_eq!(avatar(""), None);
        assert_eq!(avatar("data:image/png;base64,AAAA"), None);
    }

    #[test]
    fn an_organizations_member_carries_its_picture() {
        const PICTURE: &str =
            "https://pbs.twimg.com/profile_images/1714301666445402112/5U5myYFv_bigger.jpg";
        let label = |kind: &str, name: &str, picture: &str| -> Affiliation {
            serde_json::from_value(json!({
                "userLabelType": kind, "description": name, "badge": {"url": picture}
            }))
            .unwrap()
        };
        let shown = |user: &User| serde_json::to_value(badges(user)).unwrap();

        // After the check and before the lock: the organization's name, and
        // its picture as it uploaded it.
        let member = User {
            blue: Some(true),
            blue_type: Some("Business".into()),
            protected: Some(true),
            affiliation: Some(label("BusinessLabel", " Dexerto ", PICTURE)),
            ..User::default()
        };
        assert_eq!(
            shown(&member),
            json!([
                {"label": "Verified organization", "icon": "check", "tone": "warning"},
                {
                    "label": "Dexerto",
                    "image": "https://pbs.twimg.com/profile_images/1714301666445402112/5U5myYFv.jpg"
                },
                {"label": "Protected account", "icon": "lock"}
            ])
        );

        // With the organization's account, where X's link is one.
        let linked = |url: &str| {
            let mut label = label("BusinessLabel", "Dexerto", PICTURE);
            label.url.url = url.into();
            let badge = organization(&label).unwrap();
            (badge.handle, badge.url)
        };
        for url in ["https://twitter.com/Dexerto", "https://x.com/Dexerto"] {
            assert_eq!(
                linked(url),
                (Some("Dexerto".into()), Some("https://x.com/Dexerto".into()))
            );
        }
        for url in [
            "",
            "https://twitter.com/",
            "https://twitter.com/i/lists/1",
            "https://example.com/Dexerto",
            "javascript:alert(1)",
        ] {
            assert_eq!(linked(url), (None, None), "{url}");
        }

        // A label for something else, one without a name and one without a
        // picture that can be shown are no badge.
        for odd in [
            label("AutomatedLabel", "Automated", PICTURE),
            label("", "Dexerto", PICTURE),
            label("BusinessLabel", " ", PICTURE),
            label("BusinessLabel", "Dexerto", ""),
            label(
                "BusinessLabel",
                "Dexerto",
                "http://pbs.twimg.com/profile_images/1/a_bigger.jpg",
            ),
            label("BusinessLabel", "Dexerto", "data:image/png;base64,AAAA"),
        ] {
            let user = User {
                affiliation: Some(odd),
                ..User::default()
            };
            assert_eq!(shown(&user), json!([]));
        }

        // A quoted post's author carries theirs too.
        let tweets = read(json!({
            "status": "ok",
            "tweets": [{
                "id_str": "1",
                "user": {"id_str": "10", "username": "ada", "displayname": "Ada"},
                "rawContent": "Worth a read",
                "quotedTweet": {
                    "id_str": "2",
                    "user": {"id_str": "20", "username": "grace", "displayname": "Grace", "blue": true},
                    "rawContent": "The original thought"
                }
            }],
            "affiliations": {"20": {
                "userLabelType": "BusinessLabel", "description": "Dexerto", "badge": {"url": PICTURE}
            }}
        }));
        let post = post(&tweets[0]);
        assert!(post.author.badges.is_empty());
        let quoted = post.quote.unwrap().author.unwrap();
        assert_eq!(
            serde_json::to_value(&quoted.badges).unwrap(),
            json!([
                {"label": "Verified", "icon": "check", "tone": "info"},
                {
                    "label": "Dexerto",
                    "image": "https://pbs.twimg.com/profile_images/1714301666445402112/5U5myYFv.jpg"
                }
            ])
        );
    }

    #[test]
    fn body_spans_round_trip_as_feed_text() {
        let post = post(&by_id("1900000000000000001"));
        let Some(FeedText::Rich(spans)) = &post.body else {
            panic!("expected spans");
        };
        assert_eq!(spans[0], FeedSpan::new("Shipping R&D notes with "));
        let value = serde_json::to_value(&post).unwrap();
        assert_eq!(serde_json::from_value::<XPost>(value).unwrap(), post);
    }

    /// The posts of a reply the bridge could have made.
    fn read(reply: serde_json::Value) -> Vec<Tweet> {
        match super::super::read_search_reply(&reply.to_string())
            .unwrap()
            .0
        {
            super::super::SearchOutcome::Tweets(tweets) => tweets,
            outcome => panic!("expected tweets, not {outcome:?}"),
        }
    }

    /// A post whose card is for a broadcast, with what X tells of it.
    fn broadcast_post(card: serde_json::Value, info: serde_json::Value) -> Tweet {
        let mut values = json!({
            "card_url": "https://t.co/6qNVD6l2TX",
            "broadcast_title": "WhaleWatch",
            "broadcast_media_key": "28_2135019140309987329",
            "broadcast_width": "1920",
            "broadcast_height": "1080",
            "broadcaster_username": "whales",
            "broadcaster_display_name": "Whales",
            "broadcaster_twitter_id": "7",
            "site": "USER",
            "broadcast_thumbnail": {"url": "https://pbs.twimg.com/media/a.jpg", "width": 600, "height": 337},
            "broadcast_thumbnail_original":
                {"url": "https://pbs.twimg.com/media/a.jpg?name=orig", "width": 1280, "height": 720}
        });
        values
            .as_object_mut()
            .unwrap()
            .extend(card.as_object().unwrap().clone());
        let user = json!({
            "id_str": "7", "username": "whales", "displayname": "Whales",
            "url": "https://x.com/whales",
            "profileImageUrl": "https://pbs.twimg.com/profile_images/7/w_normal.jpg"
        });
        read(json!({
            "status": "ok",
            "tweets": [{
                "id_str": "1",
                "url": "https://x.com/whales/status/1",
                "date": "2026-12-21T16:30:00+00:00",
                "user": user,
                "rawContent": "WhaleWatch is on https://t.co/6qNVD6l2TX",
                "links": [{
                    "url": "https://x.com/i/broadcasts/2JQdPNdkQbZJlR",
                    "text": "x.com/i/broadcasts/2…",
                    "tcourl": "https://t.co/6qNVD6l2TX"
                }],
                "card": {"_type": "broadcast", "title": "WhaleWatch",
                    "url": "https://x.com/i/broadcasts/2JQdPNdkQbZJlR"}
            }],
            "broadcasts": {"1": {
                "kind": "broadcast", "id": "2JQdPNdkQbZJlR", "card": values, "info": info, "user": user
            }}
        }))
        .remove(0)
    }

    fn quote_of(tweet: &Tweet) -> serde_json::Value {
        serde_json::to_value(post(tweet).quote).unwrap()
    }

    #[test]
    fn a_broadcast_shows_as_a_quote_with_a_video() {
        let ended = broadcast_post(
            json!({"broadcast_state": "ENDED"}),
            json!({
                "state": "ENDED", "status": "WhaleWatch", "media_key": "28_2135019140309987329",
                "available_for_replay": true, "start_ms": 1797863400000i64,
                "end_ms": 1797871787000i64, "total_watching": "31172", "total_watched": "38627",
                "width": 1920, "height": 1080
            }),
        );
        let shown = post(&ended);
        // The card's link leaves the text.
        assert_eq!(shown.body, Some("WhaleWatch is on".into()));
        assert_eq!(shown.link_preview, None);
        assert_eq!(
            serde_json::to_value(&shown.quote).unwrap(),
            json!({
                "author": {
                    "name": "Whales", "handle": "whales",
                    "avatar": "https://pbs.twimg.com/profile_images/7/w.jpg",
                    "url": "https://x.com/whales"
                },
                "kind": "broadcast",
                "published_at": "2026-12-21T14:30:00Z",
                "title": "WhaleWatch",
                "media": [{
                    "type": "video",
                    // Resolved when played: the stream's address does not last.
                    "url": "/api/v1/media/x/28_2135019140309987329",
                    "poster": "https://pbs.twimg.com/media/a.jpg?name=orig",
                    "width": 1920, "height": 1080,
                    "duration": 8387.0,
                    "stream": true,
                    "views": 38627
                }],
                "url": "https://x.com/i/broadcasts/2JQdPNdkQbZJlR"
            })
        );
        assert_eq!(unfinished(&ended), None);

        // Live: no length, and how many watch.
        let live = broadcast_post(
            json!({"broadcast_state": "RUNNING"}),
            json!({"state": "RUNNING", "start_ms": 1797863400000i64, "total_watching": "31172"}),
        );
        let media = &quote_of(&live)["media"][0];
        assert_eq!(media["live"], true);
        assert_eq!(media["views"], 31172);
        assert_eq!(media["duration"], json!(null));
        assert_eq!(unfinished(&live).unwrap().id, "2JQdPNdkQbZJlR");

        // X could not be asked: the card says enough to play it.
        let unasked = broadcast_post(json!({"broadcast_state": "RUNNING"}), json!(null));
        let quote = quote_of(&unasked);
        assert_eq!(quote["title"], "WhaleWatch");
        assert_eq!(quote["published_at"], json!(null));
        assert_eq!(
            quote["media"],
            json!([{
                "type": "video", "url": "/api/v1/media/x/28_2135019140309987329",
                "poster": "https://pbs.twimg.com/media/a.jpg?name=orig",
                "width": 1920, "height": 1080, "stream": true, "live": true
            }])
        );
    }

    #[test]
    fn a_broadcast_with_nothing_to_play_shows_its_cover_and_says_why() {
        let scheduled = broadcast_post(
            json!({"broadcast_state": "NOT_STARTED", "broadcast_scheduled_start_time": "1797955200000"}),
            json!({"state": "NOT_STARTED", "scheduled_start_ms": 1797955200000i64}),
        );
        let quote = quote_of(&scheduled);
        assert_eq!(quote["text"], "Scheduled for 22 December 2026, 16:00 UTC.");
        assert_eq!(
            quote["media"],
            json!([{
                "type": "image", "url": "https://pbs.twimg.com/media/a.jpg?name=orig",
                "width": 1280, "height": 720
            }])
        );
        assert!(unfinished(&scheduled).is_some());

        let no_time = broadcast_post(json!({"broadcast_state": "NOT_STARTED"}), json!(null));
        assert_eq!(quote_of(&no_time)["text"], "Not started.");

        let no_replay = broadcast_post(
            json!({"broadcast_state": "ENDED"}),
            json!({"state": "ENDED", "available_for_replay": false}),
        );
        let quote = quote_of(&no_replay);
        assert_eq!(quote["text"], "Ended. No replay.");
        assert_eq!(quote["media"][0]["type"], "image");

        // A key that is none of X's plays nothing.
        let odd = broadcast_post(
            json!({"broadcast_state": "RUNNING", "broadcast_media_key": "../secrets"}),
            json!(null),
        );
        assert_eq!(quote_of(&odd)["media"][0]["type"], "image");
    }

    #[test]
    fn a_broadcast_nobody_can_be_named_for_stays_a_link() {
        let mut tweet = broadcast_post(json!({"broadcast_state": "RUNNING"}), json!(null));
        let playing = tweet.playing.as_mut().unwrap();
        playing.user = None;
        // The card names the broadcaster too.
        let author = serde_json::to_value(playing_quote(playing).unwrap().author).unwrap();
        assert_eq!(
            author,
            json!({"name": "Whales", "handle": "whales", "url": "https://x.com/whales"})
        );
        playing.card.remove("broadcaster_username");
        let shown = post(&tweet);
        assert_eq!(shown.quote, None);
        let Some(FeedText::Rich(spans)) = &shown.body else {
            panic!("expected spans");
        };
        assert_eq!(
            spans.last().unwrap().link.as_deref(),
            Some("https://x.com/i/broadcasts/2JQdPNdkQbZJlR")
        );
    }

    #[test]
    fn a_space_shows_as_a_quote_with_sound() {
        let space = |info: serde_json::Value, user: serde_json::Value| {
            read(json!({
                "status": "ok",
                "tweets": [{
                    "id_str": "1", "date": "2026-12-21T16:30:00+00:00",
                    "user": {"id_str": "9", "username": "ada", "displayname": "Ada"},
                    "rawContent": "Join us https://t.co/sp",
                    "links": [{"url": "https://x.com/i/spaces/1NgEVLBlQMZQvj", "tcourl": "https://t.co/sp"}],
                    "card": {"_type": "audiospace", "url": "https://x.com/i/spaces/1NgEVLBlQMZQvj"}
                }],
                "broadcasts": {"1": {
                    "kind": "space", "id": "1NgEVLBlQMZQvj",
                    "card": {"id": "1NgEVLBlQMZQvj", "card_url": "https://t.co/sp"},
                    "info": info, "user": user
                }}
            }))
            .remove(0)
        };
        let host = json!({"id_str": "9", "username": "ada", "displayname": "Ada", "blue": true});
        let live = space(
            json!({"state": "Running", "title": null, "media_key": "28_3",
                "started_at": 1797933560391i64, "total_live_listeners": 12}),
            host.clone(),
        );
        assert_eq!(post(&live).body, Some("Join us".into()));
        assert_eq!(
            quote_of(&live),
            json!({
                "author": {"name": "Ada", "handle": "ada",
                    "badges": [{"label": "Verified", "icon": "check", "tone": "info"}]},
                "kind": "space",
                "published_at": "2026-12-22T09:59:20.391Z",
                // X names a Space without a title after its host.
                "title": "Ada's Space",
                "media": [{"type": "video", "url": "/api/v1/media/x/28_3", "stream": true,
                    "live": true, "views": 12, "audio": true}],
                "url": "https://x.com/i/spaces/1NgEVLBlQMZQvj"
            })
        );
        // Else after their handle.
        let unnamed = space(
            json!({"state": "Running", "media_key": "28_3"}),
            json!({"id_str": "9", "username": "ada", "displayname": null}),
        );
        assert_eq!(quote_of(&unnamed)["title"], "ada's Space");

        let ended = space(
            json!({"state": "Ended", "title": "Office hours", "media_key": "28_3",
                "is_space_available_for_replay": false, "total_replay_watched": 0}),
            host.clone(),
        );
        let quote = quote_of(&ended);
        assert_eq!(quote["title"], "Office hours");
        assert_eq!(quote["text"], "Ended. No replay.");
        assert_eq!(quote["media"], json!(null));

        // A Space X was not asked about is unknown but for its id: the link stays.
        let unasked = space(json!(null), json!(null));
        let shown = post(&unasked);
        assert_eq!(shown.quote, None);
        assert!(matches!(shown.body, Some(FeedText::Rich(_))));
        // It is asked about later. Told of, the stored post shows it, as if
        // it had been read so: the link leaves its text.
        let mut told = unfinished(&unasked).unwrap().clone();
        assert!(told.untold());
        let mut payload = item(&unasked).unwrap().payload;
        assert!(!replace_playing(&mut payload, &told, true));
        assert_eq!(payload, item(&unasked).unwrap().payload);
        told.info = live.playing.as_ref().unwrap().info.clone();
        told.user = live.playing.as_ref().unwrap().user.clone();
        assert!(!told.untold());
        assert!(replace_playing(&mut payload, &told, true));
        assert_eq!(payload, item(&live).unwrap().payload);
        assert!(!replace_playing(&mut payload, &told, true));
        // And so is one without a host to name.
        let hostless = space(
            json!({"state": "Running", "media_key": "28_3"}),
            json!(null),
        );
        assert_eq!(post(&hostless).quote, None);
    }

    #[test]
    fn a_quoted_posts_broadcast_shows_inside_it() {
        let inner = broadcast_post(json!({"broadcast_state": "RUNNING"}), json!(null));
        let mut tweet = by_id("1900000000000000001");
        tweet.quoted_tweet_id_str = Some("1".into());
        tweet.quoted_tweet = Some(Box::new(inner));
        let quote = quote_of(&tweet);
        assert_eq!(quote["text"], "WhaleWatch is on");
        assert_eq!(quote["kind"], json!(null));
        assert_eq!(quote["quote"]["kind"], "broadcast");
        assert_eq!(quote["quote"]["media"][0]["live"], true);
        assert_eq!(unfinished(&tweet).unwrap().id, "2JQdPNdkQbZJlR");

        // Once it has ended, the stored post is told so, where it shows it.
        let mut payload = item(&tweet).unwrap().payload;
        let mut ended = tweet
            .quoted_tweet
            .as_ref()
            .unwrap()
            .playing
            .clone()
            .unwrap();
        ended.info = serde_json::from_value(json!({
            "state": "ENDED", "start_ms": 1000, "end_ms": 61000, "total_watched": 5
        }))
        .unwrap();
        assert!(replace_playing(&mut payload, &ended, false));
        let media = &payload["quote"]["quote"]["media"][0];
        assert_eq!(media["live"], json!(null));
        assert_eq!(media["duration"], 60.0);
        assert_eq!(media["views"], 5);
        // Told again, nothing changes; and a post showing another is left alone.
        assert!(!replace_playing(&mut payload, &ended, false));
        let mut other = ended.clone();
        other.id = "another".into();
        assert!(!replace_playing(&mut payload, &other, false));
        let mut plain = item(&by_id("1900000000000000001")).unwrap().payload;
        assert!(!replace_playing(&mut plain, &ended, false));

        // A quoted post's Space that X tells of only later goes inside it, and
        // its link leaves the quoted post's text, whatever stood around it.
        let mut quoting = by_id("1900000000000000001");
        quoting.quoted_tweet_id_str = Some("9".into());
        quoting.quoted_tweet = Some(Box::new(
            read(json!({
                "status": "ok",
                "tweets": [{
                    "id_str": "9",
                    "user": {"id_str": "9", "username": "ada", "displayname": "Ada"},
                    "rawContent": "Join us https://t.co/sp tonight, @bo https://t.co/other",
                    "links": [
                        {"url": "https://x.com/i/spaces/1sPaCe/peek?s=20", "tcourl": "https://t.co/sp"},
                        {"url": "https://example.com/a", "text": "example.com/a", "tcourl": "https://t.co/other"}
                    ],
                    "mentionedUsers": [{"id_str": "3", "username": "bo", "displayname": "Bo"}]
                }],
                "broadcasts": {"9": {"kind": "space", "id": "1sPaCe", "card": {"id": "1sPaCe"}}}
            }))
            .remove(0),
        ));
        let mut payload = item(&quoting).unwrap().payload;
        assert_eq!(payload["quote"]["quote"], json!(null));
        let mut told = unfinished(&quoting).unwrap().clone();
        told.info =
            serde_json::from_value(json!({"state": "Running", "media_key": "28_5"})).unwrap();
        told.user =
            serde_json::from_value(json!({"username": "ada", "displayname": "Ada"})).unwrap();
        // Not into a post that is not known to have been stored without it.
        assert!(!replace_playing(&mut payload, &told, false));
        assert!(replace_playing(&mut payload, &told, true));
        assert_eq!(payload["quote"]["quote"]["kind"], "space");
        assert_eq!(
            payload["quote"]["text"],
            json!([
                {"text": "Join us tonight, "},
                {"text": "@bo", "link": "https://x.com/bo"},
                {"text": " "},
                {"text": "example.com/a", "link": "https://example.com/a"}
            ])
        );
        assert_eq!(payload["body"], item(&quoting).unwrap().payload["body"]);

        // A post that quotes something shows that, not its own card's broadcast.
        let mut own = broadcast_post(json!({"broadcast_state": "RUNNING"}), json!(null));
        own.quoted_tweet_id_str = Some("5".into());
        assert_eq!(quote_of(&own)["unavailable"], "unknown");
        assert_eq!(unfinished(&own), None);
    }

    /// X's translation of a post from Chinese, as the bridge passes it on.
    fn translated(text: &str, urls: serde_json::Value) -> serde_json::Value {
        json!({
            "translation": text, "source_language": "zh", "destination_language": "en",
            "entities": {"hashtags": [], "symbols": [], "urls": urls, "user_mentions": []}
        })
    }

    #[test]
    fn a_translation_is_read_as_the_text_is() {
        // A reply with a picture: X translates the text it displays, without
        // the handle answered and the picture's link, and names the links
        // that are left.
        let tweets = read(json!({
            "status": "ok",
            "tweets": [{
                "id_str": "1", "date": "2026-12-21T16:30:00+00:00",
                "user": {"id_str": "9", "username": "ada", "displayname": "Ada"},
                "rawContent": "@bo 好吧 &amp; @cy 看 https://t.co/a #猫 https://t.co/pic",
                "inReplyToTweetIdStr": "5",
                "inReplyToUser": {"id_str": "3", "username": "bo", "displayname": "Bo"},
                "displayTextRange": [4, 30],
                "links": [{"url": "https://example.com/a", "text": "example.com/a", "tcourl": "https://t.co/a"}],
                "media": {"photos": [
                    {"shortUrl": "https://t.co/pic", "url": "https://pbs.twimg.com/media/p.jpg"}
                ]}
            }],
            "translations": {"1": translated(
                "Okay &amp; @cy look at https://t.co/a #cat",
                json!([{
                    "url": "https://t.co/a", "expanded_url": "https://example.com/a",
                    "display_url": "example.com/a", "indices": [22, 36]
                }])
            )}
        }));
        let shown = post(&tweets[0]);
        assert_eq!(
            serde_json::to_value(&shown.body).unwrap(),
            json!([
                {"text": "好吧 & "},
                {"text": "@cy", "link": "https://x.com/cy"},
                {"text": " 看 "},
                {"text": "example.com/a", "link": "https://example.com/a"},
                {"text": " "},
                {"text": "#猫", "link": "https://x.com/hashtag/%E7%8C%AB"}
            ])
        );
        assert_eq!(
            serde_json::to_value(&shown.translation).unwrap(),
            json!({
                "text": [
                    {"text": "Okay & "},
                    {"text": "@cy", "link": "https://x.com/cy"},
                    {"text": " look at "},
                    {"text": "example.com/a", "link": "https://example.com/a"},
                    {"text": " "},
                    {"text": "#cat", "link": "https://x.com/hashtag/cat"}
                ],
                "source_language": "zh"
            })
        );
        // It is in the stored post, beside the text.
        let payload = item(&tweets[0]).unwrap().payload;
        assert_eq!(payload["translation"]["source_language"], "zh");
        assert_eq!(payload["body"][0]["text"], "好吧 & ");
    }

    #[test]
    fn a_translation_keeps_no_link_the_text_leaves_out() {
        // The link to the quoted post, which X leaves in the translation and
        // names among its links: out, as it is out of the text.
        let mut tweet = by_id("1900000000000000005");
        tweet.translation = Some(
            serde_json::from_value(translated(
                "Vale la pena https://t.co/quote5",
                json!([{
                    "url": "https://t.co/quote5",
                    "expanded_url": "https://x.com/graceloop/status/1890000000000000000",
                    "display_url": "x.com/graceloop/status…"
                }]),
            ))
            .unwrap(),
        );
        let shown = post(&tweet);
        assert_eq!(shown.body, Some("Worth a read".into()));
        assert_eq!(
            shown.translation,
            Some(FeedTranslation::new("Vale la pena").source_language("zh"))
        );

        // A link X does not name with the translation is the post's own.
        let mut tweet = by_id("1900000000000000001");
        tweet.translation = Some(
            serde_json::from_value(translated("Notes: https://t.co/notes", json!([]))).unwrap(),
        );
        assert_eq!(
            serde_json::to_value(post(&tweet).translation.unwrap().text).unwrap(),
            json!([
                {"text": "Notes: "},
                {"text": "example.com/notes", "link": "https://example.com/notes?ref=x"}
            ])
        );
        // And one that leads nowhere safe stays text.
        tweet.translation = Some(
            serde_json::from_value(translated(
                "Notes: https://t.co/bad",
                json!([{"url": "https://t.co/bad", "expanded_url": "javascript:alert(1)"}]),
            ))
            .unwrap(),
        );
        assert_eq!(
            post(&tweet).translation.unwrap().text,
            "Notes: https://t.co/bad".into()
        );
    }

    #[test]
    fn a_stored_post_takes_the_translations_made_since() {
        let mut tweet: Tweet = serde_json::from_value(serde_json::json!({
            "id_str": "1", "url": "https://x.com/ada/status/1", "rawContent": "eins",
            "user": {"id_str": "1", "username": "ada", "displayname": "Ada"},
            "quotedTweet": {
                "id_str": "2", "url": "https://x.com/ada/status/2", "rawContent": "zwei",
                "user": {"id_str": "1", "username": "ada", "displayname": "Ada"}
            }
        }))
        .unwrap();
        let languages = ["1", "2"].map(|id| (id.to_owned(), "de".to_owned()));
        tweet.attach_untranslated(&languages.into());
        let mut stored = serde_json::to_value(post(&tweet)).unwrap();
        assert_eq!(stored["untranslated"], "de");
        // Newer than the post in hand: it stays.
        stored["metrics"]["likes"] = 9.into();
        assert!(!translate_stored(&mut stored, &tweet));

        let said = |text: &str| Translation {
            translation: text.into(),
            source_language: Some("de".into()),
            destination_language: Some("en".into()),
            ..Translation::default()
        };
        let made = HashMap::from([("2".to_owned(), said("two"))]);
        tweet.translated(&["2".to_owned()], &made);
        assert!(translate_stored(&mut stored, &tweet));
        assert_eq!(stored["quote"]["translation"]["text"], "two");
        assert_eq!(stored["untranslated"], "de", "it has had no turn");
        // One X made none of is not asked about again.
        tweet.translated(&["1".to_owned()], &HashMap::new());
        assert!(translate_stored(&mut stored, &tweet));
        assert_eq!(stored.get("untranslated"), None);
        assert_eq!(stored.get("translation"), None);
        assert_eq!(stored["metrics"]["likes"], 9);
    }

    #[test]
    fn a_translation_that_is_none_is_left_out() {
        let of = |translation: serde_json::Value| -> Option<FeedTranslation> {
            let mut tweet = by_id("1900000000000000008");
            tweet.translation = Some(serde_json::from_value(translation).unwrap());
            post(&tweet).translation
        };
        assert_eq!(
            of(translated("Tabs o espacios?", json!([]))),
            Some(FeedTranslation::new("Tabs o espacios?").source_language("zh"))
        );
        // Without a language, it names none.
        assert_eq!(
            of(json!({"translation": "Tabs o espacios?"})),
            Some(FeedTranslation::new("Tabs o espacios?"))
        );
        // The text over again, nothing at all, and into the language X took
        // the post to be in.
        assert_eq!(of(translated("Tabs or spaces?", json!([]))), None);
        assert_eq!(of(translated("  ", json!([]))), None);
        assert_eq!(
            of(json!({
                "translation": "Tabs, or spaces?", "source_language": "EN", "destination_language": "en"
            })),
            None
        );
        // A post that shows no text has none to stand in for: its media alone.
        let mut media_only = by_id("1900000000000000003");
        media_only.translation =
            Some(serde_json::from_value(translated("A picture", json!([]))).unwrap());
        let shown = post(&media_only);
        assert_eq!((shown.body, shown.translation), (None, None));
        // And a post without one is stored without the field.
        let plain = item(&by_id("1900000000000000008")).unwrap().payload;
        assert_eq!(plain.get("translation"), None);
    }

    #[test]
    fn a_post_with_a_campaigns_phrase_has_its_like_animation() {
        use crate::sources::x::hashflags::Hashflags;

        let flags = Hashflags::running(&["Original Thought"]);
        // A repost shows the original, and goes by the original's text.
        let mut repost = by_id("1900000000000000004");
        repost.attach_hashflags(&flags);
        let animation = post(&repost).like_animation.unwrap();
        assert_eq!(
            animation.url,
            "https://abs.twimg.com/hashflags/Original Thought.json"
        );
        assert!(animation.until.unwrap() > Utc::now());
        repost.raw_content = "RT @graceloop: original thought".into();
        repost.retweeted_tweet.as_mut().unwrap().raw_content = "Another".into();
        assert_eq!(post(&repost).like_animation, None);

        // What a quoted post says is not the post's own.
        let mut quoting = by_id("1900000000000000011");
        quoting.quoted_tweet.as_mut().unwrap().raw_content = "original thought".into();
        quoting.attach_hashflags(&flags);
        assert_eq!(post(&quoting).like_animation, None);
        let payload = serde_json::to_value(post(&quoting)).unwrap();
        assert!(payload.get("like_animation").is_none());
    }

    #[test]
    fn reposted_and_quoted_posts_have_their_own_translations() {
        let said = |text: &str| -> Translation {
            serde_json::from_value(translated(text, json!([]))).unwrap()
        };
        // A repost shows the original, with the original's translation.
        let mut repost = by_id("1900000000000000004");
        repost.translation = Some(said("RT @graceloop: wrong"));
        repost.retweeted_tweet.as_mut().unwrap().translation = Some(said("Der Gedanke"));
        assert_eq!(
            post(&repost).translation,
            Some(FeedTranslation::new("Der Gedanke").source_language("zh"))
        );

        // A quoted post's is in the quote, and so is that of the post it
        // quotes in turn; the post's own is its own.
        let mut quoting = by_id("1900000000000000011");
        let quoted = quoting.quoted_tweet.as_mut().unwrap();
        quoted.translation = Some(said("Das passt https://t.co/q12"));
        let nested = quoted
            .quoted_tweet
            .as_mut()
            .expect("the fixture nests a quote");
        nested.translation = Some(said("Ganz innen"));
        let shown = post(&quoting);
        assert_eq!(shown.translation, None);
        let quote = serde_json::to_value(shown.quote).unwrap();
        assert_eq!(quote["text"], "This matches what I hear");
        assert_eq!(
            quote["translation"],
            json!({"text": "Das passt", "source_language": "zh"})
        );
        assert_eq!(quote["quote"]["translation"]["text"], "Ganz innen");
    }

    #[test]
    fn a_spaces_link_leaves_a_stored_translation_too() {
        let stored = |translation: serde_json::Value| -> (serde_json::Value, Playing) {
            let unasked = read(json!({
                "status": "ok",
                "tweets": [{
                    "id_str": "1", "date": "2026-12-21T16:30:00+00:00",
                    "user": {"id_str": "9", "username": "ada", "displayname": "Ada"},
                    "rawContent": "参加 https://t.co/sp",
                    "links": [{"url": "https://x.com/i/spaces/1NgEVLBlQMZQvj", "tcourl": "https://t.co/sp"}],
                    "card": {"_type": "audiospace", "url": "https://x.com/i/spaces/1NgEVLBlQMZQvj"}
                }],
                "broadcasts": {"1": {
                    "kind": "space", "id": "1NgEVLBlQMZQvj",
                    "card": {"id": "1NgEVLBlQMZQvj", "card_url": "https://t.co/sp"}
                }},
                "translations": {"1": translation}
            }))
            .remove(0);
            let mut told = unfinished(&unasked).unwrap().clone();
            told.info =
                serde_json::from_value(json!({"state": "Running", "media_key": "28_3"})).unwrap();
            told.user =
                serde_json::from_value(json!({"username": "ada", "displayname": "Ada"})).unwrap();
            (item(&unasked).unwrap().payload, told)
        };
        let link = json!([{
            "url": "https://t.co/sp", "expanded_url": "https://x.com/i/spaces/1NgEVLBlQMZQvj",
            "display_url": "x.com/i/spaces/1NgEV…"
        }]);

        // Stored with the link in both; X tells of the Space, and both lose it.
        let (mut payload, told) = stored(translated("Join us https://t.co/sp", link.clone()));
        assert!(matches!(
            payload["translation"]["text"],
            serde_json::Value::Array(_)
        ));
        assert!(replace_playing(&mut payload, &told, true));
        assert_eq!(payload["body"], "参加");
        assert_eq!(
            payload["translation"],
            json!({"text": "Join us", "source_language": "zh"})
        );
        assert_eq!(payload["quote"]["kind"], "space");

        // One that then says what the text does, or nothing, goes whole.
        let (mut payload, told) = stored(translated("参加 https://t.co/sp", link.clone()));
        assert!(replace_playing(&mut payload, &told, true));
        assert_eq!(payload.get("translation"), None);
        let (mut payload, told) = stored(translated("https://t.co/sp", link));
        assert!(replace_playing(&mut payload, &told, true));
        assert_eq!(payload["body"], "参加");
        assert_eq!(payload.get("translation"), None);
    }
}
