//! Demo source: synthetic social posts. It needs no credentials or configuration,
//! exercises every part of the pipeline (backlog, live items, in-place updates,
//! persisted state) and is the reference implementation for new sources. Its
//! feeds are not shared: every demo widget gets its own posts. About a third of
//! the posts carry a gallery of 1 to [`MAX_MEDIA`] generated pictures (SVG
//! data URLs), animated images (GIF, APNG, WebP) and short clips, some only
//! clips; about one such post in four is media-only, without text. The
//! animations, clips and posters ship with the web app
//! (`web/static/demo/`), so nothing is fetched from elsewhere. About one post
//! in eight carries a note (context, a content warning or a correction), about
//! one post (and quoted post) in five with a gallery has other authors tagged
//! in it ([`tagged`]), about one in six with a gallery says it was made with AI,
//! and one in twelve that it is paid for or a parody ([`disclosures`]), about
//! one in four replies to one or more of the other demo authors, about one in
//! six was reposted by some of them, and about one in six quotes a post by one
//! of them (about one such quote in eight is unavailable, and about one in
//! four quotes a post by a third author in turn). Most demo authors carry badges beside their name (a verified
//! check, a bot tag, a staff shield, an organization's logo, ...). About one
//! post (and quoted post) in three formats a few runs of
//! words: bold, italic, underlined, struck through, inline code or a link, often
//! several at once. About one in eight is structured: a heading now and then, a
//! paragraph, a list (sometimes nested) and/or a code block, and now and then a
//! block quote. About one post in four without a gallery links to a made-up
//! article, shown as a link preview (mostly with a generated cover picture).
//! About one post in eight without a gallery or link asks a question with a
//! poll, shown as its results: options with a label, an emoji or both (and, in
//! two of the polls, a picture), open or closed, its votes growing while it is
//! open. About one post in five with none of those, and quoting nothing, carries
//! a broadcast or an audio room ([`broadcast`]), by its author or another: one
//! of the clips, live or ended, or a cover alone for one not started. About
//! one post (and quoted post) with text in ten is written in another language
//! and carries its translation ([`foreign`]). About one post in five that
//! shows nothing else below its text names a made-up asset by its cashtag and
//! carries its stock card ([`stock`]), whose price and chart [`DemoStocks`]
//! makes up. About one post in six goes on the post before it as a thread
//! ([`goes_on`]): by the same author, as a reply to that very post, which the
//! web app shows as one post. About one text in six opens by mentioning other
//! authors ([`mention`]); who each author is, for the preview of their
//! profile, [`DemoProfiles`] tells. What a post replies to, for the preview of
//! it, [`DemoPosts`] makes up.

use std::{
    collections::{BTreeSet, VecDeque},
    time::Duration,
};

use async_trait::async_trait;
use chrono::{DateTime, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    FeedAnimation, FeedBadge, FeedBadgeIcon, FeedBadgeTone, FeedBlock, FeedContext, FeedDisclosure,
    FeedDisclosureKind, FeedIcon, FeedImage, FeedLinkPreview, FeedListItem, FeedMedia, FeedNote,
    FeedNoteTone, FeedPoll, FeedPollOption, FeedPost, FeedProfile, FeedQuote, FeedQuoteKind,
    FeedQuoteUnavailable, FeedReply, FeedRepost, FeedSpan, FeedStock, FeedText, FeedTranslation,
    FeedUser, FeedVideo, MAX_MEDIA, NewItem, PostResolver, Posted, ProfileResolver, Profiled,
    Quoted, Source, SourceMeta, SourceOutput, StockQuote, StockResolver,
};

pub struct DemoSource;

/// Persisted between restarts via `FeedContext::{load,save}_state`.
#[derive(Debug, Default, Serialize, Deserialize)]
struct DemoState {
    counter: u64,
    /// The post made last, which the next may go on as a thread; none after a
    /// repost (and in a state saved before there were threads).
    #[serde(default)]
    last: Option<Last>,
}

/// The post made last, as the post after it needs it to go on from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Last {
    /// Its author, an index into [`AUTHORS`].
    author: usize,
    /// Its number, which its link ends with.
    n: u64,
    /// How many posts long its thread is so far: 1 for a post in none.
    length: u8,
}

/// The most posts of a thread.
const MAX_THREAD: u8 = 5;

/// Item payload. The web renderer is `web/src/lib/sources/demo/DemoItem.svelte`.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DemoPost {
    pub author: DemoAuthor,
    /// Link to the post (`http(s)`): a click anywhere on the post outside its
    /// links and controls opens it in a new tab, and so does its timestamp.
    /// Absent in posts stored before posts had links.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
    /// Who reposted the post, shown above it; absent on most posts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repost: Option<FeedRepost>,
    /// Whom the post replies to, shown above it; absent on most posts. A post
    /// that goes on a thread replies to its own author, with the link of the
    /// post before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reply: Option<FeedReply>,
    /// The post's text: plain, formatted (about one post in three) or
    /// structured in blocks (about one in eight). Absent on a media-only post
    /// (about one post with a gallery in four), which always has a gallery.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub body: Option<FeedText>,
    /// The text in English, for a post written in another language (about
    /// one post with text in ten): shown in the text's place, which a button
    /// brings back. Absent on every other post.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub translation: Option<FeedTranslation>,
    /// Pictures and videos attached to the post, in order; absent when there
    /// are none (and in posts stored before galleries existed).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<FeedMedia>>")]
    pub media: Vec<FeedMedia>,
    /// The other authors tagged in the gallery, named below it; absent on
    /// most posts (and on every post without a gallery).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<FeedUser>>")]
    pub tagged: Vec<FeedUser>,
    /// What the post says about itself ("Made with AI"), shown below its text
    /// and gallery; absent on most posts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<FeedDisclosure>>")]
    pub disclosures: Vec<FeedDisclosure>,
    /// A post by another author that this one quotes, shown inside it below
    /// its text and gallery; absent on most posts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub quote: Option<FeedQuote>,
    /// A preview of the page the post links to, shown inside it below its
    /// text; absent on most posts (and on every post with a gallery).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub link_preview: Option<FeedLinkPreview>,
    /// The results of a poll the post asks (its text is the question), shown
    /// inside it below its text; absent on most posts (and on every post with a
    /// gallery or a link preview).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub poll: Option<FeedPoll>,
    /// The made-up asset the post's text names by its cashtag, shown inside
    /// it below its text as a stock card; absent on most posts (and on every
    /// post that shows anything else there).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stock: Option<FeedStock>,
    /// A note shown below the post; absent on most posts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<FeedNote>,
    /// What the likes play in place of their plain heart (about one post in
    /// eight); absent on every other post.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub like_animation: Option<FeedAnimation>,
    pub metrics: DemoMetrics,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DemoAuthor {
    pub name: String,
    pub handle: String,
    /// Avatar background hue, 0-359.
    pub avatar_hue: u16,
    /// Avatar picture (an SVG data URL); a click opens it in the media viewer.
    /// Absent in posts stored before authors had pictures, which show initials.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub avatar: Option<String>,
    /// Link to the author's profile (`http(s)`); their avatar, name and handle
    /// open it in a new tab. Absent in posts stored before authors had links.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
    /// Badges shown after the author's name, such as a verified check; absent
    /// for some authors (and in posts stored before authors had badges).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<FeedBadge>>")]
    pub badges: Vec<FeedBadge>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DemoMetrics {
    pub replies: u32,
    pub reposts: u32,
    pub likes: u32,
}

const BACKLOG: u64 = 12;
const RECENT: usize = 20;
/// Range of the random pause between posts, in milliseconds.
const GAP_MS: std::ops::RangeInclusive<u64> = 1_000..=10_000;

/// A random pause before the next post.
fn gap() -> Duration {
    Duration::from_millis(fastrand::u64(GAP_MS))
}

/// Pause between rounds of engagement on recent posts, while the next post is awaited.
const ENGAGEMENT_EVERY: Duration = Duration::from_secs(1);
/// How many of the newest posts half of the engagement goes to: those at the top of a feed.
const NEWEST: usize = 4;

/// Some engagement on one to three of the `recent` posts (newest first), the newest above all:
/// the posts as they are now, each once.
fn engage(recent: &mut VecDeque<(NewItem, DemoPost)>) -> anyhow::Result<Vec<NewItem>> {
    let mut picked = BTreeSet::new();
    if !recent.is_empty() {
        for _ in 0..fastrand::usize(1..=3) {
            let among = if fastrand::bool() {
                recent.len().min(NEWEST)
            } else {
                recent.len()
            };
            picked.insert(fastrand::usize(..among));
        }
    }
    let mut changed = Vec::with_capacity(picked.len());
    for index in picked {
        let (item, post) = &mut recent[index];
        post.metrics.likes += fastrand::u32(1..25);
        post.metrics.reposts += fastrand::u32(0..6);
        post.metrics.replies += fastrand::u32(0..3);
        if let Some(poll) = &mut post.poll {
            vote(poll, Utc::now());
        }
        item.payload = serde_json::to_value(&*post)?;
        changed.push(item.clone());
    }
    Ok(changed)
}

#[async_trait]
impl Source for DemoSource {
    fn meta(&self) -> SourceMeta {
        SourceMeta {
            id: "demo".into(),
            name: "Demo".into(),
            description: "Synthetic posts for trying out Overlord. No account needed.".into(),
            fields: vec![],
            output: SourceOutput::Feed,
        }
    }

    fn shared(&self) -> bool {
        false
    }

    async fn run(&self, ctx: FeedContext) -> anyhow::Result<()> {
        let mut state: DemoState = ctx.load_state().await?;
        let mut recent: VecDeque<(NewItem, DemoPost)> = VecDeque::with_capacity(RECENT);

        if state.counter == 0 {
            // Seed a backlog so a new widget is not empty: random gaps back from now.
            let now = Utc::now();
            let mut age = Duration::ZERO;
            let times: Vec<DateTime<Utc>> = (0..BACKLOG)
                .map(|_| {
                    age += gap();
                    now - age
                })
                .collect();
            let backlog: Vec<NewItem> = times
                .into_iter()
                .rev()
                .map(|published_at| {
                    state.counter += 1;
                    let (item, post, last) =
                        generate_after(state.counter, published_at, state.last);
                    state.last = last;
                    recent.push_front((item.clone(), post));
                    item
                })
                .collect();
            ctx.emit(backlog).await?;
            ctx.save_state(&state).await?;
        }

        let mut until_post = gap();
        while ctx.sleep(until_post.min(ENGAGEMENT_EVERY)).await {
            let mut batch = engage(&mut recent)?;
            if until_post > ENGAGEMENT_EVERY {
                until_post -= ENGAGEMENT_EVERY;
                ctx.emit(batch).await?;
                continue;
            }
            until_post = gap();

            state.counter += 1;
            let (item, post, last) = generate_after(state.counter, Utc::now(), state.last);
            state.last = last;
            batch.push(item.clone());
            if recent.len() == RECENT {
                recent.pop_back();
            }
            recent.push_front((item, post));

            ctx.emit(batch).await?;
            ctx.save_state(&state).await?;
        }
        Ok(())
    }
}

pub(super) const AUTHORS: &[(&str, &str)] = &[
    ("Ada Byte", "adabyte"),
    ("Grace Loop", "graceloop"),
    ("Linus Packet", "lpacket"),
    ("Margo Stack", "margostack"),
    ("Ken Thread 🧵", "kthread"),
    ("Barbara Heap", "bheap"),
    ("Dennis Pointer", "dpointer"),
    ("Radia Mesh", "radiamesh"),
];

const WORDS: &[&str] = &[
    "lorem",
    "ipsum",
    "dolor",
    "sit",
    "amet",
    "consectetur",
    "adipiscing",
    "elit",
    "sed",
    "do",
    "eiusmod",
    "tempor",
    "incididunt",
    "ut",
    "labore",
    "et",
    "dolore",
    "magna",
    "aliqua",
    "enim",
    "ad",
    "minim",
    "veniam",
    "quis",
    "nostrud",
    "exercitation",
    "ullamco",
    "laboris",
    "nisi",
    "aliquip",
    "ex",
    "ea",
    "commodo",
    "consequat",
    "duis",
    "aute",
    "irure",
    "in",
    "reprehenderit",
    "voluptate",
    "velit",
    "esse",
    "cillum",
    "eu",
    "fugiat",
    "nulla",
    "pariatur",
    "excepteur",
    "sint",
    "occaecat",
    "cupidatat",
    "non",
    "proident",
    "sunt",
    "culpa",
    "qui",
    "officia",
    "deserunt",
    "mollit",
    "anim",
    "id",
    "est",
    "laborum",
];

/// `count` random lorem words, the first capitalized.
fn words(count: usize) -> String {
    let words: Vec<&str> = (0..count)
        .map(|_| WORDS[fastrand::usize(..WORDS.len())])
        .collect();
    let text = words.join(" ");
    let mut chars = text.chars();
    let first = chars.next().expect("text is not empty");
    format!("{}{}", first.to_uppercase(), chars.as_str())
}

/// Lorem ipsum of `count` sentences, each 3-16 words long.
fn sentences(count: std::ops::RangeInclusive<usize>) -> String {
    let sentences: Vec<String> = (0..fastrand::usize(count))
        .map(|_| format!("{}.", words(fastrand::usize(3..=16))))
        .collect();
    sentences.join(" ")
}

/// Lorem ipsum of 1-4 sentences.
fn lorem() -> String {
    sentences(1..=4)
}

/// One to three random marks on `span`: bold, italic, underline,
/// strikethrough, inline code and a link to an `example.com` page, in any mix.
fn format_span(mut span: FeedSpan) -> FeedSpan {
    let marks = fastrand::usize(1..=3);
    let mut kinds = [0u8, 1, 2, 3, 4, 5];
    fastrand::shuffle(&mut kinds);
    for kind in &kinds[..marks] {
        span = match kind {
            0 => span.bold(),
            1 => span.italic(),
            2 => span.underline(),
            3 => span.strike(),
            4 => span.code(),
            _ => {
                let slug = span.text.to_lowercase().replace(' ', "-");
                span.link(format!("https://example.com/{slug}"))
            }
        };
    }
    span
}

/// `text` as spans, with zero to three runs of one to three words formatted
/// ([`format_span`]), without the full stop that may end them.
fn format_words(text: &str) -> Vec<FeedSpan> {
    let words: Vec<&str> = text.split(' ').collect();
    let mut spans = Vec::new();
    let mut plain = String::new();
    let mut runs = 0;
    let mut index = 0;
    while index < words.len() {
        if index > 0 {
            plain.push(' ');
        }
        if runs < 3 && fastrand::u8(..4) == 0 {
            let len = fastrand::usize(1..=3).min(words.len() - index);
            let run = words[index..index + len].join(" ");
            let (run, stop) = match run.strip_suffix('.') {
                Some(run) => (run.to_owned(), "."),
                None => (run, ""),
            };
            if !plain.is_empty() {
                spans.push(FeedSpan::new(std::mem::take(&mut plain)));
            }
            spans.push(format_span(FeedSpan::new(run)));
            plain.push_str(stop);
            runs += 1;
            index += len;
        } else {
            plain.push_str(words[index]);
            index += 1;
        }
    }
    if !plain.is_empty() {
        spans.push(FeedSpan::new(plain));
    }
    spans
}

/// The demo code blocks: language (if labelled) and code. One has a long line,
/// to scroll sideways.
const CODE: &[(Option<&str>, &str)] = &[
    (
        Some("rust"),
        "fn main() {\n    let feed = Feed::new(\"demo\");\n    for item in feed.items() {\n        println!(\"{}\", item.title);\n    }\n}",
    ),
    (
        Some("ts"),
        "const store = feedStore(widget.feed.id);\n$effect(() => store.retain());",
    ),
    (
        Some("sh"),
        "curl -s 'https://example.com/api/v1/feeds/0193b6f0-0000-7000-8000-000000000000/items?limit=50' | jq '.items[].payload.body'",
    ),
    (
        Some("json"),
        "{\n  \"type\": \"code\",\n  \"text\": \"cargo test\",\n  \"language\": \"sh\"\n}",
    ),
    (
        None,
        "$ docker compose up -d\n[+] Running 3/3\n ✔ Container db      Healthy\n ✔ Container server  Started",
    ),
];

/// Two to four list items of a few words each, some formatted.
fn list_items() -> Vec<FeedListItem> {
    (0..fastrand::usize(2..=4))
        .map(|_| format_words(&words(fastrand::usize(2..=7))).into())
        .collect()
}

/// A structured post: a heading now and then, a paragraph, then a bulleted or
/// numbered list (whose last item sometimes holds a nested list), a code
/// block, or both, and a block quote now and then.
fn structured() -> FeedText {
    let mut blocks = Vec::new();
    if fastrand::bool() {
        let level = fastrand::u8(1..=3);
        blocks.push(FeedBlock::heading(
            level,
            [FeedSpan::new(words(fastrand::usize(2..=5)))],
        ));
    }
    blocks.push(FeedBlock::paragraph(format_words(&sentences(1..=2))));
    let (list, code) = match fastrand::u8(..3) {
        0 => (true, false),
        1 => (false, true),
        _ => (true, true),
    };
    if list {
        let mut items = list_items();
        if fastrand::u8(..3) == 0 {
            let nested = FeedBlock::bullets(list_items());
            items.last_mut().expect("a list has items").0.push(nested);
        }
        blocks.push(if fastrand::bool() {
            FeedBlock::bullets(items)
        } else {
            FeedBlock::numbered(if fastrand::u8(..4) == 0 { 3 } else { 1 }, items)
        });
    }
    if code {
        let (language, text) = CODE[fastrand::usize(..CODE.len())];
        blocks.push(FeedBlock::code(text, language));
    }
    if fastrand::u8(..3) == 0 {
        // After the paragraph, so the post still opens with its own words.
        let quote = FeedBlock::blockquote([FeedBlock::paragraph(format_words(&sentences(1..=2)))]);
        let paragraph = blocks
            .iter()
            .position(|b| matches!(b, FeedBlock::Paragraph { .. }))
            .expect("a structured post has a paragraph");
        let at = fastrand::usize(paragraph + 1..=blocks.len());
        blocks.insert(at, quote);
    }
    FeedText::blocks(blocks)
}

/// Emoji a demo post may end with (the web app draws them with Twemoji): single
/// ones, a skin tone, ZWJ sequences, a flag and one written with U+FE0F.
const EMOJI: &[&str] = &[
    "🎉",
    "🚀",
    "🔥",
    "👀",
    "✨",
    "🙌",
    "😅",
    "🤔",
    "☕",
    "❤️",
    "👍🏽",
    "🧑‍💻",
    "🏳️‍🌈",
    "🇳🇱",
];

/// `count` random emoji, side by side.
fn emoji_run(count: std::ops::RangeInclusive<usize>) -> String {
    (0..fastrand::usize(count))
        .map(|_| EMOJI[fastrand::usize(..EMOJI.len())])
        .collect()
}

/// `text` with emoji between its words on about one post in three: one or
/// two runs of one or two emoji, each after a word other than the last.
fn emoji_between(text: &str) -> String {
    let mut words: Vec<String> = text.split(' ').map(String::from).collect();
    if words.len() < 2 || fastrand::u8(..3) != 0 {
        return text.to_owned();
    }
    for _ in 0..fastrand::usize(1..=2) {
        let index = fastrand::usize(..words.len() - 1);
        words[index].push(' ');
        words[index].push_str(&emoji_run(1..=2));
    }
    words.join(" ")
}

/// One to three emoji after a space on about one post in four, else nothing.
fn emoji_tail() -> String {
    if fastrand::u8(..4) != 0 {
        return String::new();
    }
    format!(" {}", emoji_run(1..=3))
}

/// About one post in eight is [`structured`]. Otherwise lorem ipsum
/// ([`lorem`]), with a few runs of words formatted ([`format_words`]) on
/// about one post in three, emoji between the words of about one in three
/// ([`emoji_between`]) and at the end of about one in four ([`emoji_tail`]).
fn body() -> FeedText {
    if fastrand::u8(..8) == 0 {
        return structured();
    }
    let text = emoji_between(&lorem());
    let tail = emoji_tail();
    if fastrand::u8(..3) != 0 {
        return format!("{text}{tail}").into();
    }
    let mut spans = format_words(&text);
    if spans == [FeedSpan::new(text.clone())] {
        return format!("{text}{tail}").into();
    }
    if !tail.is_empty() {
        match spans.last_mut() {
            Some(last) if last == &FeedSpan::new(last.text.clone()) => last.text.push_str(&tail),
            _ => spans.push(FeedSpan::new(tail)),
        }
    }
    FeedText::rich(spans)
}

/// `text`, by `author` (an index into [`AUTHORS`]). About one in six opens
/// with a sentence that mentions one or two other authors, each linked to
/// their profile, as a network's own mentions are. Text in blocks is left as
/// it is.
fn mention(author: usize, text: FeedText) -> FeedText {
    if fastrand::u8(..6) != 0 {
        return text;
    }
    let rest = match text {
        FeedText::Plain(text) => vec![FeedSpan::new(text)],
        FeedText::Rich(spans) => spans,
        FeedText::Blocks(_) => return text,
    };
    let handles: Vec<FeedSpan> = other_authors(author, fastrand::usize(1..=2))
        .into_iter()
        .filter_map(|user| Some(handle_span(&user.handle?)))
        .collect();
    let mut spans = vec![FeedSpan::new(format!("{} ", words(fastrand::usize(1..=4))))];
    for (index, handle) in handles.into_iter().enumerate() {
        if index > 0 {
            spans.push(FeedSpan::new(" and "));
        }
        spans.push(handle);
    }
    let end = words(fastrand::usize(2..=5)).to_lowercase();
    spans.push(FeedSpan::new(format!(" {end}. ")));
    spans.extend(rest);
    FeedText::rich(spans)
}

/// What the likes of some demo posts play: a star that turns into a heart, a
/// file of the web app's (`web/static/demo/`).
const LIKE_ANIMATION: &str = "/demo/like.json";

/// The demo hashtags that have a picture after them, and its hue.
pub(super) const FLAGGED: &[(&str, u16)] = &[("RustLang", 18), ("ShipItFriday", 210)];

/// The picture of the [`FLAGGED`] hashtag `tag` (without its `#`), if it is
/// one: its first letter on a disc, as an SVG data URL.
pub(super) fn hashtag_icon(tag: &str) -> Option<FeedIcon> {
    let (tag, hue) = FLAGGED.iter().find(|(name, _)| *name == tag)?;
    let letter = tag.chars().next()?;
    Some(FeedIcon::new(svg_data_url(&format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='72' height='72' viewBox='0 0 72 72'>\
         <circle cx='36' cy='36' r='34' fill='hsl({hue},75%,42%)'/>\
         <text x='36' y='38' text-anchor='middle' dominant-baseline='middle' \
         font-family='sans-serif' font-size='44' font-weight='600' fill='white'>{letter}</text></svg>"
    ))))
}

/// The hashtag `tag` (without its `#`): a link to its page, with its picture
/// if it has one.
fn hashtag_span(tag: &str) -> FeedSpan {
    let mut span =
        FeedSpan::new(format!("#{tag}")).link(format!("https://example.com/hashtag/{tag}"));
    span.icon = hashtag_icon(tag);
    span
}

/// `text`, which about one time in eight ends with a hashtag: a [`FLAGGED`]
/// one, or one without a picture. Text in blocks is left as it is.
fn hashtag(text: FeedText) -> FeedText {
    if fastrand::u8(..8) != 0 {
        return text;
    }
    let mut spans = match text {
        FeedText::Plain(text) => vec![FeedSpan::new(text)],
        FeedText::Rich(spans) => spans,
        FeedText::Blocks(_) => return text,
    };
    let tag = FLAGGED
        .get(fastrand::usize(..=FLAGGED.len()))
        .map_or("LoremIpsum", |(tag, _)| *tag);
    spans.push(" ".into());
    spans.push(hashtag_span(tag));
    FeedText::rich(spans)
}

/// A mention of the author with `handle`: a link to their profile.
fn handle_span(handle: &str) -> FeedSpan {
    FeedSpan::new(format!("@{handle}")).link(profile_url(handle))
}

/// The demo posts in other languages: the language's code (none for one
/// whose language nobody named), the text and its translation.
const FOREIGN: &[(Option<&str>, &str, &str)] = &[
    (
        Some("ja"),
        "新しいビルドが通りました。今日はもう寝ます。",
        "The new build passed. I'm going to bed for today.",
    ),
    (
        Some("de"),
        "Der Kaffee ist alle, und der Build läuft immer noch.",
        "The coffee is gone, and the build is still running.",
    ),
    (
        Some("es"),
        "Hoy por fin cerramos el error más antiguo del proyecto.",
        "Today we finally closed the oldest bug in the project.",
    ),
    (
        Some("fr"),
        "Qui a encore cassé la branche principale ?\nJe ne juge pas, je demande.",
        "Who broke the main branch again?\nI'm not judging, I'm asking.",
    ),
    (
        Some("pt-BR"),
        "Deploy na sexta-feira: o que poderia dar errado?",
        "Deploying on a Friday: what could go wrong?",
    ),
    (
        Some("ko"),
        "테스트가 전부 통과했어요. 믿기지 않네요.",
        "All the tests passed. I can't believe it.",
    ),
    (
        Some("ar"),
        "انتهت المراجعة أخيرًا، شكرًا للجميع.",
        "The review is finally done, thanks everyone.",
    ),
    (
        Some("zh"),
        "文档写完了，代码还没开始。",
        "The docs are finished; the code hasn't been started.",
    ),
    (
        None,
        "Mi ne komprenas la eraron, sed ĝi malaperis.",
        "I don't understand the error, but it went away.",
    ),
];

/// For about one text in ten: one of the [`FOREIGN`] posts in its place, with
/// its translation.
fn foreign() -> Option<(FeedText, FeedTranslation)> {
    if fastrand::u8(..10) != 0 {
        return None;
    }
    let (language, text, translated) = FOREIGN[fastrand::usize(..FOREIGN.len())];
    let translation = FeedTranslation::new(translated);
    let translation = match language {
        Some(code) => translation.source_language(code),
        None => translation,
    };
    Some((text.into(), translation))
}

/// How many items a post with a gallery has: mostly a few, now and then many.
fn media_count() -> usize {
    match fastrand::u8(..100) {
        0..=34 => 1,
        35..=49 => 2,
        50..=61 => 3,
        62..=73 => 4,
        74..=87 => fastrand::usize(5..=9),
        _ => fastrand::usize(10..=MAX_MEDIA),
    }
}

/// Intrinsic sizes of the pictures: square, landscape and portrait.
const SIZES: &[(u32, u32)] = &[
    (1200, 1200),
    (1200, 900),
    (900, 1200),
    (1600, 900),
    (900, 1600),
    (1200, 800),
    (800, 1200),
    (2400, 800),
];

/// A colour's name for the alt text, by hue.
fn hue_name(hue: u16) -> &'static str {
    match hue {
        0..=14 | 345.. => "red",
        15..=44 => "orange",
        45..=69 => "yellow",
        70..=159 => "green",
        160..=194 => "teal",
        195..=254 => "blue",
        255..=289 => "purple",
        _ => "pink",
    }
}

/// Percent-encodes the characters an SVG data URL cannot hold as they are.
fn svg_data_url(svg: &str) -> String {
    let mut url = String::from("data:image/svg+xml,");
    for c in svg.chars() {
        match c {
            '%' => url.push_str("%25"),
            '#' => url.push_str("%23"),
            '<' => url.push_str("%3C"),
            '>' => url.push_str("%3E"),
            '"' => url.push_str("%22"),
            ' ' => url.push_str("%20"),
            c => url.push(c),
        }
    }
    url
}

/// An abstract picture: a diagonal gradient with a few translucent circles.
fn picture() -> FeedImage {
    let (width, height) = SIZES[fastrand::usize(..SIZES.len())];
    picture_sized(width, height)
}

/// An abstract picture of `width` by `height` (see [`picture`]).
pub(super) fn picture_sized(width: u32, height: u32) -> FeedImage {
    let from = fastrand::u16(..360);
    let to = (from + fastrand::u16(40..160)) % 360;
    let circles = fastrand::usize(2..=5);
    let mut svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}' \
         viewBox='0 0 {width} {height}'><defs><linearGradient id='g' x1='0' y1='0' x2='1' y2='1'>\
         <stop offset='0' stop-color='hsl({from},70%,58%)'/>\
         <stop offset='1' stop-color='hsl({to},65%,32%)'/></linearGradient></defs>\
         <rect width='{width}' height='{height}' fill='url(#g)'/>"
    );
    let short = width.min(height);
    for _ in 0..circles {
        let hue = fastrand::u16(..360);
        svg.push_str(&format!(
            "<circle cx='{}' cy='{}' r='{}' fill='hsl({hue},80%,72%)' fill-opacity='0.45'/>",
            fastrand::u32(..width),
            fastrand::u32(..height),
            fastrand::u32(short / 12..short / 3),
        ));
    }
    svg.push_str("</svg>");
    FeedImage::new(svg_data_url(&svg))
        .size(width, height)
        .alt(format!(
            "Abstract {} to {} gradient with {circles} circles",
            hue_name(from),
            hue_name(to)
        ))
}

/// The demo animations: file in `web/static/demo/`, size and description.
const ANIMATIONS: &[(&str, u32, u32, &str)] = &[
    (
        "life.gif",
        320,
        320,
        "Amber cells of the Game of Life flickering on slate",
    ),
    (
        "spiral.png",
        240,
        240,
        "A spiral of red, gold and green slowly turning",
    ),
    (
        "drift.webp",
        400,
        225,
        "Bands of blue, gold, violet and red drifting sideways",
    ),
];

/// Animation `index` of [`ANIMATIONS`] as an image. It is flagged as animated:
/// the web app would not know the APNG and the WebP are, by their names.
fn animation(index: usize) -> FeedImage {
    let (file, width, height, alt) = ANIMATIONS[index % ANIMATIONS.len()];
    FeedImage::new(format!("/demo/{file}"))
        .size(width, height)
        .alt(alt)
        .animated(true)
}

/// A gallery image: mostly a generated picture, now and then an animation.
fn image() -> FeedImage {
    if fastrand::u8(..6) == 0 {
        animation(fastrand::usize(..ANIMATIONS.len()))
    } else {
        picture()
    }
}

/// The demo clips: file name in `web/static/demo/` (`<name>.mp4`, poster
/// `<name>.webp`), size, length in seconds and description.
const CLIPS: &[(&str, u32, u32, f64, &str)] = &[
    (
        "aurora",
        1280,
        720,
        8.0,
        "Purple, teal, pink and gold gradients drifting, with a soft hum",
    ),
    (
        "tide",
        720,
        1280,
        6.0,
        "Rings of deep blue, sea green and sand pulsing outwards",
    ),
    (
        "bloom",
        720,
        720,
        5.0,
        "A spiral of coral, gold and violet turning",
    ),
    (
        "ember",
        960,
        540,
        10.0,
        "Circles of navy, mint and amber swirling, with a wavering tone",
    ),
];

/// Clip `index` of [`CLIPS`] as a video.
fn clip(index: usize) -> FeedVideo {
    let (name, width, height, duration, alt) = CLIPS[index % CLIPS.len()];
    FeedVideo::new(format!("/demo/{name}.mp4"))
        .poster(format!("/demo/{name}.webp"))
        .size(width, height)
        .duration(duration)
        .alt(alt)
}

/// `count` different clips (repeating once all have been used), in random order.
fn clips(count: usize) -> Vec<FeedVideo> {
    let mut order: Vec<usize> = (0..CLIPS.len()).collect();
    fastrand::shuffle(&mut order);
    (0..count).map(|i| clip(order[i % order.len()])).collect()
}

/// A post's gallery: images (pictures and animations) only half of the time,
/// else one or more clips, alone or among images. About one item in ten is
/// marked explicit, each on its own, so a gallery may mix both.
fn gallery() -> Vec<FeedMedia> {
    let media: Vec<FeedMedia> = match fastrand::u8(..100) {
        0..=41 => (0..media_count()).map(|_| image().into()).collect(),
        42..=49 => vec![animation(fastrand::usize(..ANIMATIONS.len())).into()],
        50..=74 => clips(1).into_iter().map(Into::into).collect(),
        75..=86 => clips(fastrand::usize(2..=4))
            .into_iter()
            .map(Into::into)
            .collect(),
        _ => {
            let mut media: Vec<FeedMedia> = (0..fastrand::usize(1..=5))
                .map(|_| image().into())
                .collect();
            for video in clips(fastrand::usize(1..=2)) {
                media.insert(fastrand::usize(..=media.len()), video.into());
            }
            media
        }
    };
    media
        .into_iter()
        .map(|item| item.explicit(fastrand::u8(..10) == 0))
        .collect()
}

/// The demo notes: tone, title and text.
const NOTES: &[(FeedNoteTone, Option<&str>, &str)] = &[
    (
        FeedNoteTone::Info,
        Some("Readers added context"),
        "Lorem ipsum is placeholder text, adapted from Cicero's De finibus bonorum et malorum.",
    ),
    (
        FeedNoteTone::Info,
        None,
        "This post was edited after it was published.",
    ),
    (
        FeedNoteTone::Warning,
        Some("Content warning"),
        "This post contains flashing animations.",
    ),
    (
        FeedNoteTone::Destructive,
        Some("Disputed"),
        "Independent reviewers found that the claims in this post are not supported by the \
         available evidence.",
    ),
];

/// A note for about one post in eight.
fn note() -> Option<FeedNote> {
    if fastrand::u8(..8) != 0 {
        return None;
    }
    let (tone, title, text) = NOTES[fastrand::usize(..NOTES.len())];
    let note = FeedNote::new(text).tone(tone);
    Some(match title {
        Some(title) => note.title(title),
        None => note,
    })
}

/// The people tagged in the gallery of a post by `author`: for about one
/// gallery in five, one to four of the other authors.
fn tagged(author: usize, media: &[FeedMedia]) -> Vec<FeedUser> {
    if media.is_empty() || fastrand::u8(..5) != 0 {
        return Vec::new();
    }
    other_authors(author, fastrand::usize(1..=4))
}

/// What a post, `with_media` or without, says about itself: that its media was
/// made with AI (about one with media in six), and that it is paid for or a
/// parody (about one in twelve, some of them both the first and one of these).
fn disclosures(with_media: bool) -> Vec<FeedDisclosure> {
    let mut disclosures = Vec::new();
    if with_media && fastrand::u8(..6) == 0 {
        disclosures.push(FeedDisclosure::new("Made with AI").kind(FeedDisclosureKind::Ai));
    }
    if fastrand::u8(..12) == 0 {
        disclosures.push(if fastrand::bool() {
            FeedDisclosure::new("Paid partnership").kind(FeedDisclosureKind::Paid)
        } else {
            FeedDisclosure::new("Parody")
        });
    }
    disclosures
}

/// The demo articles: site name (none for some, which show their host), page
/// URL, title and description (none for some).
pub(super) const ARTICLES: &[(Option<&str>, &str, &str, Option<&str>)] = &[
    (
        Some("Example News"),
        "https://news.example.com/2026/12/lorem-ipsum-turns-500",
        "Lorem ipsum turns 500: the story of the world's favourite placeholder",
        Some(
            "How a scrambled passage of Cicero became the text every typesetter, designer and \
             developer reaches for, and why nobody has replaced it.",
        ),
    ),
    (
        Some("Example Engineering"),
        "https://blog.example.org/posts/realtime-feeds-without-the-pain",
        "Realtime feeds without the pain",
        Some(
            "Subscribe first, then fetch: a small protocol that keeps live lists consistent \
             across reconnects, with no events lost in between.",
        ),
    ),
    (
        Some("Example Docs"),
        "https://docs.example.net/guides/grid-layouts",
        "Guide: designing dashboards on a 24-column grid",
        Some("Sizes, gaps and breakpoints that keep widgets readable on any screen."),
    ),
    (
        None,
        "https://example.com/research/attention-spans",
        "Do we really read less than we used to?",
        Some(
            "A look at two decades of reading studies suggests the answer is more complicated \
             than the headlines.",
        ),
    ),
    (
        Some("Example Weekly"),
        "https://weekly.example.org/issue/214",
        "Issue 214: tiny tools, big ideas",
        None,
    ),
    (
        Some("Example Labs"),
        "https://labs.example.com/projects/gradient-garden",
        "Gradient Garden: generative art from a handful of circles",
        Some(
            "Every picture in this gallery is a gradient and a few translucent circles, drawn \
             as SVG in under a kilobyte.",
        ),
    ),
];

/// For about one post in four: a preview of one of the demo [`ARTICLES`],
/// mostly with a cover picture (a generated one, 1200 by 630 px, the usual
/// size of a page's preview image).
fn link_preview() -> Option<FeedLinkPreview> {
    if fastrand::u8(..4) != 0 {
        return None;
    }
    let (site, url, title, description) = ARTICLES[fastrand::usize(..ARTICLES.len())];
    let mut preview = FeedLinkPreview::new(url).title(title);
    if let Some(site) = site {
        preview = preview.site_name(site);
    }
    if let Some(description) = description {
        preview = preview.description(description);
    }
    if fastrand::u8(..5) != 0 {
        preview = preview.image(picture_sized(1200, 630));
    }
    Some(preview)
}

/// A demo poll's option: its emoji and its label.
type PollChoice = (Option<&'static str>, Option<&'static str>);

/// Which of a demo poll's options have a picture.
#[derive(Clone, Copy, PartialEq)]
enum Pictures {
    None,
    All,
    /// The last option is for none of the others, and has none.
    AllButLast,
}

/// The demo polls: a question, its options and which of them are pictured.
const POLLS: &[(&str, &[PollChoice], Pictures)] = &[
    (
        "Tabs or spaces?",
        &[
            (None, Some("Tabs")),
            (None, Some("Spaces")),
            (Some("🤷"), Some("Whatever the formatter says")),
        ],
        Pictures::None,
    ),
    (
        "How are you feeling about the release?",
        &[
            (Some("🚀"), None),
            (Some("😬"), None),
            (Some("🔥"), None),
            (Some("😴"), None),
        ],
        Pictures::None,
    ),
    (
        "Which language should the next workshop cover?",
        &[
            (Some("🦀"), Some("Rust")),
            (Some("🐹"), Some("Go")),
            (Some("🐍"), Some("Python")),
            (Some("🟦"), Some("TypeScript")),
            (None, Some("Zig")),
            (None, Some("Something else (tell me in the replies)")),
        ],
        Pictures::None,
    ),
    (
        "Coffee or tea while debugging?",
        &[
            (Some("☕"), Some("Coffee")),
            (Some("🍵"), Some("Tea")),
            (Some("💧"), Some("Water, I'm fine")),
        ],
        Pictures::None,
    ),
    (
        "Ship it on a Friday?",
        &[
            (Some("✅"), Some("Yes")),
            (Some("❌"), Some("No")),
            (Some("👀"), Some("Only with a rollback plan")),
        ],
        Pictures::None,
    ),
    (
        "Best time for the team sync?",
        &[
            (None, Some("9:00")),
            (None, Some("11:00")),
            (None, Some("14:00")),
            (None, Some("16:30")),
            (None, Some("Can it be an email?")),
        ],
        Pictures::None,
    ),
    (
        "Which cover should the release notes use?",
        &[
            (None, Some("Cover A")),
            (None, Some("Cover B")),
            (None, Some("Cover C")),
        ],
        Pictures::All,
    ),
    (
        "Where should the team offsite go?",
        &[
            (Some("🏔️"), Some("Mountains")),
            (Some("🏖️"), Some("Coast")),
            (Some("🏙️"), Some("City")),
            (None, Some("None of these")),
        ],
        Pictures::AllButLast,
    ),
];

/// Width and height of the picture of a demo poll's option, in pixels.
const POLL_PICTURE: u32 = 600;

/// How a demo poll's voting goes: closed (it ended up to 3 days ago), open
/// (it ends 10 minutes to 3 days from now) or open-ended (no end time).
fn poll_end(published_at: DateTime<Utc>) -> Option<DateTime<Utc>> {
    match fastrand::u8(..4) {
        0 => Some(published_at - chrono::Duration::minutes(fastrand::i64(1..=3 * 24 * 60))),
        1 | 2 => Some(published_at + chrono::Duration::minutes(fastrand::i64(10..=3 * 24 * 60))),
        _ => None,
    }
}

/// For about one post in eight: a question and its poll's results
/// ([`poll_results`]), its voting going as [`poll_end`] says.
fn poll(published_at: DateTime<Utc>) -> Option<(&'static str, FeedPoll)> {
    if fastrand::u8(..8) != 0 {
        return None;
    }
    let (question, mut poll) = poll_results();
    if let Some(end) = poll_end(published_at) {
        poll = poll.ends_at(end);
    }
    Some((question, poll))
}

/// A question (the post's text) and its poll's results, from the demo
/// [`POLLS`]. Most give each option's votes and the total; some only the
/// options' votes, a few no votes at all. A poll that pictures its options
/// gives each a generated square picture. No end time.
fn poll_results() -> (&'static str, FeedPoll) {
    let (question, choices, pictures) = POLLS[fastrand::usize(..POLLS.len())];
    let counted = fastrand::u8(..10) != 0;
    let pictured = match pictures {
        Pictures::None => 0,
        Pictures::All => choices.len(),
        Pictures::AllButLast => choices.len() - 1,
    };
    let options = choices.iter().enumerate().map(|(index, &(emoji, label))| {
        let mut option = FeedPollOption::new();
        if index < pictured {
            option = option.image(picture_sized(POLL_PICTURE, POLL_PICTURE));
        }
        if let Some(emoji) = emoji {
            option = option.emoji(emoji);
        }
        if let Some(label) = label {
            option = option.label(label);
        }
        if counted {
            option = option.votes(fastrand::u32(0..=400));
        }
        option
    });
    let mut poll = FeedPoll::new(options);
    if counted && fastrand::u8(..4) != 0 {
        let total = poll.options.iter().filter_map(|o| o.votes).sum();
        poll = poll.total_votes(total);
    }
    (question, poll)
}

/// A few more votes on a `poll` that is still open at `now`, kept in its total.
fn vote(poll: &mut FeedPoll, now: DateTime<Utc>) {
    if poll.ends_at.is_some_and(|end| end <= now) || poll.options.is_empty() {
        return;
    }
    let index = fastrand::usize(..poll.options.len());
    let Some(votes) = &mut poll.options[index].votes else {
        return;
    };
    let more = fastrand::u32(1..=20);
    *votes += more;
    if let Some(total) = &mut poll.total_votes {
        *total += more;
    }
}

/// The avatar hue of the demo author with `handle`.
pub(super) fn avatar_hue(handle: &str) -> u16 {
    (handle.bytes().map(u16::from).sum::<u16>() * 37) % 360
}

/// The avatar picture of the demo author `name` with `handle`: their initials
/// (each word's first letter or digit, so not an emoji) on a radial gradient
/// of their hue, 256 px square, as an SVG data URL.
pub(super) fn avatar(name: &str, handle: &str) -> String {
    let hue = avatar_hue(handle);
    let initials: String = name
        .split_whitespace()
        .filter_map(|part| part.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .collect();
    svg_data_url(&format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='256' height='256' viewBox='0 0 256 256'>\
         <defs><radialGradient id='a' cx='0.3' cy='0.25' r='0.9'>\
         <stop offset='0' stop-color='hsl({hue},70%,68%)'/>\
         <stop offset='1' stop-color='hsl({},60%,30%)'/></radialGradient></defs>\
         <rect width='256' height='256' fill='url(#a)'/>\
         <text x='128' y='128' dy='0.35em' text-anchor='middle' font-family='system-ui,sans-serif' \
         font-size='104' font-weight='600' fill='white'>{initials}</text></svg>",
        (hue + 40) % 360
    ))
}

/// The badges of the demo author with `handle`: every kind there is, spread
/// over the authors, and none for some of them.
fn badges(handle: &str) -> Vec<FeedBadge> {
    match handle {
        "adabyte" => vec![FeedBadge::verified()],
        "graceloop" => vec![
            FeedBadge::verified(),
            FeedBadge::new("Staff").icon(FeedBadgeIcon::Shield),
        ],
        "margostack" => vec![
            FeedBadge::new("Verified organization")
                .icon(FeedBadgeIcon::Check)
                .tone(FeedBadgeTone::Warning),
        ],
        "kthread" => vec![FeedBadge::new("Bot").tone(FeedBadgeTone::Info)],
        "dpointer" => vec![
            FeedBadge::new("Subscriber")
                .icon(FeedBadgeIcon::Star)
                .tone(FeedBadgeTone::Warning),
            FeedBadge::new("Protected account").icon(FeedBadgeIcon::Lock),
        ],
        "radiamesh" => vec![
            FeedBadge::verified(),
            FeedBadge::new(LAB.0)
                .image(lab_logo())
                .account(LAB.1, profile_url(LAB.1)),
            FeedBadge::new("Mod").tone(FeedBadgeTone::Success),
        ],
        _ => Vec::new(),
    }
}

/// The name and handle of a made-up organization one of the [`AUTHORS`]
/// belongs to. It has a profile and posts nothing.
const LAB: (&str, &str) = ("Example Labs", "examplelabs");

/// [`LAB`], as its profile names it.
fn lab_user() -> FeedUser {
    let (name, handle) = LAB;
    FeedUser::new(name)
        .handle(handle)
        .avatar_hue(avatar_hue(handle))
        .avatar(lab_logo())
        .url(profile_url(handle))
        .badges([FeedBadge::new("Verified organization")
            .icon(FeedBadgeIcon::Check)
            .tone(FeedBadgeTone::Warning)])
}

/// The logo of [`LAB`], for a picture badge: a rounded square
/// with a flask's outline, as an SVG data URL.
fn lab_logo() -> String {
    svg_data_url(
        "<svg xmlns='http://www.w3.org/2000/svg' width='64' height='64' viewBox='0 0 64 64'>\
         <rect width='64' height='64' rx='14' fill='hsl(265,70%,52%)'/>\
         <path d='M26 14h12M28 14v14L17 47a4 4 0 0 0 3.5 6h23a4 4 0 0 0 3.5-6L36 28V14' \
         fill='none' stroke='white' stroke-width='5' stroke-linecap='round' \
         stroke-linejoin='round'/></svg>",
    )
}

/// The (made-up) profile page of the demo author with `handle`.
pub(super) fn profile_url(handle: &str) -> String {
    format!("https://example.com/@{handle}")
}

/// The (made-up) page of post `id` by the demo author with `handle`.
fn post_url(handle: &str, id: impl std::fmt::Display) -> String {
    format!("{}/posts/{id}", profile_url(handle))
}

/// The demo author at `index` of [`AUTHORS`], as someone a post names.
fn author_user(index: usize) -> FeedUser {
    let (name, handle) = AUTHORS[index];
    FeedUser::new(name)
        .handle(handle)
        .avatar_hue(avatar_hue(handle))
        .avatar(avatar(name, handle))
        .url(profile_url(handle))
        .badges(badges(handle))
}

/// `count` different authors other than `author` (an index into [`AUTHORS`]).
fn other_authors(author: usize, count: usize) -> Vec<FeedUser> {
    let mut others: Vec<usize> = (0..AUTHORS.len()).filter(|&i| i != author).collect();
    fastrand::shuffle(&mut others);
    others.into_iter().take(count).map(author_user).collect()
}

/// For about one post in four, by `author` (an index into [`AUTHORS`]) and
/// published at `published_at`: a reply to one other author, sometimes to two
/// to four. It links to an earlier post of the first (5 minutes to 3 days
/// before), which no feed holds: its number is when it was published, in
/// seconds, which is what [`DemoPosts`] makes it up from.
fn reply(author: usize, published_at: DateTime<Utc>) -> Option<FeedReply> {
    if fastrand::u8(..4) != 0 {
        return None;
    }
    let count = match fastrand::u8(..10) {
        0..=5 => 1,
        6..=7 => 2,
        _ => fastrand::usize(3..=4),
    };
    let to = other_authors(author, count);
    let handle = to.first()?.handle.clone()?;
    let parent = published_at.timestamp() - fastrand::i64(5 * 60..=3 * 24 * 60 * 60);
    Some(FeedReply::new(to).url(post_url(&handle, parent)))
}

/// For about one post in six, by `author`: reposted by one other author,
/// sometimes by two or three.
fn repost(author: usize) -> Option<FeedRepost> {
    if fastrand::u8(..6) != 0 {
        return None;
    }
    let count = if fastrand::u8(..10) < 7 {
        1
    } else {
        fastrand::usize(2..=3)
    };
    Some(FeedRepost::new(other_authors(author, count)))
}

/// For about one post in six, by `author` and published at `published_at`: a
/// quote of an earlier post by another author ([`quoted_post`]). About one
/// such post in four quotes an earlier post in turn, by a third author, which
/// holds none.
fn quote(author: usize, published_at: DateTime<Utc>) -> Option<FeedQuote> {
    if fastrand::u8(..6) != 0 {
        return None;
    }
    let (quoted, quote) = quoted_post(&[author], published_at)?;
    let Some(at) = quote.published_at.filter(|_| fastrand::u8(..4) == 0) else {
        return Some(quote);
    };
    Some(match quoted_post(&[author, quoted], at) {
        Some((_, nested)) => quote.quote(nested),
        None => quote,
    })
}

/// A post quoted by one published at `published_at`, with its author (an index
/// into [`AUTHORS`], none of `authors`): an earlier post (5 minutes to 3 days
/// before), its text with a gallery now and then, or only a gallery. About one
/// in eight is unavailable (for no given reason, deleted, private or blocked)
/// and keeps only its link. About one text in ten is in another language,
/// with its translation ([`foreign`]).
fn quoted_post(authors: &[usize], published_at: DateTime<Utc>) -> Option<(usize, FeedQuote)> {
    let others: Vec<usize> = (0..AUTHORS.len())
        .filter(|index| !authors.contains(index))
        .collect();
    let author = *fastrand::choice(&others)?;
    let age = Duration::from_secs(fastrand::u64(5 * 60..=3 * 24 * 60 * 60));
    let url = post_url(AUTHORS[author].1, fastrand::u32(..));
    if fastrand::u8(..8) == 0 {
        let reason = [
            FeedQuoteUnavailable::Unknown,
            FeedQuoteUnavailable::Deleted,
            FeedQuoteUnavailable::Private,
            FeedQuoteUnavailable::Blocked,
        ][fastrand::usize(..4)];
        return Some((author, FeedQuote::unavailable(reason).url(url)));
    }
    let quote = FeedQuote::new(author_user(author))
        .published_at(published_at - age)
        .url(url);
    let written = |quote: FeedQuote| match foreign() {
        Some((text, translation)) => quote.text(text).translation(translation),
        None => quote.text(mention(author, hashtag(body()))),
    };
    let quote = match fastrand::u8(..10) {
        0..=5 => written(quote),
        6..=8 => written(quote).media(gallery()),
        _ => quote.media(gallery()),
    };
    let tagged = tagged(author, &quote.media);
    let disclosures = disclosures(!quote.media.is_empty());
    Some((author, quote.tagged(tagged).disclosures(disclosures)))
}

/// Titles of the demo broadcasts and audio rooms.
const BROADCASTS: &[&str] = &[
    "Launch day, live from the lab",
    "Office hours: ask us anything",
    "Patch notes, read aloud",
    "Late night build stream | Week 12 | Part 2",
    "The roadmap, and what fell off it",
];

/// The clips with a sound track, which an audio room plays the sound of.
const SOUNDS: &[usize] = &[0, 3];

/// A broadcast by `author` or (half of the time) another author, in a post
/// published at `published_at`: a quote of [`FeedQuoteKind::Broadcast`] with a
/// title and one of the clips as its video, with a count of views, or, about
/// one in three, live (no length, and a count of those watching). About one
/// in six has not started: its cover and a line saying when it will. About
/// one in three is an audio room instead ([`FeedQuoteKind::Space`]): a clip's
/// sound alone, live or ended. The clips are files, not streams, so every
/// browser plays them.
fn broadcast(author: usize, published_at: DateTime<Utc>) -> FeedQuote {
    let by = if fastrand::bool() {
        author
    } else {
        (author + fastrand::usize(1..AUTHORS.len())) % AUTHORS.len()
    };
    let handle = AUTHORS[by].1;
    let space = fastrand::u8(..3) == 0;
    let live = fastrand::u8(..3) == 0;
    let index = if space {
        SOUNDS[fastrand::usize(..SOUNDS.len())]
    } else {
        fastrand::usize(..CLIPS.len())
    };
    let (name, width, height, duration, _) = CLIPS[index];
    let quote = FeedQuote::new(author_user(by))
        .kind(if space {
            FeedQuoteKind::Space
        } else {
            FeedQuoteKind::Broadcast
        })
        .title(*fastrand::choice(BROADCASTS).expect("there are broadcasts"))
        .url(format!(
            "https://example.com/@{handle}/{}/{}",
            if space { "rooms" } else { "broadcasts" },
            fastrand::u32(..)
        ));
    if !space && fastrand::u8(..6) == 0 {
        let starts = published_at + Duration::from_secs(fastrand::u64(1..=72) * 60 * 60);
        let cover = FeedImage::new(format!("/demo/{name}.webp")).size(width, height);
        return quote
            .text(format!(
                "Scheduled for {}.",
                starts.format("%-d %B %Y, %H:%M UTC")
            ))
            .media(vec![cover.into()]);
    }
    let video = FeedVideo::new(format!("/demo/{name}.mp4")).audio(space);
    let video = if space {
        video
    } else {
        video
            .poster(format!("/demo/{name}.webp"))
            .size(width, height)
    };
    let video = if live {
        video.live(true).views(fastrand::u64(1..5_000))
    } else {
        video.duration(duration).views(fastrand::u64(1..90_000))
    };
    quote
        .published_at(published_at - Duration::from_secs(fastrand::u64(60..3 * 60 * 60)))
        .media(vec![video.into()])
}

/// The demo's made-up assets: the ticker, the name, the hue of the logo and
/// the price a day starts near.
const ASSETS: &[(&str, &str, u16, f64)] = &[
    ("LMNA", "Lumina Robotics", 205, 148.2),
    ("ORBT", "Orbital Freight Corp", 265, 61.75),
    ("KELP", "Kelp & Tide Foods", 150, 23.4),
    ("QNTM", "Quantum Loom Inc", 320, 412.9),
    ("VOLT", "Voltaic Grid Holdings", 40, 87.1),
    ("MOSS", "Mosscoin", 95, 0.0421),
];

/// The name [`DemoStocks`] is registered under.
pub const STOCKS: &str = "demo";

/// The side of an asset's logo, in pixels.
const LOGO: u32 = 128;

/// The logo of the made-up asset `symbol`: its first letter on a square of
/// its hue, as an SVG data URL.
fn asset_logo(symbol: &str, hue: u16) -> FeedImage {
    let letter = symbol.chars().next().unwrap_or('?');
    let svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{LOGO}' height='{LOGO}' \
         viewBox='0 0 {LOGO} {LOGO}'><rect width='{LOGO}' height='{LOGO}' \
         fill='hsl({hue},60%,34%)'/><text x='64' y='66' text-anchor='middle' \
         dominant-baseline='middle' font-family='sans-serif' font-size='72' font-weight='600' \
         fill='white'>{letter}</text></svg>"
    );
    FeedImage::new(svg_data_url(&svg)).size(LOGO, LOGO)
}

/// A text that names one of the [`ASSETS`] by its cashtag, and the asset's
/// stock card, whose price [`DemoStocks`] tells.
fn stock() -> (FeedText, FeedStock) {
    let (symbol, name, hue, _) = ASSETS[fastrand::usize(..ASSETS.len())];
    let text = format!(
        "{} ${symbol} {}.",
        words(fastrand::usize(2..=6)),
        words(fastrand::usize(2..=8)).to_lowercase()
    );
    let card = FeedStock::new(symbol)
        .name(name)
        .url(format!("https://example.com/stocks/{symbol}"))
        .logo(asset_logo(symbol, hue))
        .quotes(STOCKS);
    (text.into(), card)
}

/// How far apart the prices of a made-up day are.
const PRICE_STEP_SECS: u64 = 5 * 60;
/// The fewest prices of a chart: the day's first hour.
const MIN_PRICES: usize = 12;

/// What the made-up asset `symbol` trades at at `now`: a walk through the
/// day (UTC) so far, a price every five minutes, the same for everyone who
/// asks that day and one price longer every five minutes. The change is over
/// the day so far. `None` for a symbol that is none of the [`ASSETS`].
fn quote_at(symbol: &str, now: DateTime<Utc>) -> Option<StockQuote> {
    let index = ASSETS.iter().position(|asset| asset.0 == symbol)?;
    let seconds = u64::try_from(now.timestamp()).unwrap_or_default();
    let (day, into_day) = (seconds / 86_400, seconds % 86_400);
    let mut rng = fastrand::Rng::with_seed(day.wrapping_mul(ASSETS.len() as u64) + index as u64);
    // Which way the day goes, and how far: up to about 6% either way.
    let drift = (rng.f64() - 0.5) * 0.0004;
    let mut price = ASSETS[index].3 * (0.9 + rng.f64() * 0.2);
    let shown = ((into_day / PRICE_STEP_SECS) as usize + 1).max(MIN_PRICES);
    let places = if price < 1.0 { 1e6 } else { 1e4 };
    let points: Vec<f64> = (0..shown)
        .map(|_| {
            let point = (price * places).round() / places;
            price *= 1.0 + drift + (rng.f64() - 0.5) * 0.006;
            point
        })
        .collect();
    let (first, last) = (*points.first()?, *points.last()?);
    Some(StockQuote {
        price: Some(last),
        currency: Some("USD".into()),
        change_percent: Some(((last / first - 1.0) * 1e4).round() / 100.0),
        points,
        logo: None,
    })
}

/// Tells what the demo's made-up assets trade at ([`quote_at`]).
pub struct DemoStocks;

#[async_trait]
impl StockResolver for DemoStocks {
    async fn quote(&self, symbol: &str) -> anyhow::Result<Quoted> {
        Ok(match quote_at(symbol, Utc::now()) {
            Some(quote) => Quoted::Quote(quote),
            None => Quoted::Nothing,
        })
    }
}

/// What a demo author's profile says beside what their posts do.
struct Told {
    handle: &'static str,
    bio: &'static [Bio],
    location: Option<&'static str>,
    /// The year and month the account was made.
    joined: (i32, u32),
    following: u64,
    followers: u64,
    /// Whether the profile has a banner.
    banner: bool,
}

/// A run of a [`Told`] bio.
enum Bio {
    Text(&'static str),
    /// The handle of another author.
    Mention(&'static str),
    /// A hashtag, without its `#`.
    Hashtag(&'static str),
    /// A link: its text, and where it leads.
    Link(&'static str, &'static str),
}

/// The profiles of the [`AUTHORS`] (one without a banner, one that says
/// nothing of itself) and of [`LAB`].
const TOLD: &[Told] = &[
    Told {
        handle: "adabyte",
        bio: &[
            Bio::Text("Writes the first program for every machine. Notes at "),
            Bio::Link("example.com/notes", "https://example.com/notes"),
            Bio::Text(" "),
            Bio::Hashtag("RustLang"),
        ],
        location: Some("London"),
        joined: (2009, 12),
        following: 312,
        followers: 1_840_000,
        banner: true,
    },
    Told {
        handle: "graceloop",
        bio: &[
            Bio::Text("Compilers, clocks and one moth.\nWith "),
            Bio::Mention("adabyte"),
            Bio::Text(" on Example Radio."),
        ],
        location: Some("Arlington, Virginia"),
        joined: (2011, 3),
        following: 1_204,
        followers: 96_300,
        banner: true,
    },
    Told {
        handle: "lpacket",
        bio: &[Bio::Text("Packets go in, packets come out. Some of them.")],
        location: Some("127.0.0.1"),
        joined: (2014, 8),
        following: 87,
        followers: 5_210,
        banner: false,
    },
    Told {
        handle: "margostack",
        bio: &[Bio::Text(
            "Software for landing on things. Priority displays, restart protection and an \
             unreasonable number of binders, each of them labelled.",
        )],
        location: Some("Cambridge, Massachusetts"),
        joined: (2012, 7),
        following: 40,
        followers: 412_000,
        banner: true,
    },
    Told {
        handle: "kthread",
        bio: &[Bio::Text("Automated. Posts when scheduled.")],
        location: None,
        joined: (2020, 1),
        following: 0,
        followers: 733,
        banner: true,
    },
    Told {
        handle: "bheap",
        bio: &[],
        location: None,
        joined: (2023, 5),
        following: 12,
        followers: 9,
        banner: true,
    },
    Told {
        handle: "dpointer",
        bio: &[Bio::Text("Points at things. 👉 Sometimes the right ones.")],
        location: Some("0xDEADBEEF"),
        joined: (2016, 10),
        following: 655,
        followers: 1_024,
        banner: true,
    },
    Told {
        handle: "radiamesh",
        bio: &[
            Bio::Text("Spanning trees and other gardens. Mod at "),
            Bio::Link("Example Labs", "https://labs.example.com/"),
            Bio::Text("."),
        ],
        location: Some("Portland, Oregon"),
        joined: (2010, 2),
        following: 918,
        followers: 58_700,
        banner: true,
    },
    Told {
        handle: LAB.1,
        bio: &[
            Bio::Text("Made-up results, reproducibly. Trees by "),
            Bio::Mention("radiamesh"),
            Bio::Text("."),
        ],
        location: Some("Bench 4"),
        joined: (2013, 6),
        following: 8,
        followers: 204_000,
        banner: true,
    },
];

/// The name [`DemoProfiles`] is registered under.
pub const PROFILES: &str = "demo";

/// The size of a banner, in pixels: three times as wide as high.
const BANNER: (u32, u32) = (1500, 500);

/// The banner of the demo author with `handle`: a gradient of their hue with
/// a few translucent circles, the same each time, as an SVG data URL.
fn banner(handle: &str) -> FeedImage {
    let (width, height) = BANNER;
    let hue = avatar_hue(handle);
    let mut rng = fastrand::Rng::with_seed(u64::from(hue));
    let mut svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{height}' \
         viewBox='0 0 {width} {height}'><defs><linearGradient id='b' x1='0' y1='0' x2='1' y2='1'>\
         <stop offset='0' stop-color='hsl({hue},55%,46%)'/>\
         <stop offset='1' stop-color='hsl({},60%,22%)'/></linearGradient></defs>\
         <rect width='{width}' height='{height}' fill='url(#b)'/>",
        (hue + 60) % 360
    );
    for _ in 0..6 {
        svg.push_str(&format!(
            "<circle cx='{}' cy='{}' r='{}' fill='hsl({},75%,72%)' fill-opacity='0.25'/>",
            rng.u32(..width),
            rng.u32(..height),
            rng.u32(height / 10..height / 2),
            (hue + rng.u16(..120)) % 360,
        ));
    }
    svg.push_str("</svg>");
    FeedImage::new(svg_data_url(&svg)).size(width, height)
}

/// The profile of the demo author (or [`LAB`]) with `handle`, in any case;
/// `None` when none has it.
fn profile_of(handle: &str) -> Option<FeedProfile> {
    let told = TOLD
        .iter()
        .find(|told| told.handle.eq_ignore_ascii_case(handle))?;
    let handle = told.handle;
    let user = AUTHORS
        .iter()
        .position(|author| author.1 == handle)
        .map_or_else(lab_user, author_user);
    let bio: Vec<FeedSpan> = told
        .bio
        .iter()
        .map(|run| match run {
            Bio::Text(text) => FeedSpan::new(*text),
            Bio::Mention(handle) => handle_span(handle),
            Bio::Hashtag(tag) => hashtag_span(tag),
            Bio::Link(text, url) => FeedSpan::new(*text).link(*url),
        })
        .collect();
    let page = |name: &str| user.url.as_ref().map(|url| format!("{url}/{name}"));
    Some(FeedProfile {
        banner: told.banner.then(|| banner(handle)),
        bio: (!bio.is_empty()).then(|| FeedText::rich(bio)),
        location: told.location.map(Into::into),
        joined_at: Utc
            .with_ymd_and_hms(told.joined.0, told.joined.1, 14, 12, 0, 0)
            .single(),
        following: Some(told.following),
        followers: Some(told.followers),
        following_url: page("following"),
        followers_url: page("followers"),
        ..FeedProfile::new(user)
    })
}

/// Tells who the demo's authors and their organization are ([`profile_of`]).
pub struct DemoProfiles;

#[async_trait]
impl ProfileResolver for DemoProfiles {
    async fn profile(&self, handle: &str) -> anyhow::Result<Profiled> {
        Ok(match profile_of(handle) {
            Some(profile) => Profiled::Profile(Box::new(profile)),
            None => Profiled::Nothing,
        })
    }
}

/// The name [`DemoPosts`] is registered under.
pub const POSTS: &str = "demo";

/// The lowest number of a post that tells when it was published ([`reply`]),
/// in seconds: 1 January 2020. The posts of a feed count up from 1.
const FIRST_TIME: i64 = 1_577_836_800;

/// The author (an index into [`AUTHORS`]) and the number of the post at `url`,
/// a link as [`post_url`] makes one.
fn post_at(url: &str) -> Option<(usize, u32)> {
    let (handle, id) = url
        .strip_prefix("https://example.com/@")?
        .split_once("/posts/")?;
    let author = AUTHORS.iter().position(|author| author.1 == handle)?;
    let plain = !id.is_empty() && !id.starts_with('0') && id.bytes().all(|b| b.is_ascii_digit());
    Some((author, plain.then(|| id.parse().ok())??))
}

/// The post at `url` that a post replies to: made up from its number, so the
/// same each time. About one in three has a gallery (one in four of those no
/// text), one in five asks a poll that was open for a day, and one text in
/// ten is in another language, translated. About one in eight is not to be
/// had, nor is one whose number tells no time: a post of a feed that no longer
/// holds it.
fn parent_post(url: &str) -> Option<FeedPost> {
    let (author, id) = post_at(url)?;
    let published_at = DateTime::from_timestamp(i64::from(id), 0)?;
    if published_at.timestamp() < FIRST_TIME {
        return None;
    }
    // The helpers above draw from the thread's generator: it is set for this
    // post, and back again so that nothing else repeats itself.
    let before = fastrand::get_seed();
    // Spread out, since seeds next to each other start out alike.
    let seed = u64::from(id) * AUTHORS.len() as u64 + author as u64;
    fastrand::seed(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let post = (fastrand::u8(..8) != 0).then(|| {
        let mut post = FeedPost {
            author: author_user(author),
            published_at: Some(published_at),
            body: None,
            translation: None,
            media: Vec::new(),
            poll: None,
            url: Some(url.to_owned()),
        };
        if fastrand::u8(..5) == 0 {
            let (question, poll) = poll_results();
            post.body = Some(question.into());
            post.poll = Some(poll.ends_at(published_at + chrono::Duration::days(1)));
            return post;
        }
        if fastrand::u8(..3) == 0 {
            post.media = gallery();
        }
        if post.media.is_empty() || fastrand::u8(..4) != 0 {
            (post.body, post.translation) = match foreign() {
                Some((text, translation)) => (Some(text), Some(translation)),
                None => (Some(mention(author, hashtag(body()))), None),
            };
        }
        post
    });
    fastrand::seed(before);
    post
}

/// Tells the posts that the demo's posts reply to ([`parent_post`]). One that
/// another of a thread goes on is in the feed itself, and never asked for here
/// while it is.
pub struct DemoPosts;

#[async_trait]
impl PostResolver for DemoPosts {
    fn external_id(&self, url: &str) -> Option<String> {
        post_at(url).map(|(_, id)| external_id(id))
    }

    async fn post(&self, url: &str, _translate: bool) -> anyhow::Result<Posted> {
        Ok(match parent_post(url) {
            Some(post) => Posted::Post(Box::new(post)),
            None => Posted::Nothing,
        })
    }
}

/// What a feed stores post `n` under.
fn external_id(n: impl std::fmt::Display) -> String {
    format!("demo-{n}")
}

/// The post that the one after `last` goes on as a thread, if it does: about
/// one post in eight starts a thread, and a thread goes on about every other
/// time, up to [`MAX_THREAD`] posts. So about one post in six goes on another.
fn goes_on(last: Option<Last>) -> Option<Last> {
    let last = last.filter(|last| last.author < AUTHORS.len() && last.length < MAX_THREAD)?;
    let chance = if last.length == 1 { 8 } else { 2 };
    (fastrand::u8(..chance) == 0).then_some(last)
}

/// Post `n`, a post of its own.
#[cfg(test)]
fn generate(n: u64, published_at: DateTime<Utc>) -> (NewItem, DemoPost) {
    let (item, post, _) = generate_after(n, published_at, None);
    (item, post)
}

/// Post `n`, and what the post after it may go on from. Now and then it goes
/// on `last` itself ([`goes_on`]): it is then by the same author, replies to
/// that post (its reply's link is that post's own, which is what the web app
/// takes a thread by) and is no repost. A repost leaves nothing to go on from.
fn generate_after(
    n: u64,
    published_at: DateTime<Utc>,
    last: Option<Last>,
) -> (NewItem, DemoPost, Option<Last>) {
    let parent = goes_on(last);
    let author = parent.map_or_else(|| fastrand::usize(..AUTHORS.len()), |parent| parent.author);
    let (name, handle) = AUTHORS[author];
    let (repost, reply) = match parent {
        Some(parent) => (
            None,
            Some(FeedReply::new([author_user(author)]).url(post_url(handle, parent.n))),
        ),
        None => (repost(author), reply(author, published_at)),
    };
    let next = repost.is_none().then_some(Last {
        author,
        n,
        length: parent.map_or(1, |parent| parent.length + 1),
    });
    let media = if fastrand::u8(..) < 90 {
        gallery()
    } else {
        Vec::new()
    };
    // About one post with a gallery in four is media-only: it has no text.
    let mut body =
        (media.is_empty() || fastrand::u8(..4) != 0).then(|| mention(author, hashtag(body())));
    // About one post with text in ten is in another language, and translated.
    let mut translation = None;
    if body.is_some()
        && let Some((text, translated)) = foreign()
    {
        body = Some(text);
        translation = Some(translated);
    }
    // A post links to an article only without a gallery, as most networks show
    // a link's preview only then; and asks a poll only without either, as most
    // networks allow a poll only alone.
    let link_preview = if media.is_empty() {
        link_preview()
    } else {
        None
    };
    let poll = if media.is_empty() && link_preview.is_none() {
        poll(published_at).map(|(question, poll)| {
            body = Some(question.into());
            translation = None;
            poll
        })
    } else {
        None
    };
    // A post carries a broadcast only when it shows nothing else below its text.
    let plain = media.is_empty() && link_preview.is_none() && poll.is_none();
    let quote = quote(author, published_at)
        .or_else(|| (plain && fastrand::u8(..5) == 0).then(|| broadcast(author, published_at)));
    // And names an asset by its cashtag only then, too: its text is the one
    // that names it.
    let stock = (plain && quote.is_none() && fastrand::u8(..5) == 0).then(|| {
        let (text, card) = stock();
        body = Some(text);
        translation = None;
        card
    });
    let post = DemoPost {
        author: DemoAuthor {
            name: name.into(),
            handle: handle.into(),
            avatar_hue: avatar_hue(handle),
            avatar: Some(avatar(name, handle)),
            url: Some(profile_url(handle)),
            badges: badges(handle),
        },
        url: Some(post_url(handle, n)),
        repost,
        reply,
        body,
        translation,
        tagged: tagged(author, &media),
        disclosures: disclosures(!media.is_empty()),
        media,
        quote,
        link_preview,
        poll,
        stock,
        note: note(),
        like_animation: (fastrand::u8(..8) == 0).then(|| FeedAnimation::new(LIKE_ANIMATION)),
        metrics: DemoMetrics {
            replies: fastrand::u32(0..10),
            reposts: fastrand::u32(0..30),
            likes: fastrand::u32(0..200),
        },
    };
    let item = NewItem {
        external_id: external_id(n),
        published_at,
        payload: serde_json::to_value(&post).expect("DemoPost serializes"),
    };
    (item, post, next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{
        MAX_BADGE_LABEL, MAX_BADGES, MAX_LINK_DESCRIPTION, MAX_LINK_TITLE, MAX_NOTE_TEXT,
        MAX_NOTE_TITLE, MAX_POLL_LABEL, MAX_POLL_OPTIONS, MAX_QUOTE_TEXT,
    };

    #[test]
    fn lorem_is_capitalized_sentences_of_varied_length() {
        let bodies: Vec<String> = (0..200).map(|_| lorem()).collect();
        for body in &bodies {
            assert!(body.ends_with('.'), "{body}");
            for sentence in body.split(". ") {
                let sentence = sentence.trim_end_matches('.');
                assert!(sentence.chars().next().unwrap().is_uppercase(), "{body}");
                let words = sentence.split(' ').count();
                assert!((3..=16).contains(&words), "{body}");
            }
        }
        let lengths: std::collections::HashSet<usize> = bodies.iter().map(String::len).collect();
        assert!(lengths.len() > 10, "bodies vary in length");
    }

    #[test]
    fn some_bodies_are_formatted_with_combined_marks() {
        let bodies: Vec<FeedText> = (0..2000).map(|_| body()).collect();
        let spans: Vec<&FeedSpan> = bodies
            .iter()
            .filter_map(|body| match body {
                FeedText::Rich(spans) => Some(spans),
                FeedText::Plain(_) | FeedText::Blocks(_) => None,
            })
            .flatten()
            .collect();
        let rich = bodies
            .iter()
            .filter(|body| matches!(body, FeedText::Rich(_)))
            .count();
        assert!(
            (350..850).contains(&rich),
            "{rich} of 2000 bodies are formatted"
        );
        let mut with_emoji = 0;
        let mut emoji_inside = 0;
        for body in bodies.iter().filter(|b| !matches!(b, FeedText::Blocks(_))) {
            let plain = body.to_plain();
            // Emoji are the only characters outside ASCII.
            let text = plain.trim_end_matches(|c: char| !c.is_ascii());
            if text.len() < plain.len() {
                with_emoji += 1;
                assert!(text.ends_with(". "), "{plain}");
            }
            let text = text.trim_end();
            assert!(text.ends_with('.'), "{plain}");
            if !text.is_ascii() {
                emoji_inside += 1;
            }
            assert!(!plain.contains("  "), "{plain}");
        }
        assert!(
            (250..650).contains(&with_emoji),
            "{with_emoji} of 2000 bodies end with emoji"
        );
        assert!(
            (400..800).contains(&emoji_inside),
            "{emoji_inside} of 2000 bodies have emoji between words"
        );
        let marks = |span: &FeedSpan| {
            [
                span.bold,
                span.italic,
                span.underline,
                span.strike,
                span.code,
                span.link.is_some(),
            ]
        };
        for index in 0..6 {
            assert!(spans.iter().any(|span| marks(span)[index]));
        }
        assert!(
            spans
                .iter()
                .any(|span| marks(span).iter().filter(|on| **on).count() > 1)
        );
        for span in &spans {
            assert!(!span.text.is_empty());
            let formatted = marks(span).iter().any(|on| *on);
            if formatted {
                assert_eq!(span.text.trim(), span.text, "{span:?}");
                assert!(!span.text.ends_with('.'), "{span:?}");
            }
            if let Some(link) = &span.link {
                assert!(link.starts_with("https://example.com/"), "{link}");
            }
        }
    }

    #[test]
    fn some_bodies_are_structured() {
        let structured: Vec<Vec<FeedBlock>> = (0..2000)
            .filter_map(|_| match body() {
                FeedText::Blocks(blocks) => Some(blocks),
                _ => None,
            })
            .collect();
        assert!(
            (150..380).contains(&structured.len()),
            "{} of 2000 bodies are structured",
            structured.len()
        );
        let all: Vec<&FeedBlock> = structured.iter().flatten().collect();
        assert!(all.iter().any(|b| matches!(b, FeedBlock::Heading { .. })));
        assert!(
            all.iter()
                .any(|b| matches!(b, FeedBlock::List { ordered: true, .. }))
        );
        assert!(
            all.iter()
                .any(|b| matches!(b, FeedBlock::List { ordered: false, .. }))
        );
        assert!(all.iter().any(|b| matches!(b, FeedBlock::Code { .. })));
        assert!(
            all.iter()
                .any(|b| matches!(b, FeedBlock::Blockquote { .. }))
        );
        let nested = |block: &&FeedBlock| match block {
            FeedBlock::List { items, .. } => items
                .iter()
                .any(|item| item.0.iter().any(|b| matches!(b, FeedBlock::List { .. }))),
            _ => false,
        };
        assert!(all.iter().any(nested));
        for blocks in &structured {
            assert!(matches!(
                blocks
                    .iter()
                    .find(|b| !matches!(b, FeedBlock::Heading { .. })),
                Some(FeedBlock::Paragraph { .. })
            ));
            assert!(
                blocks
                    .iter()
                    .any(|b| matches!(b, FeedBlock::List { .. } | FeedBlock::Code { .. }))
            );
            for block in blocks {
                if let FeedBlock::Heading { level, .. } = block {
                    assert!((1..=3).contains(level));
                }
                if let FeedBlock::List { items, .. } = block {
                    assert!((2..=4).contains(&items.len()));
                }
            }
        }
    }

    #[test]
    fn galleries_hold_one_to_max_media() {
        let counts: Vec<usize> = (0..2000).map(|_| media_count()).collect();
        assert!(counts.iter().all(|n| (1..=MAX_MEDIA).contains(n)));
        assert!(counts.contains(&1) && counts.contains(&MAX_MEDIA));
    }

    #[test]
    fn galleries_mix_pictures_and_clips() {
        let galleries: Vec<Vec<FeedMedia>> = (0..2000).map(|_| gallery()).collect();
        let videos = |media: &[FeedMedia]| {
            media
                .iter()
                .filter(|m| matches!(m, FeedMedia::Video(_)))
                .count()
        };
        assert!(galleries.iter().all(|g| (1..=MAX_MEDIA).contains(&g.len())));
        assert!(galleries.iter().any(|g| videos(g) == 0));
        assert!(galleries.iter().any(|g| videos(g) == 1 && g.len() == 1));
        assert!(
            galleries
                .iter()
                .any(|g| videos(g) > 1 && videos(g) == g.len())
        );
        assert!(
            galleries
                .iter()
                .any(|g| videos(g) > 0 && videos(g) < g.len())
        );
    }

    #[test]
    fn some_gallery_items_are_explicit() {
        let explicit = |media: &FeedMedia| match media {
            FeedMedia::Image(image) => image.explicit,
            FeedMedia::Video(video) => video.explicit,
        };
        let galleries: Vec<Vec<FeedMedia>> = (0..2000).map(|_| gallery()).collect();
        assert!(galleries.iter().any(|g| !g.iter().any(explicit)));
        // Each item on its own: a gallery may hold both.
        assert!(
            galleries
                .iter()
                .any(|g| g.iter().any(explicit) && !g.iter().all(explicit))
        );
        let flagged = |video: bool| {
            galleries
                .iter()
                .flatten()
                .any(|m| matches!(m, FeedMedia::Video(_)) == video && explicit(m))
        };
        assert!(flagged(true) && flagged(false));
    }

    #[test]
    fn clips_exist_and_differ() {
        let static_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../web/static");
        for index in 0..CLIPS.len() {
            let video = clip(index);
            for url in [&video.url, video.poster.as_ref().unwrap()] {
                let path = static_dir.join(url.trim_start_matches('/'));
                assert!(path.is_file(), "{} is missing", path.display());
            }
            assert!(video.width.is_some() && video.duration.unwrap() > 0.0);
        }
        let urls: std::collections::HashSet<String> =
            clips(CLIPS.len()).into_iter().map(|v| v.url).collect();
        assert_eq!(urls.len(), CLIPS.len());
    }

    #[test]
    fn animations_exist_and_appear_in_galleries() {
        let static_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../web/static");
        for index in 0..ANIMATIONS.len() {
            let image = animation(index);
            let path = static_dir.join(image.url.trim_start_matches('/'));
            assert!(path.is_file(), "{} is missing", path.display());
            assert_eq!(image.animated, Some(true));
            assert!(image.width.is_some() && image.alt.is_some());
        }
        let is_animation = |media: &FeedMedia| matches!(media, FeedMedia::Image(image) if image.animated == Some(true));
        let galleries: Vec<Vec<FeedMedia>> = (0..2000).map(|_| gallery()).collect();
        assert!(
            galleries
                .iter()
                .any(|g| g.len() == 1 && is_animation(&g[0]))
        );
        assert!(
            galleries
                .iter()
                .any(|g| g.len() > 1 && g.iter().any(is_animation))
        );
    }

    #[test]
    fn pictures_are_sized_svg_data_urls() {
        for _ in 0..100 {
            let image = picture();
            let svg = image.url.strip_prefix("data:image/svg+xml,").unwrap();
            assert!(!svg.contains(['<', '>', '#', '"', ' ']), "{svg}");
            assert!(
                svg.starts_with("%3Csvg") && svg.ends_with("%3C/svg%3E"),
                "{svg}"
            );
            let (width, height) = (image.width.unwrap(), image.height.unwrap());
            assert!(SIZES.contains(&(width, height)));
            assert!(svg.contains(&format!("width='{width}'")), "{svg}");
            assert!(image.alt.unwrap().starts_with("Abstract "));
        }
    }

    #[test]
    fn posts_without_media_omit_the_field() {
        let mut post = generate(1, Utc::now()).1;
        post.media.clear();
        let value = serde_json::to_value(&post).unwrap();
        assert!(value.get("media").is_none());
        // Posts stored before galleries existed still read.
        let back: DemoPost = serde_json::from_value(value).unwrap();
        assert!(back.media.is_empty());
    }

    #[test]
    fn some_posts_carry_a_note() {
        let notes: Vec<Option<FeedNote>> = (0..2000).map(|_| note()).collect();
        let with = notes.iter().flatten().count();
        assert!(
            (100..500).contains(&with),
            "{with} of 2000 posts have a note"
        );
        for tone in [
            FeedNoteTone::Info,
            FeedNoteTone::Warning,
            FeedNoteTone::Destructive,
        ] {
            assert!(notes.iter().flatten().any(|note| note.tone == tone));
        }
        assert!(notes.iter().flatten().any(|note| note.title.is_none()));
        assert!(
            NOTES
                .iter()
                .all(|(_, title, text)| text.len() <= MAX_NOTE_TEXT
                    && title.is_none_or(|title| title.len() <= MAX_NOTE_TITLE))
        );
    }

    /// Draws `pick` for 2000 random authors and checks how often it names people
    /// (within `share`), that it names 1 to `max` of them, every count included,
    /// and never the author or anyone twice.
    fn check_named_authors(
        pick: impl Fn(usize) -> Option<Vec<FeedUser>>,
        share: std::ops::Range<usize>,
        max: usize,
    ) {
        let picks: Vec<(usize, Option<Vec<FeedUser>>)> = (0..2000)
            .map(|_| {
                let author = fastrand::usize(..AUTHORS.len());
                (author, pick(author))
            })
            .collect();
        let with = picks.iter().filter(|(_, users)| users.is_some()).count();
        assert!(share.contains(&with), "{with} of 2000 posts name people");
        for (author, users) in &picks {
            let Some(users) = users else { continue };
            assert!((1..=max).contains(&users.len()));
            let mut handles: Vec<&str> = users
                .iter()
                .map(|user| user.handle.as_deref().unwrap())
                .collect();
            assert!(!handles.contains(&AUTHORS[*author].1), "names the author");
            handles.sort_unstable();
            handles.dedup();
            assert_eq!(handles.len(), users.len(), "names someone twice");
        }
        for count in 1..=max {
            assert!(
                picks
                    .iter()
                    .any(|(_, users)| users.as_ref().is_some_and(|users| users.len() == count))
            );
        }
    }

    #[test]
    fn some_posts_reply_to_other_authors() {
        let now = Utc::now();
        check_named_authors(
            |author| reply(author, now).map(|reply| reply.to),
            300..700,
            4,
        );
    }

    #[tokio::test]
    async fn a_reply_links_to_a_post_made_up_the_same_each_time() {
        let now = Utc::now();
        let replies = (0..4000).filter_map(|n| reply(n % AUTHORS.len(), now));
        let (mut posts, mut missing) = (Vec::new(), 0);
        for reply in replies {
            let url = reply.url.unwrap();
            let id = DemoPosts.external_id(&url).unwrap();
            assert!(url.ends_with(&id.replace("demo-", "/posts/")), "{url}");
            let post = match DemoPosts.post(&url, true).await.unwrap() {
                Posted::Post(post) => post,
                Posted::Nothing => {
                    missing += 1;
                    continue;
                }
                busy => panic!("{busy:?}"),
            };
            assert_eq!(parent_post(&url).as_ref(), Some(&*post));
            // It is by the first it replies to, and came before the reply.
            assert_eq!(post.author, reply.to[0]);
            assert_eq!(post.url, Some(url));
            let age = now - post.published_at.unwrap();
            assert!((300..=3 * 86_400).contains(&age.num_seconds()), "{age}");
            assert!(post.body.is_some() || !post.media.is_empty());
            posts.push(post);
        }
        let total = posts.len() + missing;
        let share = |count: usize| count * 100 / total;
        assert!((8..18).contains(&share(missing)), "{missing} of {total}");
        let count = |test: fn(&FeedPost) -> bool| posts.iter().filter(|post| test(post)).count();
        assert!((10..26).contains(&share(count(|post| post.poll.is_some()))));
        assert!((14..34).contains(&share(count(|post| !post.media.is_empty()))));
        assert!(count(|post| post.body.is_none()) > 0);
        assert!(count(|post| post.translation.is_some()) > 0);

        // Making one up leaves the generator as it was.
        fastrand::seed(7);
        let next = fastrand::u64(..);
        fastrand::seed(7);
        parent_post(posts[0].url.as_deref().unwrap());
        assert_eq!(fastrand::u64(..), next);
    }

    #[test]
    fn only_the_link_of_a_demo_post_is_one() {
        let handle = AUTHORS[1].1;
        assert_eq!(post_at(&post_url(handle, 7)), Some((1, 7)));
        // A feed's own post that it no longer holds is gone.
        assert_eq!(parent_post(&post_url(handle, 7)), None);
        for url in [
            String::new(),
            profile_url(handle),
            post_url("nobody", 7),
            post_url(handle, ""),
            post_url(handle, "07"),
            post_url(handle, "-7"),
            post_url(handle, "7/x"),
            post_url(handle, "99999999999"),
            post_url(handle, 7).replace("example.com", "example.org"),
        ] {
            assert_eq!(post_at(&url), None, "{url}");
        }
    }

    #[test]
    fn a_stored_post_reads_as_one_by_itself() {
        for n in 1..200 {
            let (item, post) = generate(n, Utc::now());
            let at = item.published_at;
            let told = FeedPost::stored(item).unwrap();
            assert_eq!(told.author.name, post.author.name);
            assert_eq!(told.author.badges, post.author.badges);
            assert_eq!(told.published_at, Some(at));
            assert_eq!(told.body, post.body);
            assert_eq!(told.translation, post.translation);
            assert_eq!(told.media, post.media);
            assert_eq!(told.poll, post.poll);
            assert_eq!(told.url, post.url);
        }
    }

    #[test]
    fn some_posts_go_on_the_post_before_them_as_a_thread() {
        let now = Utc::now();
        let mut last = None;
        let posts: Vec<DemoPost> = (1..=4000)
            .map(|n| {
                let (_, post, next) = generate_after(n, now, last);
                last = next;
                post
            })
            .collect();

        // The web app's rule (`web/src/lib/sources/kit/thread.ts`): a reply to
        // the very post before it, by the same author, neither a repost.
        let mut going_on = 0;
        let mut lengths = Vec::new();
        let mut length = 1;
        for pair in posts.windows(2) {
            let (older, newer) = (&pair[0], &pair[1]);
            let parent = newer.reply.as_ref().and_then(|reply| reply.url.as_ref());
            // Any other reply is to a post that is not in the feed.
            if parent.is_none() || parent != older.url.as_ref() {
                assert!(parent.is_none_or(|url| posts.iter().all(|p| p.url.as_ref() != Some(url))));
                lengths.push(length);
                length = 1;
                continue;
            }
            assert_eq!(newer.author.handle, older.author.handle);
            assert!(newer.repost.is_none() && older.repost.is_none());
            // It replies to its own author alone.
            let to = &newer.reply.as_ref().unwrap().to;
            assert_eq!(to.len(), 1);
            assert_eq!(to[0].handle.as_deref(), Some(newer.author.handle.as_str()));
            going_on += 1;
            length += 1;
        }
        lengths.push(length);
        assert!(
            (450..900).contains(&going_on),
            "{going_on} of 4000 posts go on a thread"
        );
        assert!(lengths.iter().all(|length| *length <= MAX_THREAD));
        for length in 1..=MAX_THREAD {
            assert!(lengths.contains(&length), "no thread of {length} posts");
        }
    }

    #[test]
    fn a_post_goes_on_no_repost_and_no_thread_at_its_longest() {
        let now = Utc::now();
        for n in 1..=500 {
            let (_, post, next) = generate_after(n, now, None);
            assert_eq!(next.is_none(), post.repost.is_some());
            assert!(next.is_none_or(|next| next.n == n && next.length == 1));
        }
        let full = Last {
            author: 0,
            n: 1,
            length: MAX_THREAD,
        };
        assert!((0..200).all(|_| goes_on(Some(full)).is_none()));
        assert!((0..200).all(|_| goes_on(None).is_none()));
        // An author a saved state names that is no more.
        let gone = Last {
            author: AUTHORS.len(),
            n: 1,
            length: 2,
        };
        assert!((0..200).all(|_| goes_on(Some(gone)).is_none()));
    }

    #[test]
    fn a_state_saved_before_threads_reads() {
        let state: DemoState = serde_json::from_value(serde_json::json!({"counter": 7})).unwrap();
        assert_eq!((state.counter, state.last), (7, None));
    }

    #[test]
    fn some_posts_are_reposted_by_other_authors() {
        check_named_authors(|author| repost(author).map(|repost| repost.by), 200..500, 3);
    }

    #[test]
    fn posts_without_a_reply_or_repost_omit_the_fields() {
        let mut post = generate(1, Utc::now()).1;
        post.reply = None;
        post.repost = None;
        let value = serde_json::to_value(&post).unwrap();
        assert!(value.get("reply").is_none());
        assert!(value.get("repost").is_none());
        let back: DemoPost = serde_json::from_value(value).unwrap();
        assert!(back.reply.is_none());
        assert!(back.repost.is_none());
    }

    #[test]
    fn some_posts_quote_an_earlier_post_by_another_author() {
        let now = Utc::now();
        let quotes: Vec<(usize, Option<FeedQuote>)> = (0..2000)
            .map(|_| {
                let author = fastrand::usize(..AUTHORS.len());
                (author, quote(author, now))
            })
            .collect();
        let with = quotes.iter().filter(|(_, quote)| quote.is_some()).count();
        assert!((200..500).contains(&with), "{with} of 2000 posts quote one");
        let unavailable = quotes
            .iter()
            .filter(|(_, quote)| quote.as_ref().is_some_and(|q| q.unavailable.is_some()))
            .count();
        assert!(
            (10..100).contains(&unavailable),
            "{unavailable} of {with} quotes are unavailable"
        );
        for (author, quote) in &quotes {
            let Some(quote) = quote else { continue };
            if quote.unavailable.is_some() {
                assert!(quote.author.is_none() && quote.text.is_none() && quote.media.is_empty());
                assert!(quote.url.is_some());
                continue;
            }
            let quoted = quote.author.as_ref().unwrap();
            assert_ne!(quoted.handle.as_deref(), Some(AUTHORS[*author].1));
            assert!(quote.published_at.unwrap() < now);
            let handle = quoted.handle.as_deref().unwrap();
            assert_eq!(quoted.url, Some(profile_url(handle)));
            let prefix = format!("https://example.com/@{handle}/posts/");
            assert!(quote.url.as_ref().unwrap().starts_with(&prefix));
            assert!(quote.text.is_some() || !quote.media.is_empty());
            assert!(
                quote
                    .text
                    .as_ref()
                    .is_none_or(|text| text.to_plain().len() <= MAX_QUOTE_TEXT)
            );
        }
        let quotes: Vec<&FeedQuote> = quotes
            .iter()
            .filter_map(|(_, q)| q.as_ref().filter(|q| q.unavailable.is_none()))
            .collect();
        assert!(
            quotes
                .iter()
                .any(|q| q.text.is_some() && q.media.is_empty())
        );
        assert!(
            quotes
                .iter()
                .any(|q| q.text.is_some() && !q.media.is_empty())
        );
        assert!(quotes.iter().any(|q| q.text.is_none()));
    }

    #[test]
    fn some_quoted_posts_quote_an_earlier_post_by_a_third_author() {
        let now = Utc::now();
        let quotes: Vec<(usize, FeedQuote)> = (0..6000)
            .filter_map(|_| {
                let author = fastrand::usize(..AUTHORS.len());
                Some((author, quote(author, now)?))
            })
            .filter(|(_, quote)| quote.unavailable.is_none())
            .collect();
        let nested: Vec<(usize, &FeedQuote, &FeedQuote)> = quotes
            .iter()
            .filter_map(|(author, quote)| Some((*author, quote, quote.quote.as_deref()?)))
            .collect();
        assert!(
            (quotes.len() / 8..quotes.len() / 2).contains(&nested.len()),
            "{} of {} quoted posts quote one",
            nested.len(),
            quotes.len()
        );
        assert!(nested.iter().any(|(.., inner)| inner.unavailable.is_some()));
        for (author, quote, inner) in &nested {
            // As deep as it goes.
            assert_eq!(inner.quote, None);
            assert!(inner.url.is_some());
            if inner.unavailable.is_some() {
                assert!(inner.author.is_none() && inner.text.is_none() && inner.media.is_empty());
                continue;
            }
            let third = inner.author.as_ref().unwrap().handle.as_deref();
            assert_ne!(third, Some(AUTHORS[*author].1));
            assert_ne!(third, quote.author.as_ref().unwrap().handle.as_deref());
            assert!(inner.published_at.unwrap() < quote.published_at.unwrap());
            assert!(inner.text.is_some() || !inner.media.is_empty());
        }
    }

    #[test]
    fn posts_and_authors_link_to_their_pages() {
        let (item, post) = generate(7, Utc::now());
        let handle = &post.author.handle;
        let profile = format!("https://example.com/@{handle}");
        assert_eq!(post.author.url.as_deref(), Some(profile.as_str()));
        assert_eq!(post.url, Some(format!("{profile}/posts/7")));
        assert_eq!(item.payload["url"], format!("{profile}/posts/7").as_str());
        for user in other_authors(0, 3) {
            let handle = user.handle.as_deref().unwrap();
            assert_eq!(user.url, Some(format!("https://example.com/@{handle}")));
        }
    }

    #[test]
    fn some_texts_mention_other_authors_by_a_link_to_their_profile() {
        let own = format!("@{}", AUTHORS[2].1);
        let mut mentioning = 0;
        for _ in 0..2000 {
            let FeedText::Rich(spans) = mention(2, "Lorem ipsum.".into()) else {
                continue;
            };
            let named: Vec<&FeedSpan> = spans.iter().filter(|s| s.text.starts_with('@')).collect();
            assert!((1..=2).contains(&named.len()), "{spans:?}");
            for span in named {
                assert_ne!(span.text, own);
                let handle = &span.text[1..];
                assert!(AUTHORS.iter().any(|author| author.1 == handle));
                assert_eq!(span.link, Some(profile_url(handle)));
            }
            assert!(FeedText::rich(spans).to_plain().ends_with(". Lorem ipsum."));
            mentioning += 1;
        }
        assert!(
            (200..500).contains(&mentioning),
            "{mentioning} of 2000 texts mention someone"
        );
        // A text in blocks is left as it is.
        let blocks = FeedText::blocks([FeedBlock::code("ls", None)]);
        assert!((0..50).all(|_| mention(2, blocks.clone()) == blocks));
    }

    #[test]
    fn some_likes_have_an_animation_of_the_web_apps() {
        let posts: Vec<DemoPost> = (0..2000)
            .map(|n| generate_after(n, Utc::now(), None).1)
            .collect();
        let animated: Vec<&FeedAnimation> = posts
            .iter()
            .filter_map(|post| post.like_animation.as_ref())
            .collect();
        assert!((150..=350).contains(&animated.len()), "{}", animated.len());
        // A path of the web app's, whose file is there.
        for animation in animated {
            assert_eq!(animation.url, LIKE_ANIMATION);
            assert_eq!(animation.until, None);
        }
        let file = format!(
            "{}/../web/static{LIKE_ANIMATION}",
            env!("CARGO_MANIFEST_DIR")
        );
        let lottie: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        assert!(lottie["layers"].is_array());
    }

    #[test]
    fn some_texts_end_with_a_hashtag_that_may_have_a_picture() {
        let tags: Vec<FeedSpan> = (0..2000)
            .filter_map(|_| match hashtag("Lorem ipsum.".into()) {
                FeedText::Rich(mut spans) => spans.pop(),
                _ => None,
            })
            .collect();
        assert!((150..370).contains(&tags.len()), "{} of 2000", tags.len());
        assert!(tags.iter().any(|tag| tag.icon.is_none()));
        for (name, _) in FLAGGED {
            let tag = tags.iter().find(|tag| tag.text[1..] == **name).unwrap();
            let svg = &tag.icon.as_ref().unwrap().url;
            assert!(svg.starts_with("data:image/svg+xml,"));
            assert!(!svg.contains(['<', '>', '#', '"', ' ']), "{svg}");
        }
        // One bio has one too.
        let bio = profile_of("adabyte").unwrap().bio;
        assert!(matches!(bio, Some(FeedText::Rich(spans)) if spans.last().unwrap().icon.is_some()));
    }

    #[test]
    fn every_author_has_a_profile() {
        // And the organization.
        assert_eq!(TOLD.len(), AUTHORS.len() + 1);
        let profiles: Vec<FeedProfile> = AUTHORS
            .iter()
            .map(|(_, handle)| profile_of(handle).expect("a demo author has a profile"))
            .collect();
        for (index, profile) in profiles.iter().enumerate() {
            assert_eq!(profile.user, author_user(index));
            assert!(profile.joined_at.is_some());
            assert!(profile.followers.is_some() && profile.following.is_some());
            if let Some(banner) = &profile.banner {
                assert_eq!((banner.width, banner.height), (Some(1500), Some(500)));
                assert!(!banner.url.contains(['<', '>', '#', '"', ' ']));
            }
        }
        assert!(profiles.iter().any(|profile| profile.banner.is_none()));
        assert!(profiles.iter().any(|profile| profile.bio.is_none()));
        // A handle is the same in any case, and a profile the same each time.
        assert_eq!(profile_of("AdaByte"), Some(profiles[0].clone()));
        assert_eq!(profile_of("nobody"), None);
        // Whatever account a badge stands for has one, by the badge's name.
        let accounts: Vec<FeedBadge> = AUTHORS
            .iter()
            .flat_map(|(_, handle)| badges(handle))
            .filter(|badge| badge.handle.is_some())
            .collect();
        assert!(!accounts.is_empty());
        for badge in accounts {
            let user = profile_of(&badge.handle.unwrap()).unwrap().user;
            assert_eq!((user.name, user.url), (badge.label, badge.url));
        }
    }

    #[test]
    fn some_authors_carry_badges() {
        let all: Vec<FeedBadge> = AUTHORS
            .iter()
            .flat_map(|(_, handle)| badges(handle))
            .collect();
        assert!(all.contains(&FeedBadge::verified()));
        assert!(all.iter().any(|b| b.icon.is_none() && b.image.is_none()));
        assert!(all.iter().any(|b| b.image.is_some()));
        assert!(AUTHORS.iter().any(|(_, handle)| badges(handle).is_empty()));
        for (_, handle) in AUTHORS {
            assert!(badges(handle).len() <= MAX_BADGES);
        }
        for badge in &all {
            assert!(badge.label.chars().count() <= MAX_BADGE_LABEL);
            if let Some(image) = &badge.image {
                assert!(!image.contains(['<', '>', '#', '"', ' ']), "{image}");
            }
        }
        let (item, post) = generate(1, Utc::now());
        assert_eq!(post.author.badges, badges(&post.author.handle));
        assert_eq!(
            item.payload["author"].get("badges").is_some(),
            !post.author.badges.is_empty()
        );
        for user in other_authors(0, 7) {
            assert_eq!(user.badges, badges(user.handle.as_deref().unwrap()));
        }
    }

    #[test]
    fn authors_have_initials_avatars() {
        for (name, handle) in AUTHORS {
            let url = avatar(name, handle);
            let svg = url.strip_prefix("data:image/svg+xml,").unwrap();
            assert!(!svg.contains(['<', '>', '#', '"', ' ']), "{svg}");
            let initials: String = name.split(' ').take(2).map(|p| &p[..1]).collect();
            assert!(svg.contains(&format!("%3E{initials}%3C/text%3E")), "{svg}");
        }
        let post = generate(1, Utc::now()).1;
        assert_eq!(
            post.author.avatar,
            Some(avatar(&post.author.name, &post.author.handle))
        );
        assert!(other_authors(0, 2).iter().all(|user| user.avatar.is_some()));
    }

    #[test]
    fn posts_without_links_omit_the_fields() {
        let mut post = generate(1, Utc::now()).1;
        post.url = None;
        post.author.url = None;
        post.author.avatar = None;
        let value = serde_json::to_value(&post).unwrap();
        assert!(value.get("url").is_none());
        assert!(value["author"].get("url").is_none());
        let back: DemoPost = serde_json::from_value(value).unwrap();
        assert!(back.url.is_none() && back.author.url.is_none());
    }

    #[test]
    fn some_posts_are_in_another_language_with_a_translation() {
        let posts: Vec<DemoPost> = (0..2000).map(|n| generate(n, Utc::now()).1).collect();
        let translated: Vec<&DemoPost> = posts
            .iter()
            .filter(|post| post.translation.is_some())
            .collect();
        assert!(
            (60..320).contains(&translated.len()),
            "{} of 2000 posts have a translation",
            translated.len()
        );
        for post in &translated {
            // Its text is one of the demo's, and the translation is of it.
            let translation = post.translation.as_ref().unwrap();
            let entry = FOREIGN
                .iter()
                .find(|(_, text, _)| post.body == Some((*text).into()))
                .expect("a translated post is one of the demo's");
            assert_eq!(translation.text, entry.2.into());
            assert_eq!(translation.source_language.as_deref(), entry.0);
            // A poll's question is never one.
            assert!(post.poll.is_none());
        }
        assert!(
            translated.iter().any(|post| post
                .translation
                .as_ref()
                .unwrap()
                .source_language
                .is_none())
        );
        // Every code names a language, as the kit keeps only such.
        for (language, text, translated) in FOREIGN {
            assert!(!text.is_empty() && !translated.is_empty() && text != translated);
            if let Some(code) = language {
                let kept = FeedTranslation::new(*translated).source_language(code);
                assert_eq!(kept.source_language.as_deref(), Some(*code));
            }
        }
        // Quoted posts have them too.
        let quoted = (0..4000)
            .filter_map(|_| quoted_post(&[0], Utc::now()))
            .filter(|(_, quote)| quote.translation.is_some())
            .inspect(|(_, quote)| assert!(quote.text.is_some()))
            .count();
        assert!(
            quoted > 100,
            "{quoted} of 4000 quoted posts have a translation"
        );
        // A post without one is stored without the field.
        let plain = posts
            .iter()
            .find(|post| post.translation.is_none())
            .unwrap();
        let value = serde_json::to_value(plain).unwrap();
        assert!(value.get("translation").is_none());
        let back: DemoPost = serde_json::from_value(value).unwrap();
        assert!(back.translation.is_none());
    }

    #[test]
    fn posts_without_a_quote_omit_the_field() {
        let mut post = generate(1, Utc::now()).1;
        post.quote = None;
        let value = serde_json::to_value(&post).unwrap();
        assert!(value.get("quote").is_none());
        let back: DemoPost = serde_json::from_value(value).unwrap();
        assert!(back.quote.is_none());
    }

    #[test]
    fn some_posts_link_to_an_article() {
        let previews: Vec<FeedLinkPreview> = (0..2000).filter_map(|_| link_preview()).collect();
        assert!(
            (350..650).contains(&previews.len()),
            "{} of 2000 posts link to an article",
            previews.len()
        );
        for preview in &previews {
            assert!(preview.url.starts_with("https://"));
            assert!(preview.title.is_some());
            if let Some(image) = &preview.image {
                assert_eq!((image.width, image.height), (Some(1200), Some(630)));
                assert!(image.url.starts_with("data:image/svg+xml,"));
            }
        }
        assert!(previews.iter().any(|p| p.image.is_none()));
        assert!(previews.iter().any(|p| p.description.is_none()));
        assert!(previews.iter().any(|p| p.site_name.is_none()));
        assert!(ARTICLES.iter().all(|(_, _, title, description)| {
            title.chars().count() <= MAX_LINK_TITLE
                && description.is_none_or(|d| d.chars().count() <= MAX_LINK_DESCRIPTION)
        }));
    }

    #[test]
    fn only_posts_without_a_gallery_link_to_an_article() {
        let posts: Vec<DemoPost> = (0..2000).map(|n| generate(n, Utc::now()).1).collect();
        assert!(posts.iter().any(|post| post.link_preview.is_some()));
        assert!(
            posts
                .iter()
                .all(|post| post.link_preview.is_none() || post.media.is_empty())
        );
    }

    #[test]
    fn posts_without_a_link_preview_omit_the_field() {
        let mut post = generate(1, Utc::now()).1;
        post.link_preview = None;
        let value = serde_json::to_value(&post).unwrap();
        assert!(value.get("link_preview").is_none());
        let back: DemoPost = serde_json::from_value(value).unwrap();
        assert!(back.link_preview.is_none());
    }

    #[test]
    fn some_posts_ask_a_poll() {
        let now = Utc::now();
        let polls: Vec<(&str, FeedPoll)> = (0..2000).filter_map(|_| poll(now)).collect();
        assert!(
            (150..350).contains(&polls.len()),
            "{} of 2000 posts ask a poll",
            polls.len()
        );
        for (question, poll) in &polls {
            assert!(question.ends_with('?'));
            assert!((2..=MAX_POLL_OPTIONS).contains(&poll.options.len()));
            for option in &poll.options {
                assert!(option.label.is_some() || option.emoji.is_some());
                assert!(
                    option
                        .label
                        .as_ref()
                        .is_none_or(|l| l.chars().count() <= MAX_POLL_LABEL)
                );
            }
            if let Some(total) = poll.total_votes {
                assert_eq!(
                    total,
                    poll.options.iter().filter_map(|o| o.votes).sum::<u32>()
                );
            }
        }
        let open = |p: &FeedPoll| p.ends_at.map(|end| end > now);
        assert!(polls.iter().any(|(_, p)| open(p) == Some(true)));
        assert!(polls.iter().any(|(_, p)| open(p) == Some(false)));
        assert!(polls.iter().any(|(_, p)| p.ends_at.is_none()));
        assert!(polls.iter().any(|(_, p)| p.total_votes.is_none()));
        assert!(
            polls
                .iter()
                .any(|(_, p)| p.options.iter().all(|o| o.votes.is_none()))
        );
        assert!(
            polls
                .iter()
                .any(|(_, p)| p.options.iter().any(|o| o.label.is_none()))
        );

        // Some polls picture every option, some all but one, most none: each
        // picture is a square SVG with its size and a description.
        let pictured = |p: &FeedPoll| p.options.iter().filter(|o| o.image.is_some()).count();
        assert!(polls.iter().any(|(_, p)| pictured(p) == p.options.len()));
        assert!(
            polls
                .iter()
                .any(|(_, p)| pictured(p) > 0 && pictured(p) < p.options.len())
        );
        assert!(polls.iter().any(|(_, p)| pictured(p) == 0));
        for image in polls
            .iter()
            .flat_map(|(_, p)| p.options.iter().filter_map(|o| o.image.as_ref()))
        {
            assert!(image.url.starts_with("data:image/svg+xml,"));
            assert_eq!(
                (image.width, image.height),
                (Some(POLL_PICTURE), Some(POLL_PICTURE))
            );
            assert!(image.alt.is_some());
        }
    }

    #[test]
    fn only_posts_without_a_gallery_or_link_ask_a_poll() {
        let posts: Vec<DemoPost> = (0..2000).map(|n| generate(n, Utc::now()).1).collect();
        let polls: Vec<&DemoPost> = posts.iter().filter(|post| post.poll.is_some()).collect();
        assert!(!polls.is_empty());
        for post in polls {
            assert!(post.media.is_empty() && post.link_preview.is_none());
            let Some(FeedText::Plain(question)) = &post.body else {
                panic!("a poll's question is plain text");
            };
            assert!(POLLS.iter().any(|(q, ..)| q == question));
        }
    }

    #[test]
    fn votes_go_to_open_polls_only() {
        let now = Utc::now();
        let open = || {
            FeedPoll::new([FeedPollOption::from("A").votes(1)])
                .total_votes(1)
                .ends_at(now + chrono::Duration::hours(1))
        };
        let mut poll = open();
        vote(&mut poll, now);
        assert!(poll.options[0].votes > Some(1));
        assert_eq!(poll.total_votes, poll.options[0].votes);

        let mut closed = open().ends_at(now - chrono::Duration::hours(1));
        vote(&mut closed, now);
        assert_eq!(closed.options[0].votes, Some(1));

        let mut uncounted = FeedPoll::new(["A".into()]);
        vote(&mut uncounted, now);
        assert_eq!(uncounted.options[0].votes, None);
    }

    #[test]
    fn posts_without_a_poll_omit_the_field() {
        let mut post = generate(1, Utc::now()).1;
        post.poll = None;
        let value = serde_json::to_value(&post).unwrap();
        assert!(value.get("poll").is_none());
        let back: DemoPost = serde_json::from_value(value).unwrap();
        assert!(back.poll.is_none());
    }

    #[test]
    fn some_posts_with_a_gallery_have_no_text() {
        let posts: Vec<DemoPost> = (0..2000).map(|n| generate(n, Utc::now()).1).collect();
        let without = posts.iter().filter(|post| post.body.is_none()).count();
        let galleries = posts.iter().filter(|post| !post.media.is_empty()).count();
        assert!(
            (galleries / 8..galleries / 2).contains(&without),
            "{without} of {galleries} posts with a gallery have no text"
        );
        // A post without text always has a gallery, so it is never empty.
        assert!(
            posts
                .iter()
                .all(|post| post.body.is_some() || !post.media.is_empty())
        );
    }

    #[test]
    fn posts_without_text_omit_the_field() {
        let mut post = generate(1, Utc::now()).1;
        post.body = None;
        let value = serde_json::to_value(&post).unwrap();
        assert!(value.get("body").is_none());
        let back: DemoPost = serde_json::from_value(value).unwrap();
        assert!(back.body.is_none());
    }

    #[test]
    fn some_galleries_have_other_authors_tagged() {
        let posts: Vec<DemoPost> = (0..4000).map(|n| generate(n, Utc::now()).1).collect();
        let tagged = posts.iter().filter(|post| !post.tagged.is_empty());
        let mut count = 0;
        for post in tagged {
            count += 1;
            assert!(!post.media.is_empty() && post.tagged.len() <= 4);
            let author = Some(&post.author.handle);
            assert!(
                post.tagged
                    .iter()
                    .all(|user| user.handle.as_ref() != author)
            );
        }
        assert!((100..600).contains(&count), "{count} of 4000 posts");
        let mut quotes = posts.iter().filter_map(|post| post.quote.as_ref());
        assert!(quotes.any(|quote| !quote.tagged.is_empty()));
        let post = posts.iter().find(|post| post.tagged.is_empty());
        let value = serde_json::to_value(post.unwrap()).unwrap();
        assert!(value.get("tagged").is_none());
    }

    #[test]
    fn some_posts_disclose_something() {
        let posts: Vec<DemoPost> = (0..4000).map(|n| generate(n, Utc::now()).1).collect();
        for kind in [
            FeedDisclosureKind::Ai,
            FeedDisclosureKind::Paid,
            FeedDisclosureKind::Other,
        ] {
            let says = |found: &[FeedDisclosure]| found.iter().any(|one| one.kind == kind);
            let with = posts.iter().filter(|post| says(&post.disclosures)).count();
            assert!((50..500).contains(&with), "{with} of 4000 posts: {kind:?}");
            let mut quotes = posts.iter().filter_map(|post| post.quote.as_ref());
            assert!(quotes.any(|quote| says(&quote.disclosures)));
        }
        for post in &posts {
            assert!(
                !post.media.is_empty()
                    || post
                        .disclosures
                        .iter()
                        .all(|one| one.kind != FeedDisclosureKind::Ai)
            );
        }
        let post = posts.iter().find(|post| post.disclosures.is_empty());
        let value = serde_json::to_value(post.unwrap()).unwrap();
        assert!(value.get("disclosures").is_none());
    }

    #[test]
    fn posts_without_a_note_omit_the_field() {
        let mut post = generate(1, Utc::now()).1;
        post.note = None;
        let value = serde_json::to_value(&post).unwrap();
        assert!(value.get("note").is_none());
        let back: DemoPost = serde_json::from_value(value).unwrap();
        assert!(back.note.is_none());
    }

    #[test]
    fn some_plain_posts_name_an_asset_and_carry_its_stock_card() {
        let now = Utc::now();
        let posts: Vec<DemoPost> = (0..4000).map(|n| generate(n, now).1).collect();
        let with: Vec<&DemoPost> = posts.iter().filter(|post| post.stock.is_some()).collect();
        assert!((100..600).contains(&with.len()), "{} of 4000", with.len());
        let mut symbols = std::collections::HashSet::new();
        for post in with {
            // Nothing else shows below the post's text.
            assert!(post.media.is_empty() && post.link_preview.is_none() && post.poll.is_none());
            assert!(post.quote.is_none() && post.translation.is_none());
            let stock = post.stock.as_ref().unwrap();
            assert_eq!(
                crate::sources::stock_symbol(&stock.symbol).as_deref(),
                Some(stock.symbol.as_str())
            );
            assert_eq!(stock.quotes.as_deref(), Some(STOCKS));
            assert!(stock.name.as_ref().is_some_and(|name| !name.is_empty()));
            assert_eq!(
                stock.url.as_deref(),
                Some(format!("https://example.com/stocks/{}", stock.symbol).as_str())
            );
            let logo = stock.logo.as_ref().unwrap();
            assert!(logo.url.starts_with("data:image/svg+xml,"));
            assert_eq!((logo.width, logo.height), (Some(LOGO), Some(LOGO)));
            // The text names it by its cashtag.
            let Some(FeedText::Plain(text)) = &post.body else {
                panic!("a stock post has plain text");
            };
            assert!(text.contains(&format!(" ${} ", stock.symbol)), "{text}");
            // And what it trades at can be asked.
            assert!(quote_at(&stock.symbol, now).is_some());
            symbols.insert(stock.symbol.clone());
        }
        assert_eq!(symbols.len(), ASSETS.len());

        let mut post = generate(1, now).1;
        post.stock = None;
        assert!(serde_json::to_value(&post).unwrap().get("stock").is_none());
    }

    #[test]
    fn a_made_up_asset_trades_through_its_day() {
        let at = |time: &str| time.parse::<DateTime<Utc>>().unwrap();
        let morning = quote_at("LMNA", at("2026-12-22T09:02:00Z")).unwrap();
        // A price every five minutes since midnight.
        assert_eq!(morning.points.len(), 9 * 12 + 1);
        assert_eq!(morning.price, morning.points.last().copied());
        assert_eq!(morning.currency.as_deref(), Some("USD"));
        let change = (morning.price.unwrap() / morning.points[0] - 1.0) * 100.0;
        assert!((morning.change_percent.unwrap() - change).abs() < 0.01);
        assert!(morning.points.iter().all(|price| *price > 0.0));
        assert_eq!(morning, morning.clone().shown());

        // The same for everyone who asks in those five minutes; longer later.
        assert_eq!(
            quote_at("LMNA", at("2026-12-22T09:04:59Z")).unwrap(),
            morning
        );
        let evening = quote_at("LMNA", at("2026-12-22T23:59:59Z")).unwrap();
        assert_eq!(evening.points.len(), 288);
        assert_eq!(evening.points[..morning.points.len()], morning.points);
        // The first hour shows a chart already; another day is another walk.
        let midnight = quote_at("LMNA", at("2026-12-23T00:00:00Z")).unwrap();
        assert_eq!(midnight.points.len(), MIN_PRICES);
        assert_ne!(midnight.points[..], evening.points[..MIN_PRICES]);

        // Assets differ, and a cheap one keeps its digits.
        assert_ne!(
            quote_at("ORBT", at("2026-12-22T09:02:00Z")).unwrap(),
            morning
        );
        let cheap = quote_at("MOSS", at("2026-12-22T09:02:00Z")).unwrap();
        assert!(cheap.price.unwrap() < 1.0);
        assert!(cheap.points.windows(2).any(|pair| pair[0] != pair[1]));
        for none in ["", "lmna", "SPCX", "../LMNA"] {
            assert_eq!(quote_at(none, at("2026-12-22T09:02:00Z")), None, "{none:?}");
        }
        // Over many days it goes both ways.
        let day = |n: i64| at("2026-01-01T12:00:00Z") + chrono::Duration::days(n);
        let ups = (0..60)
            .filter(|n| quote_at("QNTM", day(*n)).unwrap().change_percent.unwrap() > 0.0)
            .count();
        assert!((10..=50).contains(&ups), "{ups} of 60 days up");
    }

    #[test]
    fn engagement_raises_the_counts_of_recent_posts() {
        assert!(engage(&mut VecDeque::new()).unwrap().is_empty());

        let mut recent: VecDeque<(NewItem, DemoPost)> = (1..=6)
            .map(|n| {
                let (item, post, _) = generate_after(n, Utc::now(), None);
                (item, post)
            })
            .collect();
        for _ in 0..50 {
            let before: Vec<u32> = recent.iter().map(|(_, p)| p.metrics.likes).collect();
            let changed = engage(&mut recent).unwrap();
            assert!((1..=3).contains(&changed.len()));
            for ((item, post), likes) in recent.iter().zip(before) {
                let sent = changed.iter().find(|c| c.external_id == item.external_id);
                assert_eq!(sent.is_some(), post.metrics.likes > likes);
                if let Some(sent) = sent {
                    assert_eq!(sent.payload["metrics"]["likes"], post.metrics.likes);
                }
            }
        }
    }

    #[test]
    fn gaps_stay_in_range() {
        for _ in 0..200 {
            let ms = gap().as_millis() as u64;
            assert!(GAP_MS.contains(&ms));
        }
    }

    #[test]
    fn some_plain_posts_carry_a_broadcast_or_an_audio_room() {
        let now = Utc::now();
        let posts: Vec<DemoPost> = (0..4000).map(|n| generate(n, now).1).collect();
        let of_kind = |kind: FeedQuoteKind| -> Vec<&DemoPost> {
            let is = |post: &&DemoPost| post.quote.as_ref().is_some_and(|q| q.kind == Some(kind));
            posts.iter().filter(is).collect()
        };
        let broadcasts = of_kind(FeedQuoteKind::Broadcast);
        let spaces = of_kind(FeedQuoteKind::Space);
        let with = broadcasts.len() + spaces.len();
        assert!((100..500).contains(&with), "{with} of 4000 posts carry one");
        assert!(
            spaces.len() * 6 > with && spaces.len() * 2 < with,
            "{} of {with}",
            spaces.len()
        );

        let mut own = 0;
        let (mut live, mut scheduled) = (0, 0);
        for post in broadcasts.iter().chain(&spaces) {
            // Nothing else shows below the post's text.
            assert!(post.media.is_empty() && post.link_preview.is_none() && post.poll.is_none());
            let quote = post.quote.as_ref().unwrap();
            let by = quote.author.as_ref().unwrap().handle.as_deref().unwrap();
            own += usize::from(by == post.author.handle);
            assert!(BROADCASTS.contains(&quote.title.as_deref().unwrap()));
            assert!(
                quote
                    .url
                    .as_ref()
                    .unwrap()
                    .starts_with(&format!("https://example.com/@{by}/"))
            );
            let [media] = quote.media.as_slice() else {
                panic!("one video or cover, not {:?}", quote.media);
            };
            match media {
                FeedMedia::Image(cover) => {
                    scheduled += 1;
                    assert_eq!(quote.kind, Some(FeedQuoteKind::Broadcast));
                    assert!(cover.url.ends_with(".webp") && cover.width.is_some());
                    let text = quote.text.as_ref().unwrap().to_plain();
                    assert!(
                        text.starts_with("Scheduled for ") && text.ends_with(" UTC."),
                        "{text}"
                    );
                    assert_eq!(quote.published_at, None);
                }
                FeedMedia::Video(video) => {
                    assert!(quote.published_at.unwrap() < now);
                    assert!(quote.text.is_none());
                    // A file every browser plays.
                    assert!(video.url.ends_with(".mp4") && !video.stream);
                    assert!(video.views.is_some());
                    assert_eq!(video.audio, quote.kind == Some(FeedQuoteKind::Space));
                    assert_eq!(video.poster.is_none(), video.audio);
                    assert_eq!(video.width.is_none(), video.audio);
                    // Live, or as long as its clip.
                    assert_eq!(video.duration.is_none(), video.live);
                    live += usize::from(video.live);
                }
            }
        }
        assert!(
            own > with / 4 && own < with * 3 / 4,
            "{own} of {with} by the post's author"
        );
        assert!(live > with / 8, "{live} of {with} are live");
        assert!(scheduled > 0, "none of {with} is scheduled");
        // An audio room plays a clip that has a sound track.
        for index in SOUNDS {
            assert!(CLIPS[*index].4.contains("with a "), "{}", CLIPS[*index].4);
        }
    }
}
