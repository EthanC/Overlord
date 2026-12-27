//! Hashflags: the small pictures X shows after some hashtags while a campaign
//! runs (a team's logo after `#GoVols`). X sends none with a post: its web
//! client reads one list of those that show now, and so does Overlord
//! ([`super::TwscrapeApi`], through `bridge.py`'s `hashflags`). A hashtag's
//! [`FeedIcon`] says when its campaign ends, so that a stored post shows it no
//! longer than X does.
//!
//! Some campaigns also replace the animation X plays on a like, on every post
//! whose text has the campaign's word or phrase. The same list names it, and a
//! post's [`FeedAnimation`] has the same end.

use std::{collections::HashMap, sync::Arc};

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::Value;

use crate::sources::{FeedAnimation, FeedIcon};

/// X's hashflags, by hashtag. Cheap to clone: every post read holds them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hashflags(Arc<Campaigns>);

#[derive(Debug, Default, PartialEq)]
struct Campaigns {
    /// The pictures, by hashtag.
    icons: HashMap<String, Hashflag>,
    /// The like animations, the one X prefers first.
    likes: Vec<LikeAnimation>,
}

/// While a campaign runs.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Run {
    starts: DateTime<Utc>,
    ends: DateTime<Utc>,
}

impl Run {
    fn at(self, now: DateTime<Utc>) -> bool {
        self.starts <= now && now < self.ends
    }
}

#[derive(Debug, PartialEq)]
struct Hashflag {
    run: Run,
    url: String,
}

#[derive(Debug, PartialEq)]
struct LikeAnimation {
    /// The campaign's word or phrase, in lowercase.
    keyword: String,
    run: Run,
    url: String,
}

/// A hashflag as X lists it.
#[derive(Deserialize)]
struct Entry {
    hashtag: String,
    starting_timestamp_ms: i64,
    ending_timestamp_ms: i64,
    /// Absent from a campaign that has only an animation.
    asset_url: Option<String>,
    #[serde(default)]
    animations: Vec<Value>,
}

/// An animation of a campaign as X lists it.
#[derive(Deserialize)]
struct Animation {
    asset_url: String,
    /// What it plays on: `Like` is the only one seen.
    context: String,
    /// The lowest wins, and any wins over none.
    priority: Option<f64>,
}

/// Whether `url` is one a payload may hold.
fn is_https(url: &str) -> bool {
    url.starts_with("https://")
}

/// A hashtag as X compares them: in any case.
fn key(tag: &str) -> String {
    tag.to_lowercase()
}

impl Hashflags {
    /// Reads X's list. An entry that cannot be read costs only itself, and a
    /// picture or an animation at no `https` address only that.
    pub fn read(list: Vec<Value>) -> Self {
        let mut icons = HashMap::new();
        let mut likes = Vec::new();
        for entry in list {
            let Ok(entry) = serde_json::from_value::<Entry>(entry) else {
                continue;
            };
            let (Some(starts), Some(ends)) = (
                DateTime::from_timestamp_millis(entry.starting_timestamp_ms),
                DateTime::from_timestamp_millis(entry.ending_timestamp_ms),
            ) else {
                continue;
            };
            let run = Run { starts, ends };
            let keyword = key(&entry.hashtag);
            // Every text contains an empty one.
            if keyword.trim().is_empty() {
                continue;
            }
            for animation in entry.animations {
                let Ok(animation) = serde_json::from_value::<Animation>(animation) else {
                    continue;
                };
                if animation.context == "Like" && is_https(&animation.asset_url) {
                    let like = LikeAnimation {
                        keyword: keyword.clone(),
                        run,
                        url: animation.asset_url,
                    };
                    likes.push((animation.priority.unwrap_or(f64::INFINITY), like));
                }
            }
            if let Some(url) = entry.asset_url.filter(|url| is_https(url)) {
                icons.insert(keyword, Hashflag { run, url });
            }
        }
        // Stable: of two alike, X takes the one it lists first.
        likes.sort_by(|(a, _), (b, _)| a.total_cmp(b));
        let likes = likes.into_iter().map(|(_, like)| like).collect();
        Self(Arc::new(Campaigns { icons, likes }))
    }

    /// The picture of the hashtag `tag` (without its `#`), while its campaign
    /// runs.
    pub fn icon(&self, tag: &str) -> Option<FeedIcon> {
        self.icon_at(tag, Utc::now())
    }

    fn icon_at(&self, tag: &str, now: DateTime<Utc>) -> Option<FeedIcon> {
        if self.0.icons.is_empty() {
            return None;
        }
        let flag = self.0.icons.get(&key(tag))?;
        flag.run
            .at(now)
            .then(|| FeedIcon::new(flag.url.clone()).until(flag.run.ends))
    }

    /// What the likes of a post with `text` play, while a campaign whose word
    /// or phrase is in it runs. Found as X's own client finds it: anywhere in
    /// the text and in any case, so inside a longer word too, with a `#` or
    /// without.
    pub fn like_animation(&self, text: &str) -> Option<FeedAnimation> {
        self.like_animation_at(text, Utc::now())
    }

    fn like_animation_at(&self, text: &str, now: DateTime<Utc>) -> Option<FeedAnimation> {
        if self.0.likes.is_empty() {
            return None;
        }
        let text = text.to_lowercase();
        let mut likes = self.0.likes.iter();
        let like = likes.find(|like| like.run.at(now) && text.contains(&like.keyword))?;
        Some(FeedAnimation::new(like.url.clone()).until(like.run.ends))
    }

    /// The picture of `name` when it is a hashtag, as a trend's may be.
    pub fn named(&self, name: &str) -> Option<FeedIcon> {
        self.icon(name.trim().strip_prefix(['#', '＃'])?)
    }

    /// `tags`' hashflags and like animations, whose campaigns run for another
    /// day.
    #[cfg(test)]
    pub fn running(tags: &[&str]) -> Self {
        let now = Utc::now().timestamp_millis();
        let entry = |tag: &&str| {
            serde_json::json!({
                "hashtag": tag,
                "starting_timestamp_ms": now - 86_400_000,
                "ending_timestamp_ms": now + 86_400_000,
                "asset_url": format!("https://abs.twimg.com/hashflags/{tag}.png"),
                "animations": [{
                    "asset_url": format!("https://abs.twimg.com/hashflags/{tag}.json"),
                    "context": "Like",
                    "priority": 1
                }]
            })
        };
        Self::read(tags.iter().map(entry).collect())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn at(ms: i64) -> DateTime<Utc> {
        DateTime::from_timestamp_millis(ms).unwrap()
    }

    #[test]
    fn a_hashtag_has_its_picture_while_its_campaign_runs() {
        let entry = |tag: &str, url: &str| {
            json!({
                "hashtag": tag,
                "starting_timestamp_ms": 1000,
                "ending_timestamp_ms": 2000,
                "asset_url": url,
                "is_hashfetti_enabled": false
            })
        };
        let flags = Hashflags::read(vec![
            entry("GoVols", "https://abs.twimg.com/a.png"),
            entry("嵐という時間", "https://abs.twimg.com/b.png"),
            entry("Été", "https://abs.twimg.com/c.png"),
            // Costs only itself.
            entry("Odd", "javascript:alert(1)"),
            json!("nonsense"),
            json!({"hashtag": "Bare"}),
        ]);
        let icon = |tag: &str, ms: i64| flags.icon_at(tag, at(ms));
        let govols = Some(FeedIcon::new("https://abs.twimg.com/a.png").until(at(2000)));
        for tag in ["GoVols", "govols", "GOVOLS"] {
            assert_eq!(icon(tag, 1500), govols, "{tag}");
        }
        assert!(icon("嵐という時間", 1500).is_some());
        assert!(icon("éTÉ", 1500).is_some());
        for none in ["Odd", "Bare", "GoVol", "GoVols2", ""] {
            assert_eq!(icon(none, 1500), None, "{none}");
        }
        // From its start until its end.
        assert_eq!(icon("GoVols", 999), None);
        assert_eq!(icon("GoVols", 1000), govols);
        assert_eq!(icon("GoVols", 1999), govols);
        assert_eq!(icon("GoVols", 2000), None);
    }

    #[test]
    fn a_text_with_a_campaigns_phrase_has_its_like_animation() {
        let entry = |tag: &str, ends: i64, animations: Value| {
            json!({
                "hashtag": tag,
                "starting_timestamp_ms": 1000,
                "ending_timestamp_ms": ends,
                "animations": animations
            })
        };
        let like = |name: &str, priority: Option<u32>| {
            json!({
                "asset_url": format!("https://abs.twimg.com/{name}.json"),
                "context": "Like",
                "priority": priority
            })
        };
        let flags = Hashflags::read(vec![
            entry("Touchdown", 2000, json!([like("touchdown", Some(2))])),
            entry("Field Goal", 3000, json!([like("goal", Some(1))])),
            entry("Kickoff", 2000, json!([like("kickoff", Some(2))])),
            entry("Last", 2000, json!([like("last", None)])),
            // Each costs only itself.
            entry(" ", 2000, json!([like("blank", Some(0))])),
            entry(
                "Odd",
                2000,
                json!([
                    "nonsense",
                    { "asset_url": "http://abs.twimg.com/a.json", "context": "Like" },
                    { "asset_url": "https://abs.twimg.com/a.json", "context": "Repost" }
                ]),
            ),
        ]);
        let url = |text: &str, ms: i64| {
            let found = flags.like_animation_at(text, at(ms))?;
            let name = found.url.strip_prefix("https://abs.twimg.com/")?;
            Some(name.strip_suffix(".json")?.to_owned())
        };
        let found = |text: &str| url(text, 1500);
        // In any case, with a `#` or without, and inside a longer word.
        for text in ["TOUCHDOWN!", "a #touchdown", "three touchdowns"] {
            assert_eq!(found(text).as_deref(), Some("touchdown"), "{text}");
        }
        // A phrase as it is written, and not run together.
        assert_eq!(found("What a FIELD goal").as_deref(), Some("goal"));
        for text in ["#FieldGoal", "field  goal", "odd", "a post", ""] {
            assert_eq!(found(text), None, "{text}");
        }
        // The lowest priority wins, wherever it stands; of two alike, the first listed.
        assert_eq!(found("touchdown, field goal").as_deref(), Some("goal"));
        assert_eq!(found("kickoff, touchdown").as_deref(), Some("touchdown"));
        assert_eq!(found("last kickoff").as_deref(), Some("kickoff"));
        assert_eq!(found("the last").as_deref(), Some("last"));
        // While its campaign runs, whose end goes with it.
        assert_eq!(url("touchdown", 999), None);
        assert_eq!(url("touchdown", 2000), None);
        assert_eq!(url("touchdown, field goal", 2500).as_deref(), Some("goal"));
        let goal = flags.like_animation_at("field goal", at(1500)).unwrap();
        assert_eq!(goal.until, Some(at(3000)));
        // None of them has a picture.
        assert_eq!(flags.icon_at("Touchdown", at(1500)), None);
        assert_eq!(Hashflags::default().like_animation("touchdown"), None);
    }

    #[test]
    fn a_name_has_one_only_as_a_hashtag() {
        let flags = Hashflags::running(&["GoVols"]);
        assert!(flags.named(" #govols ").is_some());
        assert!(flags.named("＃GoVols").is_some());
        assert_eq!(flags.named("GoVols"), None);
        assert_eq!(flags.named("#Vols"), None);
        assert_eq!(Hashflags::default().named("#GoVols"), None);
    }
}
