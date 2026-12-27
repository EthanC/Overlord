//! `x_trends`: what is trending on X, as a list. A list source: each poll
//! replaces the list whole, in X's order.
//!
//! It reads one of the tabs of X's Explore page, as the account sees them: For
//! you (tailored to the account), Trending (following its Explore settings:
//! its location, personalized or not), News, Sports or Entertainment; or the
//! top trends of a place (one of [`PLACES`]), which are tailored to nobody.
//!
//! X has two kinds of trend. Topics (a name, its category or place, how many
//! posts, related topics) link to a search. Stories (a headline, a picture and
//! "16 hours ago · News · 78K posts") link to the story's page. [`Trend`]
//! reads both, and a place's trends; [`list`] turns them into rows, whose
//! titles link there (and a topic's related topics to their searches). X
//! tells a story's age in words alone; its id tells when X made it
//! ([`story_time`]), which the age in the row states.

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use chrono::{DateTime, TimeDelta, Utc};
use reqwest::Url;
use serde::{Deserialize, Serialize};

use super::{
    RATE_LIMITED, TrendsOutcome, TrendsRequest, XApi,
    hashflags::Hashflags,
    image::original,
    pace::{AUTO, AUTO_HELP, Schedule},
    places::PLACES,
    tweet::{lenient, nullable},
};
use crate::sources::{
    ConfigField, FeedContext, FeedIcon, FeedSpan, FeedText, ListImage, ListItem, Source,
    SourceMeta, SourceOutput,
};

/// Related topics named in a ranked trend's description.
const MAX_GROUPED: usize = 3;

/// The `location` that follows the X account's Explore settings.
const ACCOUNT_LOCATION: &str = "account";

/// How long a list on auto waits between polls while X has told no rate
/// limit to pace it by.
const FALLBACK: Duration = Duration::from_secs(300);

/// What X's ids count from, in milliseconds since the Unix epoch
/// (4 November 2010): an id is the milliseconds since then, and 22 bits that
/// tell no time.
const ID_EPOCH_MS: i64 = 1_288_834_974_657;

/// How long ago X can have made a story it lists. An id that reads as older
/// is no id of that kind, and tells no time.
const STORY_MAX_AGE: TimeDelta = TimeDelta::days(365);

/// What sets the parts of a description apart ("16 hours ago · News · 78K
/// posts").
const SEPARATOR: &str = " · ";

/// Which of X's trend lists to read: the tabs of its Explore page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrendCategory {
    /// Topics and stories tailored to the account.
    ForYou,
    /// Ranked topics, as the account's Explore settings pick them (its
    /// location, personalized or not).
    Trending,
    /// Stories of the day.
    News,
    Sport,
    Entertainment,
}

pub struct XTrendsSource {
    api: Arc<dyn XApi>,
}

impl XTrendsSource {
    pub fn new(api: Arc<dyn XApi>) -> Self {
        Self { api }
    }
}

#[derive(Deserialize)]
struct Config {
    category: TrendCategory,
    /// [`ACCOUNT_LOCATION`], or a place's WOEID: its top trends instead of
    /// the Trending tab. Feeds made before there was a choice have none.
    #[serde(default = "account_location")]
    location: String,
    interval_seconds: u64,
}

fn account_location() -> String {
    ACCOUNT_LOCATION.to_owned()
}

impl Config {
    /// The request it makes, or why it cannot be made.
    fn request(&self) -> Result<TrendsRequest, String> {
        let place = match self.location.as_str() {
            ACCOUNT_LOCATION => None,
            woeid => Some(
                woeid
                    .parse::<u32>()
                    .ok()
                    .filter(|woeid| PLACES.iter().any(|(place, _)| place == woeid))
                    .ok_or("Location has an invalid value")?,
            ),
        };
        if place.is_some() && self.category != TrendCategory::Trending {
            return Err(
                "A location applies to Trending only: choose Trending, or For You as the \
                        location."
                    .into(),
            );
        }
        Ok(TrendsRequest {
            category: self.category,
            place,
        })
    }
}

/// A trend as X gives it (a `TimelineTrend`); every field defaults, and a part
/// that cannot be read is left out.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Trend {
    #[serde(deserialize_with = "nullable")]
    pub name: String,
    /// The place in the Trending tab, from 1; stories have none. X sends it as
    /// a string.
    #[serde(deserialize_with = "rank")]
    pub rank: Option<u32>,
    #[serde(deserialize_with = "lenient")]
    pub trend_url: Option<TrendUrl>,
    #[serde(deserialize_with = "lenient")]
    pub trend_metadata: Option<TrendMetadata>,
    #[serde(deserialize_with = "nullable")]
    pub grouped_trends: Vec<GroupedTrend>,
    #[serde(deserialize_with = "lenient")]
    pub social_context: Option<SocialContext>,
    #[serde(deserialize_with = "lenient")]
    pub thumbnail_image: Option<Thumbnail>,
    /// How many posts a place's trend has (`1.1/trends/place.json`), if X
    /// says.
    pub tweet_volume: Option<u64>,
    /// The hashflag of a trend that is a hashtag ([`Trend::attach_hashflags`]).
    #[serde(skip)]
    pub icon: Option<FeedIcon>,
}

/// Where a trend leads in X's app: `twitter://search/?query=...` or
/// `twitter://trending/<id>`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TrendUrl {
    #[serde(deserialize_with = "nullable")]
    pub url: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TrendMetadata {
    /// "Sports · Trending", "Trending in United States".
    pub domain_context: Option<String>,
    /// "43.3K posts".
    pub meta_description: Option<String>,
}

/// A topic trending with a ranked one.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct GroupedTrend {
    #[serde(deserialize_with = "nullable")]
    pub name: String,
    /// The hashflag of a topic that is a hashtag ([`Trend::attach_hashflags`]).
    #[serde(skip)]
    pub icon: Option<FeedIcon>,
}

/// A story's context line: "16 hours ago · News · 78K posts".
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SocialContext {
    pub text: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Thumbnail {
    pub original_img_url: Option<String>,
}

/// A rank as a number or a string of one; anything else is none.
fn rank<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<u32>, D::Error> {
    Ok(match serde_json::Value::deserialize(deserializer)? {
        serde_json::Value::Number(n) => n.as_u64().and_then(|n| u32::try_from(n).ok()),
        serde_json::Value::String(s) => s.trim().parse().ok(),
        _ => None,
    })
}

/// Where a trend leads.
#[derive(Debug, PartialEq)]
enum Target {
    /// X's search for the trend's name.
    Search(String),
    /// A story's page, by its id.
    Story(String),
}

impl Target {
    /// A story's page when X's app link `link` is one
    /// (`twitter://trending/<id>`), else the search for `name`.
    fn of(link: Option<&TrendUrl>, name: &str) -> Self {
        let url = link.and_then(|link| Url::parse(&link.url).ok());
        if let Some(url) = url.filter(|url| url.scheme() == "twitter")
            && url.host_str() == Some("trending")
        {
            let id = url.path().trim_matches('/');
            if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) {
                return Self::Story(id.to_owned());
            }
        }
        Self::Search(name.trim().to_owned())
    }

    /// The page on X.
    fn url(&self) -> String {
        match self {
            Self::Search(query) => search_url(query),
            Self::Story(id) => format!("https://x.com/i/trending/{id}"),
        }
    }

    /// When X made the story, as of `now`; a search was made at no time.
    fn made(&self, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        match self {
            Self::Search(_) => None,
            Self::Story(id) => story_time(id, now),
        }
    }
}

/// When X made the story with this id, which is all X tells of a story's time
/// but its age in words: the id starts with the milliseconds since
/// [`ID_EPOCH_MS`]. None for an id that reads as a time yet to come as of
/// `now`, or as one over [`STORY_MAX_AGE`] ago (a number counted up reads as
/// 2010).
///
/// It is an estimate of the moment X's words count from: of 14 stories
/// measured on 2026-12-22, each id's time was within the hour (or the day) of
/// the age X stated, its hours 0.2 to 0.6 more than the id's.
fn story_time(id: &str, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
    let since_epoch = i64::try_from(id.parse::<u64>().ok()? >> 22).ok()?;
    let made = DateTime::from_timestamp_millis(ID_EPOCH_MS.checked_add(since_epoch)?)?;
    (made <= now && now - made <= STORY_MAX_AGE).then_some(made)
}

/// A story's context line ("16 hours ago · News · 78K posts"). The age it
/// starts with states `made`, when X made the story; a line that starts with
/// anything else ("Trending now") states no time.
fn context(line: &str, made: Option<DateTime<Utc>>) -> FeedText {
    let age = line.split_once(SEPARATOR).map_or(line, |(age, _)| age);
    match made.filter(|_| age.ends_with(" ago")) {
        Some(made) => {
            let mut spans = vec![FeedSpan::new(age).time(made)];
            if age.len() < line.len() {
                spans.push(line[age.len()..].into());
            }
            FeedText::rich(spans)
        }
        None => line.into(),
    }
}

impl Trend {
    /// Gives the trend, and the topics trending with it, the hashflags of
    /// those that are hashtags.
    pub fn attach_hashflags(&mut self, hashflags: &Hashflags) {
        self.icon = hashflags.named(&self.name);
        for topic in &mut self.grouped_trends {
            topic.icon = hashflags.named(&topic.name);
        }
    }

    fn target(&self) -> Target {
        Target::of(self.trend_url.as_ref(), &self.name)
    }

    /// The row's text under the title: a ranked trend's category, count and
    /// related topics (each a link to its search), or a story's context line,
    /// whose age states `made`.
    fn description(&self, made: Option<DateTime<Utc>>) -> Option<FeedText> {
        let metadata = self.trend_metadata.as_ref();
        let mut parts: Vec<String> = [
            metadata.and_then(|m| m.domain_context.as_deref()),
            metadata.and_then(|m| m.meta_description.as_deref()),
        ]
        .into_iter()
        .flatten()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_owned)
        .collect();
        if parts.is_empty()
            && let Some(volume) = self.tweet_volume
        {
            parts.push(posts(volume));
        }

        let grouped: Vec<(&str, &GroupedTrend)> = self
            .grouped_trends
            .iter()
            .map(|trend| (trend.name.trim(), trend))
            .filter(|(name, _)| !name.is_empty())
            .take(MAX_GROUPED)
            .collect();
        if grouped.is_empty() {
            if parts.is_empty()
                && let Some(text) = self.social_context.as_ref().and_then(|c| c.text.as_deref())
                && !text.trim().is_empty()
            {
                return Some(context(text.trim(), made));
            }
            return (!parts.is_empty()).then(|| parts.join(SEPARATOR).into());
        }

        parts.push("Trending with ".to_owned());
        let mut spans = vec![FeedSpan::new(parts.join(SEPARATOR))];
        for (index, (name, topic)) in grouped.into_iter().enumerate() {
            if index > 0 {
                spans.push(", ".into());
            }
            let mut span = FeedSpan::new(name).link(search_url(name));
            span.icon = topic.icon.clone();
            spans.push(span);
        }
        Some(FeedText::rich(spans))
    }

    /// A story's picture, at its original size.
    fn thumbnail(&self) -> Option<String> {
        let src = self.thumbnail_image.as_ref()?.original_img_url.as_deref()?;
        let url = Url::parse(src.trim()).ok()?;
        matches!(url.scheme(), "http" | "https").then(|| original(url.as_str()))
    }
}

/// A post count as X writes it: "1,836 posts", "43.3K posts", "1.2M posts".
fn posts(n: u64) -> String {
    // In tenths of the unit, rounded down as X does, so 999,999 is not "1000K".
    let short = |tenths: u64, unit: &str| match (tenths / 10, tenths % 10) {
        (whole, tenth) if whole >= 100 || tenth == 0 => format!("{whole}{unit}"),
        (whole, tenth) => format!("{whole}.{tenth}{unit}"),
    };
    let count = match n {
        0..1_000 => n.to_string(),
        1_000..10_000 => format!("{},{:03}", n / 1_000, n % 1_000),
        10_000..1_000_000 => short(n / 100, "K"),
        _ => short(n / 100_000, "M"),
    };
    format!("{count} {}", if n == 1 { "post" } else { "posts" })
}

/// X's search for `query`.
fn search_url(query: &str) -> String {
    Url::parse_with_params("https://x.com/search", [("q", query)])
        .expect("a valid base")
        .into()
}

/// A place's trends ranked in the order X gives them, which is their rank.
fn ranked_in_order(trends: &mut [Trend]) {
    for (index, trend) in trends.iter_mut().enumerate() {
        trend.rank = trend.rank.or(u32::try_from(index + 1).ok());
    }
}

/// The trends as list rows, in X's order, as of `now`. Ranked trends are
/// numbered.
fn list(trends: &[Trend], now: DateTime<Utc>) -> Vec<ListItem> {
    let mut ranked: Vec<&Trend> = trends
        .iter()
        .filter(|trend| !trend.name.trim().is_empty())
        .collect();
    // Trends without a rank keep their place after the ranked ones.
    ranked.sort_by_key(|trend| trend.rank.unwrap_or(u32::MAX));
    ranked
        .into_iter()
        .map(|trend| {
            let name = trend.name.trim();
            let target = trend.target();
            let id = match &target {
                Target::Story(id) => format!("story:{id}"),
                Target::Search(_) => format!("trend:{name}"),
            };
            let mut item = ListItem::new(id)
                .title(match trend.rank {
                    Some(rank) => format!("{rank}. {name}"),
                    None => name.to_owned(),
                })
                .url(target.url());
            item.title_icon = trend.icon.clone();
            if let Some(description) = trend.description(target.made(now)) {
                item = item.description(description);
            }
            if let Some(src) = trend.thumbnail() {
                item = item.image(ListImage::new(src));
            }
            item
        })
        .collect()
}

#[async_trait]
impl Source for XTrendsSource {
    fn meta(&self) -> SourceMeta {
        SourceMeta {
            id: "x_trends".into(),
            name: "X Trending".into(),
            description: "What is trending on X: tailored to the X account, for a place, or its \
                          stories of the day."
                .into(),
            fields: vec![
                ConfigField::select(
                    "category",
                    "Category",
                    &[
                        ("for_you", "For you"),
                        ("trending", "Trending"),
                        ("news", "News"),
                        ("sport", "Sports"),
                        ("entertainment", "Entertainment"),
                    ],
                )
                .default("trending")
                .help(
                    "For you is tailored to the X account. Trending follows its Explore \
                     settings on X (location, personalized trends). News, Sports and \
                     Entertainment are X's stories of the day.",
                ),
                {
                    let places: Vec<(String, &str)> = PLACES
                        .iter()
                        .map(|(woeid, label)| (woeid.to_string(), *label))
                        .collect();
                    let mut options = vec![(ACCOUNT_LOCATION, "For You")];
                    options.extend(places.iter().map(|(woeid, label)| (woeid.as_str(), *label)));
                    ConfigField::select("location", "Location", &options)
                        .default(ACCOUNT_LOCATION)
                        .help(
                            "Trending only: another place's top trends, not tailored to the \
                             account.",
                        )
                },
                // Auto, as a timeline's (`timeline::interval_field`).
                ConfigField::integer("interval_seconds", "Refresh (seconds)", 60, 3600)
                    .default(AUTO)
                    .zero("Auto")
                    .slider()
                    .step(60.0)
                    .help(AUTO_HELP),
            ],
            output: SourceOutput::List,
        }
    }

    fn validate(&self, config: &serde_json::Value) -> Result<(), String> {
        Config::deserialize(config)
            .map_err(|e| e.to_string())?
            .request()
            .map(drop)
    }

    async fn run(&self, ctx: FeedContext) -> anyhow::Result<()> {
        let config: Config = ctx.config_as()?;
        let request = config.request().map_err(anyhow::Error::msg)?;
        let (pacer, queue) = (self.api.pacer(), request.queue());
        let mut schedule = Schedule::new(&ctx, config.interval_seconds, pacer, queue, FALLBACK);
        while schedule.tick(&ctx).await {
            match self.api.trends(&request).await? {
                TrendsOutcome::Trends(mut trends) => {
                    if request.place.is_some() {
                        ranked_in_order(&mut trends);
                    }
                    ctx.set_list(list(&trends, Utc::now())).await?;
                }
                // Not a failure of the task: the list stays, and it keeps polling.
                TrendsOutcome::RateLimited { retry_after } => {
                    ctx.stall(RATE_LIMITED, retry_after);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::sources::ListMedia;

    /// A moment, from RFC 3339.
    fn at(time: &str) -> DateTime<Utc> {
        time.parse().unwrap()
    }

    /// Half a day after the newer of the fixtures' stories was made.
    fn now() -> DateTime<Utc> {
        at("2026-12-14T04:30:00Z")
    }

    fn trends(fixture: &str) -> Vec<Trend> {
        match super::super::read_trends_reply(fixture).unwrap().0 {
            TrendsOutcome::Trends(trends) => trends,
            other => panic!("expected trends, got {other:?}"),
        }
    }

    #[test]
    fn ranked_trends_link_to_a_search() {
        let items = list(&trends(include_str!("fixtures/trends.json")), now());
        let rows: Vec<(&str, &str, Option<String>, &str)> = items
            .iter()
            .map(|item| {
                (
                    item.id.as_str(),
                    item.title.as_deref().unwrap(),
                    item.description.as_ref().map(FeedText::to_plain),
                    item.url.as_deref().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                (
                    "trend:Packers",
                    "1. Packers",
                    Some(
                        "Sports · Trending · 43.3K posts · Trending with Matthew Golden, #GoPackGo"
                            .into()
                    ),
                    "https://x.com/search?q=Packers",
                ),
                (
                    "trend:Bills",
                    "2. Bills",
                    Some(
                        "Sports · Trending · 84.7K posts · Trending with Josh Allen, James Cook, \
                         DJ Moore"
                            .into()
                    ),
                    "https://x.com/search?q=Bills",
                ),
                (
                    "trend:#TheGildedAge",
                    "8. #TheGildedAge",
                    Some(
                        "The Gilded Age · Trending · 4,354 posts · Trending with Marian, \
                         #DaGild, Agnes"
                            .into()
                    ),
                    "https://x.com/search?q=%23TheGildedAge",
                ),
                (
                    "trend:Shavers",
                    "25. Shavers",
                    Some("Sports · Trending".into()),
                    "https://x.com/search?q=Shavers",
                ),
            ]
        );
        assert!(items.iter().all(|item| item.media.is_none()));
        assert!(items.iter().all(|item| item.actions.is_empty()));

        // Each related topic links to its own search.
        assert_eq!(
            items[0].description,
            Some(FeedText::rich([
                FeedSpan::new("Sports · Trending · 43.3K posts · Trending with "),
                FeedSpan::new("Matthew Golden").link("https://x.com/search?q=Matthew+Golden"),
                ", ".into(),
                FeedSpan::new("#GoPackGo").link("https://x.com/search?q=%23GoPackGo"),
            ]))
        );
        // Without one it is plain text.
        assert_eq!(items[3].description, Some("Sports · Trending".into()));
    }

    #[test]
    fn hashtags_have_their_hashflags() {
        let mut trend: Trend = serde_json::from_value(json!({
            "name": "#GoVols",
            "rank": 1,
            "grouped_trends": [{"name": "#GoPackGo"}, {"name": "GoVols"}, {"name": "#govols"}]
        }))
        .unwrap();
        trend.attach_hashflags(&Hashflags::running(&["GoVols"]));
        let items = list(&[trend], now());
        assert_eq!(items[0].title.as_deref(), Some("1. #GoVols"));
        assert!(items[0].title_icon.is_some());
        let Some(FeedText::Rich(spans)) = &items[0].description else {
            panic!("expected spans");
        };
        let with: Vec<&str> = spans
            .iter()
            .filter(|span| span.icon.is_some())
            .map(|span| span.text.as_str())
            .collect();
        assert_eq!(with, ["#govols"]);
    }

    #[test]
    fn stories_link_to_their_page_with_a_picture() {
        let items = list(&trends(include_str!("fixtures/stories.json")), now());
        assert_eq!(items.len(), 2);
        let story = &items[0];
        assert_eq!(story.id, "story:2132090882451247331");
        assert_eq!(
            story.title.as_deref(),
            Some(
                "Pardoned Jan. 6 Activist Jake Lang Detained After Truck Hits Police Officer in \
                 Milwaukee"
            )
        );
        // Its age states when X made it, which its id tells.
        assert_eq!(
            story.description,
            Some(FeedText::rich([
                FeedSpan::new("16 hours ago").time(at("2026-12-13T12:30:53.366Z")),
                " · News · 78K posts".into(),
            ]))
        );
        assert_eq!(
            items[1].description,
            Some(FeedText::rich([
                FeedSpan::new("1 day ago").time(at("2026-12-13T00:10:44.534Z")),
                " · News · 16K posts".into(),
            ]))
        );
        assert_eq!(
            story.url.as_deref(),
            Some("https://x.com/i/trending/2132090882451247331")
        );
        assert!(story.actions.is_empty());
        assert_eq!(
            story.media,
            Some(ListMedia::Image(ListImage::new(
                "https://pbs.twimg.com/media/HZZz72RWwAALT7V.jpg?name=orig"
            )))
        );
    }

    #[test]
    fn a_story_id_tells_when_x_made_it() {
        let made = at("2026-12-13T12:30:53.366Z");
        assert_eq!(story_time("2132090882451247331", now()), Some(made));
        // As of the moment it was made, and a year on.
        assert_eq!(story_time("2132090882451247331", made), Some(made));
        assert_eq!(
            story_time("2132090882451247331", made + STORY_MAX_AGE),
            Some(made)
        );

        // Not yet made, or too long ago for a story X lists.
        let before = made - TimeDelta::milliseconds(1);
        assert_eq!(story_time("2132090882451247331", before), None);
        let late = made + STORY_MAX_AGE + TimeDelta::milliseconds(1);
        assert_eq!(story_time("2132090882451247331", late), None);
        // A number counted up reads as 2010; others are no id at all.
        assert_eq!(story_time("120170", now()), None);
        assert_eq!(story_time("0", now()), None);
        assert_eq!(story_time("18446744073709551615", now()), None);
        assert_eq!(story_time("99999999999999999999", now()), None);
        assert_eq!(story_time("", now()), None);
        assert_eq!(story_time("-5", now()), None);
    }

    #[test]
    fn only_an_age_states_when_a_story_was_made() {
        let made = at("2026-12-13T12:30:53.366Z");
        let story = |text: &str| Trend {
            name: "A story".into(),
            trend_url: Some(TrendUrl {
                url: "twitter://trending/2132090882451247331".into(),
            }),
            social_context: Some(SocialContext {
                text: Some(text.into()),
            }),
            ..Trend::default()
        };
        let description = |trend: Trend, now| list(&[trend], now).remove(0).description;

        // The age alone, and with the rest of the line.
        assert_eq!(
            description(story("16 hours ago"), now()),
            Some(FeedText::rich([FeedSpan::new("16 hours ago").time(made)]))
        );
        assert_eq!(
            description(story("  2 days ago · Sports "), now()),
            Some(FeedText::rich([
                FeedSpan::new("2 days ago").time(made),
                " · Sports".into(),
            ]))
        );
        // A line that starts with no age is as X wrote it.
        for line in [
            "Trending now · News · 224 posts",
            "News · 2 hours ago",
            "LIVE",
        ] {
            assert_eq!(description(story(line), now()), Some(line.into()));
        }
        // And so is an age whose id tells no time.
        let unread = made - TimeDelta::hours(1);
        assert_eq!(
            description(story("16 hours ago · News"), unread),
            Some("16 hours ago · News".into())
        );
        // A topic's age is no story's: there is no id to read.
        let topic = Trend {
            trend_url: None,
            ..story("3 hours ago · Trending")
        };
        assert_eq!(
            description(topic, now()),
            Some("3 hours ago · Trending".into())
        );
    }

    #[test]
    fn reads_odd_trends_leniently() {
        let trend: Trend = serde_json::from_value(json!({
            "name": "  Rust & Go  ",
            "rank": 3,
            "trend_url": "nonsense",
            "trend_metadata": null,
            "grouped_trends": null,
            "thumbnail_image": { "original_img_url": "javascript:alert(1)" }
        }))
        .unwrap();
        let items = list(
            &[
                trend,
                Trend {
                    name: " ".into(),
                    ..Trend::default()
                },
                Trend {
                    name: "Unranked".into(),
                    rank: None,
                    ..Trend::default()
                },
            ],
            now(),
        );
        assert_eq!(items.len(), 2, "a trend without a name is dropped");
        assert_eq!(items[0].id, "trend:Rust & Go");
        assert_eq!(items[0].title.as_deref(), Some("3. Rust & Go"));
        assert_eq!(items[0].description, None);
        assert_eq!(items[0].media, None);
        assert_eq!(
            items[0].url.as_deref(),
            Some("https://x.com/search?q=Rust+%26+Go")
        );
        assert_eq!(items[1].title.as_deref(), Some("Unranked"));

        let rank = |value| {
            serde_json::from_value::<Trend>(json!({ "rank": value }))
                .unwrap()
                .rank
        };
        assert_eq!(rank(json!("12")), Some(12));
        assert_eq!(rank(json!(-1)), None);
        assert_eq!(rank(json!("first")), None);
    }

    #[test]
    fn requests_serialize_as_the_bridge_reads_them() {
        let request = TrendsRequest {
            category: TrendCategory::ForYou,
            place: None,
        };
        assert_eq!(
            serde_json::to_value(&request).unwrap(),
            json!({ "category": "for_you", "place": null })
        );
    }

    #[test]
    fn a_location_is_a_known_place_for_trending() {
        let request = |category: &str, location: &str| {
            Config::deserialize(json!({
                "category": category, "location": location, "interval_seconds": 300
            }))
            .unwrap()
            .request()
        };
        assert_eq!(
            request("trending", "44418"),
            Ok(TrendsRequest {
                category: TrendCategory::Trending,
                place: Some(44418)
            })
        );
        assert_eq!(
            request("for_you", "account"),
            Ok(TrendsRequest {
                category: TrendCategory::ForYou,
                place: None
            })
        );
        assert!(request("news", "44418").is_err());
        assert!(request("trending", "12345").is_err(), "not a place X has");
        assert!(request("trending", "London").is_err());
        // A config saved before there was a location.
        let config = Config::deserialize(json!({ "category": "news", "interval_seconds": 300 }));
        assert_eq!(config.unwrap().location, ACCOUNT_LOCATION);

        assert_eq!(PLACES[0], (1, "Worldwide"));
        let mut woeids: Vec<u32> = PLACES.iter().map(|(woeid, _)| *woeid).collect();
        woeids.sort_unstable();
        woeids.dedup();
        assert_eq!(woeids.len(), PLACES.len(), "each place once");
    }

    #[test]
    fn place_trends_are_ranked_in_order_with_their_post_counts() {
        let mut trends: Vec<Trend> = serde_json::from_value(json!([
            { "name": "#CRYMUN", "url": "http://twitter.com/search?q=%23CRYMUN",
              "promoted_content": null, "query": "%23CRYMUN", "tweet_volume": 11040 },
            { "name": "Lee Majors", "query": "%22Lee+Majors%22", "tweet_volume": null },
            { "name": "Palace", "tweet_volume": 1836 }
        ]))
        .unwrap();
        ranked_in_order(&mut trends);
        let items = list(&trends, now());
        let rows: Vec<(&str, Option<String>, &str)> = items
            .iter()
            .map(|item| {
                (
                    item.title.as_deref().unwrap(),
                    item.description.as_ref().map(FeedText::to_plain),
                    item.url.as_deref().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            rows,
            [
                (
                    "1. #CRYMUN",
                    Some("11K posts".into()),
                    "https://x.com/search?q=%23CRYMUN"
                ),
                ("2. Lee Majors", None, "https://x.com/search?q=Lee+Majors"),
                (
                    "3. Palace",
                    Some("1,836 posts".into()),
                    "https://x.com/search?q=Palace"
                ),
            ]
        );
    }

    #[test]
    fn post_counts_read_as_x_writes_them() {
        assert_eq!(posts(1), "1 post");
        assert_eq!(posts(950), "950 posts");
        assert_eq!(posts(1_836), "1,836 posts");
        assert_eq!(posts(43_349), "43.3K posts");
        assert_eq!(posts(137_000), "137K posts");
        assert_eq!(posts(999_999), "999K posts");
        assert_eq!(posts(1_250_000), "1.2M posts");
    }
}
