//! Demo list source: made-up trends, for trying out the List widget. Its list
//! ranks topics, the demo authors (with their avatars) and the demo articles
//! (with generated cover pictures, and how long ago each was published) by how
//! much they are talked about, and reshuffles every few seconds as the numbers
//! move. Like the demo feed it
//! needs no configuration and is not shared: every List widget on it gets its
//! own trends.

use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, TimeDelta, Utc};

use super::{
    FeedContext, FeedSpan, FeedText, ListAvatar, ListImage, ListItem, Source, SourceMeta,
    SourceOutput,
    demo::{ARTICLES, AUTHORS, avatar, avatar_hue, hashtag_icon, picture_sized, profile_url},
};

pub struct DemoListSource;

/// How long the trends stay the same, in milliseconds.
const GAP_MS: std::ops::RangeInclusive<u64> = 3_000..=8_000;

/// Trending topics: what is trending and its category.
const TOPICS: &[(&str, &str)] = &[
    ("#RustLang", "Technology"),
    ("#Svelte", "Technology"),
    ("Lorem Ipsum Day", "Design"),
    ("#Postgres", "Databases"),
    ("Dark mode", "Design"),
    ("#WebSockets", "Technology"),
    ("Coffee ☕", "Food and drink"),
    ("Grid layouts", "Design"),
];

/// Side of the generated cover pictures, in pixels: they show as small squares.
const COVER_PX: u32 = 160;

/// How long before the list starts an article was published, in minutes: up
/// to three days.
const PUBLISHED_MINUTES_AGO: std::ops::RangeInclusive<i64> = 2..=3 * 24 * 60;

/// What a trend is about.
#[derive(Debug, Clone)]
enum Subject {
    /// An index into [`TOPICS`].
    Topic(usize),
    /// An index into [`AUTHORS`].
    Person(usize),
    /// An index into [`ARTICLES`], with its cover picture if it has one and
    /// when it was published.
    Article(usize, Option<String>, DateTime<Utc>),
}

/// One trend and how much it is talked about.
#[derive(Debug, Clone)]
struct Trend {
    subject: Subject,
    count: u32,
}

/// Every subject once, with a random count to start from. About one article in
/// six has no cover; each was published some time before `now`.
fn start(now: DateTime<Utc>) -> Vec<Trend> {
    let topics = (0..TOPICS.len()).map(Subject::Topic);
    let people = (0..AUTHORS.len()).map(Subject::Person);
    let articles = (0..ARTICLES.len()).map(|index| {
        let cover = (fastrand::u8(..6) != 0).then(|| picture_sized(COVER_PX, COVER_PX).url);
        let published = now - TimeDelta::minutes(fastrand::i64(PUBLISHED_MINUTES_AGO));
        Subject::Article(index, cover, published)
    });
    topics
        .chain(people)
        .chain(articles)
        .map(|subject| Trend {
            subject,
            count: fastrand::u32(200..20_000),
        })
        .collect()
}

/// Moves every count: most grow a little, some a lot, some fall back.
fn step(trends: &mut [Trend]) {
    for trend in trends {
        let percent = fastrand::i64(-12..=25);
        let next = i64::from(trend.count) * (100 + percent) / 100 + fastrand::i64(0..=80);
        trend.count = next.clamp(50, 5_000_000) as u32;
    }
}

/// `n` in a few characters: `950`, `12.4K`, `3.1M`.
fn compact(n: u32) -> String {
    let short = |value: f64, unit: &str| {
        let text = format!("{value:.1}");
        format!("{}{unit}", text.strip_suffix(".0").unwrap_or(&text))
    };
    match n {
        0..1_000 => n.to_string(),
        1_000..1_000_000 => short(f64::from(n) / 1_000.0, "K"),
        _ => short(f64::from(n) / 1_000_000.0, "M"),
    }
}

/// How long ago something was, in words: "1 minute ago", "5 hours ago", "2
/// days ago", in whole units, the largest there is one of.
fn ago(since: TimeDelta) -> String {
    let (n, unit) = match since.num_minutes() {
        ..60 => (since.num_minutes().max(1), "minute"),
        60..1440 => (since.num_hours(), "hour"),
        _ => (since.num_days(), "day"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

/// The (made-up) search page for `query`.
fn search_url(query: &str) -> String {
    let encoded: String = query
        .chars()
        .map(|c| match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' | '.' => c.to_string(),
            ' ' => "+".into(),
            c => c.to_string().bytes().map(|b| format!("%{b:02X}")).collect(),
        })
        .collect();
    format!("https://example.com/search?q={encoded}")
}

/// The host of `url`, without `www.`.
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split('/').next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
}

/// The trends as a list as of `now`, most talked about first.
fn list(trends: &[Trend], now: DateTime<Utc>) -> Vec<ListItem> {
    let mut ranked: Vec<&Trend> = trends.iter().collect();
    ranked.sort_by_key(|trend| std::cmp::Reverse(trend.count));
    ranked
        .into_iter()
        .enumerate()
        .map(|(index, trend)| {
            let rank = index + 1;
            let count = compact(trend.count);
            match &trend.subject {
                Subject::Topic(i) => {
                    let (topic, category) = TOPICS[*i];
                    let mut item = ListItem::new(format!("topic:{i}"))
                        .title(format!("{rank}. {topic}"))
                        .description(format!("{category} · {count} posts"))
                        .action("Search", search_url(topic));
                    item.title_icon = topic.strip_prefix('#').and_then(hashtag_icon);
                    item
                }
                Subject::Person(i) => {
                    let (name, handle) = AUTHORS[*i];
                    ListItem::new(format!("person:{handle}"))
                        .avatar(
                            ListAvatar::new(name)
                                .src(avatar(name, handle))
                                .hue(avatar_hue(handle)),
                        )
                        .title(format!("{rank}. {name}"))
                        .description(format!("@{handle} · {count} mentions"))
                        .action("Profile", profile_url(handle))
                }
                Subject::Article(i, cover, published) => {
                    let (site, url, title, _) = ARTICLES[*i];
                    let site = site.unwrap_or(host(url));
                    // Its age states when it was published.
                    let description = FeedText::rich([
                        FeedSpan::new(ago(now - *published)).time(*published),
                        FeedSpan::new(format!(" · {site} · {count} reads")),
                    ]);
                    let mut item = ListItem::new(format!("article:{i}"))
                        .title(format!("{rank}. {title}"))
                        .description(description)
                        .action("Read", url);
                    if let Some(cover) = cover {
                        item = item.image(ListImage::new(cover.clone()));
                    }
                    item
                }
            }
        })
        .collect()
}

#[async_trait]
impl Source for DemoListSource {
    fn meta(&self) -> SourceMeta {
        SourceMeta {
            id: "demo_list".into(),
            name: "Demo".into(),
            description: "Made-up trends that reshuffle every few seconds. No account needed."
                .into(),
            fields: vec![],
            output: SourceOutput::List,
        }
    }

    fn shared(&self) -> bool {
        false
    }

    async fn run(&self, ctx: FeedContext) -> anyhow::Result<()> {
        let mut trends = start(Utc::now());
        ctx.set_list(list(&trends, Utc::now())).await?;
        while ctx
            .sleep(Duration::from_millis(fastrand::u64(GAP_MS)))
            .await
        {
            step(&mut trends);
            ctx.set_list(list(&trends, Utc::now())).await?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{ListMedia, MAX_LIST_ITEMS};

    fn now() -> DateTime<Utc> {
        "2026-12-22T12:00:00Z".parse().unwrap()
    }

    #[test]
    fn lists_every_subject_ranked() {
        let mut trends = start(now());
        for _ in 0..20 {
            step(&mut trends);
        }
        let items = list(&trends, now());
        assert_eq!(items.len(), TOPICS.len() + AUTHORS.len() + ARTICLES.len());
        assert!(items.len() <= MAX_LIST_ITEMS);
        let mut ids: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), items.len(), "ids are unique");

        assert!(items[0].title.as_deref().unwrap().starts_with("1. "));

        for item in &items {
            assert!(item.title.is_some());
            assert_eq!(item.actions.len(), 1);
            assert!(item.actions[0].url.starts_with("https://"));
            match (item.id.split(':').next().unwrap(), &item.media) {
                ("person", Some(ListMedia::Avatar(avatar))) => {
                    assert!(
                        avatar
                            .src
                            .as_deref()
                            .unwrap()
                            .starts_with("data:image/svg+xml,")
                    );
                }
                ("article", None | Some(ListMedia::Image(_))) | ("topic", None) => {}
                other => panic!("unexpected media {other:?}"),
            }
            // An article says how long ago it was published, and states when.
            let stated = match &item.description {
                Some(FeedText::Rich(spans)) => spans[0].time,
                _ => None,
            };
            assert_eq!(stated.is_some(), item.id.starts_with("article:"));
            assert!(stated.is_none_or(|at| at < now() && now() - at <= TimeDelta::days(3)));
        }
    }

    #[test]
    fn ranks_by_count() {
        let trend = |subject, count| Trend { subject, count };
        let published = now() - TimeDelta::minutes(5 * 60 + 59);
        let items = list(
            &[
                trend(Subject::Topic(0), 10),
                trend(Subject::Person(0), 3_000),
                trend(Subject::Article(0, None, published), 200),
            ],
            now(),
        );
        let ids: Vec<&str> = items.iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, ["person:adabyte", "article:0", "topic:0"]);
        assert_eq!(items[0].title.as_deref(), Some("1. Ada Byte"));
        assert_eq!(items[0].description, Some("@adabyte · 3K mentions".into()));
        assert_eq!(items[2].description, Some("Technology · 10 posts".into()));
        // `#RustLang` has a picture.
        assert!(items[2].title_icon.is_some());

        let article = items[1].description.as_ref().unwrap();
        let FeedText::Rich(spans) = article else {
            panic!("expected spans, got {article:?}");
        };
        assert_eq!(spans[0], FeedSpan::new("5 hours ago").time(published));
        assert!(spans[1].text.starts_with(" · "));
        assert!(spans[1].text.ends_with(" · 200 reads"));
        assert_eq!(spans.len(), 2);
    }

    #[test]
    fn says_how_long_ago() {
        assert_eq!(ago(TimeDelta::seconds(5)), "1 minute ago");
        assert_eq!(ago(TimeDelta::seconds(119)), "1 minute ago");
        assert_eq!(ago(TimeDelta::minutes(59)), "59 minutes ago");
        assert_eq!(ago(TimeDelta::minutes(60)), "1 hour ago");
        assert_eq!(ago(TimeDelta::minutes(23 * 60 + 59)), "23 hours ago");
        assert_eq!(ago(TimeDelta::hours(24)), "1 day ago");
        assert_eq!(ago(TimeDelta::hours(71)), "2 days ago");
    }

    #[test]
    fn formats_counts_and_links() {
        assert_eq!(compact(950), "950");
        assert_eq!(compact(1_000), "1K");
        assert_eq!(compact(12_440), "12.4K");
        assert_eq!(compact(3_100_000), "3.1M");
        assert_eq!(
            search_url("Coffee ☕"),
            "https://example.com/search?q=Coffee+%E2%98%95"
        );
        assert_eq!(
            search_url("#RustLang"),
            "https://example.com/search?q=%23RustLang"
        );
        assert_eq!(host("https://www.example.com/a/b"), "example.com");
    }
}
