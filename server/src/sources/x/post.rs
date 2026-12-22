//! [`XPost`], the payload of every X source, and how a twscrape [`Tweet`]
//! becomes one. The web renderer is `web/src/lib/sources/x/XItem.svelte`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    article::article_text,
    text::{TextContext, feed_text},
    tweet::{Card, Media, Photo, PollCard, SummaryCard, Tweet, User, UserRef},
};
use crate::sources::{
    FeedBadge, FeedBadgeIcon, FeedBadgeTone, FeedImage, FeedLinkPreview, FeedMedia, FeedPoll,
    FeedPollOption, FeedQuote, FeedQuoteUnavailable, FeedReply, FeedRepost, FeedText, FeedUser,
    FeedVideo, MAX_MEDIA, MAX_QUOTE_TEXT, NewItem,
};

/// Videos play inline in small tiles: take the best MP4 up to this bitrate
/// (about 720p on X), in bits per second.
const MAX_VIDEO_BITRATE: u64 = 2_500_000;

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
    /// The post's pictures, videos and GIFs (as videos), in that order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<FeedMedia>>")]
    pub media: Vec<FeedMedia>,
    /// The post this one quotes (with the post that one quotes, once the
    /// bridge has found it), or the X Article it publishes (which has a title).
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
    let (link_preview, card_link) = match &shown.card {
        Some(Card::Summary(card)) => link_preview(card, shown),
        _ => (None, None),
    };
    let mut hidden: Vec<&str> = media_links(&shown.media);
    hidden.extend(quote_link);
    hidden.extend(card_link);

    XPost {
        author: user(&shown.user),
        url: http(&shown.url),
        repost,
        reply: reply(shown),
        body: text(shown, &hidden),
        media: media(&shown.media),
        quote,
        link_preview,
        poll: match &shown.card {
            Some(Card::Poll(card)) => poll(card),
            _ => None,
        },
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
        },
    )
}

/// A post's author, or a reposter. twscrape's placeholder for an author X
/// sent without a profile has no picture and maybe no name.
fn user(user: &User) -> FeedUser {
    let mut out = person(&user.displayname, &user.username);
    if let Some(avatar) = avatar(&user.profile_image_url) {
        out = out.avatar(avatar);
    }
    if let Some(url) = http(&user.url) {
        out = out.url(url);
    }
    out.badges(badges(user))
}

fn person(name: &str, handle: &str) -> FeedUser {
    let name = [name, handle]
        .into_iter()
        .find(|text| !text.trim().is_empty())
        .unwrap_or("Unknown");
    let user = FeedUser::new(name.trim());
    if handle.is_empty() {
        user
    } else {
        user.handle(handle)
    }
}

/// X's 48 px `_normal` avatar as its 400 px rendition: sharp at any size the
/// feed shows it, and in the media viewer.
fn avatar(url: &str) -> Option<String> {
    let url = http(url)?;
    Some(match url.rsplit_once("_normal") {
        Some((start, end)) if end.is_empty() || end.starts_with('.') => {
            format!("{start}_400x400{end}")
        }
        _ => url,
    })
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
    if user.protected == Some(true) {
        badges.push(FeedBadge::new("Protected account").icon(FeedBadgeIcon::Lock));
    }
    badges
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

/// `photo` as a picture, with its size when X gives it; none without an
/// `http(s)` address.
fn picture(photo: &Photo) -> Option<FeedImage> {
    let image = FeedImage::new(http(&photo.url)?);
    Some(match (photo.width, photo.height) {
        (Some(width), Some(height)) => image.size(width, height),
        _ => image,
    })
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
        let mut mp4: Vec<_> = video
            .variants
            .iter()
            .filter(|variant| variant.content_type == "video/mp4" && http(&variant.url).is_some())
            .collect();
        mp4.sort_by_key(|variant| variant.bitrate);
        let best = mp4
            .iter()
            .rev()
            .find(|variant| variant.bitrate <= MAX_VIDEO_BITRATE)
            .or(mp4.first())?;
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
        video = video.poster(poster);
    }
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
        .and_then(|state| article_text(state, MAX_QUOTE_TEXT))
        .or_else(|| filled(&article.preview_text).map(FeedText::from));
    let cover = article.cover_media.as_ref().and_then(|cover| {
        let info = &cover.media_info;
        let image = FeedImage::new(http(&info.original_img_url)?);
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
    let url = match article.id.as_str() {
        "" => http(&tweet.url),
        // The author's handle in the path spares a redirect from /i/article.
        id => Some(match tweet.user.username.as_str() {
            "" => format!("https://x.com/i/article/{id}"),
            username => format!("https://x.com/{username}/article/{id}"),
        }),
    };
    if let Some(url) = url {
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
        return Some(article);
    }
    let quote = quoted_post(quoted);
    // The post the quoted one quotes in turn, which the bridge finds (X
    // names it by its id alone) unless it could not. As deep as quotes show.
    Some(match quoted.quoted_tweet.as_deref() {
        Some(nested) => quote.quote(article(nested).unwrap_or_else(|| quoted_post(nested))),
        None => quote,
    })
}

/// `quoted`, a post X sent inside another, as a quote without one of its own.
fn quoted_post(quoted: &Tweet) -> FeedQuote {
    let mut hidden = media_links(&quoted.media);
    // The post it quotes shows inside it or not at all: never as a link in
    // its text.
    hidden.extend(quote_link(quoted));
    let mut quote = FeedQuote::new(user(&quoted.user)).media(media(&quoted.media));
    if let Some(at) = quoted.date {
        quote = quote.published_at(at);
    }
    if let Some(text) = text(quoted, &hidden) {
        quote = quote.text(text);
    }
    if let Some(url) = http(&quoted.url) {
        quote = quote.url(url);
    }
    quote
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
                    "avatar": "https://pbs.twimg.com/profile_images/42/ada_400x400.jpg",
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
                {"type": "image", "url": "https://pbs.twimg.com/media/a.jpg", "width": 1600, "height": 900, "alt": "A harbour at dusk"},
                {"type": "video", "url": "https://video.twimg.com/ext_tw_video/1/vid/1280x720/b.mp4",
                    "poster": "https://pbs.twimg.com/ext_tw_video_thumb/1/img/b.jpg",
                    "width": 1920, "height": 1080, "duration": 12.5},
                {"type": "video", "url": "https://video.twimg.com/tweet_video/c.mp4",
                    "poster": "https://pbs.twimg.com/tweet_video_thumb/c.jpg", "width": 480, "height": 270,
                    "loop": true}
            ])
        );
        // No account badge, no views.
        assert!(post.author.badges.is_empty());
        assert_eq!(post.metrics.views, None);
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
                    "avatar": "https://pbs.twimg.com/profile_images/7/grace_400x400.png",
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
                    "avatar": "https://pbs.twimg.com/profile_images/7/grace_400x400.png",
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
            FeedUser::new("ghost")
                .handle("ghost")
                .url("https://x.com/ghost")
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
                    "avatar": "https://pbs.twimg.com/profile_images/11/lin_400x400.jpg",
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
                "image": {"url": "https://pbs.twimg.com/card_img/1/cover.jpg"}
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
                    "avatar": "https://pbs.twimg.com/profile_images/42/ada_400x400.jpg",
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
                "media": [{"type": "image", "url": "https://pbs.twimg.com/media/cover.jpg", "width": 750, "height": 300}],
                "url": "https://x.com/adabyte/article/2100000000000000001"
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
            Some("https://x.com/adabyte/article/2100000000000000001")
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
    fn picks_the_best_video_up_to_the_bitrate_cap() {
        let media: Media = serde_json::from_value(json!({
            "videos": [{
                "thumbnailUrl": "https://pbs.twimg.com/t.jpg",
                "duration": 0,
                "variants": [
                    {"contentType": "application/x-mpegURL", "bitrate": 0, "url": "https://video.twimg.com/pl.m3u8"},
                    {"contentType": "video/mp4", "bitrate": 10368000, "url": "https://video.twimg.com/1080.mp4"},
                    {"contentType": "video/mp4", "bitrate": 5000000, "url": "https://video.twimg.com/900.mp4"}
                ]
            }]
        }))
        .unwrap();
        // Nothing fits the cap: the smallest MP4, never the playlist.
        assert_eq!(
            serde_json::to_value(super::media(&media)).unwrap(),
            json!([{"type": "video", "url": "https://video.twimg.com/900.mp4", "poster": "https://pbs.twimg.com/t.jpg"}])
        );
    }

    #[test]
    fn avatars_use_the_large_rendition() {
        assert_eq!(
            avatar("https://pbs.twimg.com/profile_images/1/a_normal.jpg").unwrap(),
            "https://pbs.twimg.com/profile_images/1/a_400x400.jpg"
        );
        assert_eq!(
            avatar("https://pbs.twimg.com/profile_images/1/a_normal").unwrap(),
            "https://pbs.twimg.com/profile_images/1/a_400x400"
        );
        assert_eq!(
            avatar("https://pbs.twimg.com/profile_images/1/not_normal_at_all.jpg").unwrap(),
            "https://pbs.twimg.com/profile_images/1/not_normal_at_all.jpg"
        );
        assert_eq!(avatar(""), None);
        assert_eq!(avatar("data:image/png;base64,AAAA"), None);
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
}
