//! Hashflags: the small pictures X shows after some hashtags while a campaign
//! runs (a team's logo after `#GoVols`). X sends none with a post: its web
//! client reads one list of those that show now, and so does Overlord
//! ([`super::TwscrapeApi`], through `bridge.py`'s `hashflags`). A hashtag's
//! [`FeedIcon`] says when its campaign ends, so that a stored post shows it no
//! longer than X does.

use std::{collections::HashMap, sync::Arc};

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::Value;

use crate::sources::FeedIcon;

/// X's hashflags, by hashtag. Cheap to clone: every post read holds them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hashflags(Arc<HashMap<String, Hashflag>>);

#[derive(Debug, PartialEq)]
struct Hashflag {
    starts: DateTime<Utc>,
    ends: DateTime<Utc>,
    url: String,
}

/// A hashflag as X lists it.
#[derive(Deserialize)]
struct Entry {
    hashtag: String,
    starting_timestamp_ms: i64,
    ending_timestamp_ms: i64,
    asset_url: String,
}

/// A hashtag as X compares them: in any case.
fn key(tag: &str) -> String {
    tag.to_lowercase()
}

impl Hashflags {
    /// Reads X's list. An entry that cannot be read, or whose picture is at
    /// no `https` address, costs only itself.
    pub fn read(list: Vec<Value>) -> Self {
        let flags = list.into_iter().filter_map(|entry| {
            let entry: Entry = serde_json::from_value(entry).ok()?;
            let flag = Hashflag {
                starts: DateTime::from_timestamp_millis(entry.starting_timestamp_ms)?,
                ends: DateTime::from_timestamp_millis(entry.ending_timestamp_ms)?,
                url: entry.asset_url,
            };
            flag.url
                .starts_with("https://")
                .then(|| (key(&entry.hashtag), flag))
        });
        Self(Arc::new(flags.collect()))
    }

    /// The picture of the hashtag `tag` (without its `#`), while its campaign
    /// runs.
    pub fn icon(&self, tag: &str) -> Option<FeedIcon> {
        self.icon_at(tag, Utc::now())
    }

    fn icon_at(&self, tag: &str, now: DateTime<Utc>) -> Option<FeedIcon> {
        if self.0.is_empty() {
            return None;
        }
        let flag = self.0.get(&key(tag))?;
        (flag.starts <= now && now < flag.ends)
            .then(|| FeedIcon::new(flag.url.clone()).until(flag.ends))
    }

    /// The picture of `name` when it is a hashtag, as a trend's may be.
    pub fn named(&self, name: &str) -> Option<FeedIcon> {
        self.icon(name.trim().strip_prefix(['#', '＃'])?)
    }

    /// `tags`' hashflags, whose campaigns run for another day.
    #[cfg(test)]
    pub fn running(tags: &[&str]) -> Self {
        let now = Utc::now().timestamp_millis();
        let entry = |tag: &&str| {
            serde_json::json!({
                "hashtag": tag,
                "starting_timestamp_ms": now - 86_400_000,
                "ending_timestamp_ms": now + 86_400_000,
                "asset_url": format!("https://abs.twimg.com/hashflags/{tag}.png")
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
    fn a_name_has_one_only_as_a_hashtag() {
        let flags = Hashflags::running(&["GoVols"]);
        assert!(flags.named(" #govols ").is_some());
        assert!(flags.named("＃GoVols").is_some());
        assert_eq!(flags.named("GoVols"), None);
        assert_eq!(flags.named("#Vols"), None);
        assert_eq!(Hashflags::default().named("#GoVols"), None);
    }
}
