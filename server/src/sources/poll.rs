//! Poll results: the options of a poll in a post and how many votes each got.
//! A source that knows a post's poll puts it in its payload as
//! `poll: Option<FeedPoll>`; the web app shows it inside the item, below its
//! text and gallery, as a bar chart (`web/src/lib/sources/kit/PollResults.svelte`).
//! It shows results only: nobody votes from Overlord. `GenericItem` does so
//! for any payload with such a `poll` field.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::FeedImage;

/// Most options the web app shows; it drops the rest. Keep in step with
/// `MAX_POLL_OPTIONS` in `web/src/lib/sources/kit/poll.ts`.
pub const MAX_POLL_OPTIONS: usize = 10;

/// Longest option label the web app shows, in characters; it cuts longer ones
/// short. Keep in step with `MAX_POLL_LABEL` in `web/src/lib/sources/kit/poll.ts`.
pub const MAX_POLL_LABEL: usize = 100;

/// A poll's results. Its text is plain text, never HTML. A poll without an
/// option is not shown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedPoll {
    /// The choices, in the poll's order; each is a bar.
    pub options: Vec<FeedPollOption>,
    /// How many people voted. Each option's share is of this number, so in a
    /// poll that allows several choices the shares may add up to more than
    /// 100%. Without it (or when it is below an option's votes) the shares are
    /// of the options' votes added up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub total_votes: Option<u32>,
    /// When voting closes (or closed), shown as "Ends in 3 hours" or "Ended 2
    /// days ago".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ends_at: Option<DateTime<Utc>>,
}

/// One choice of a poll. An option with neither label nor emoji shows as
/// "Option N".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedPollOption {
    /// The choice's text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<String>,
    /// An emoji shown before the label (or alone, without one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub emoji: Option<String>,
    /// How many votes it got; without it, the option has no bar or share.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub votes: Option<u32>,
    /// A picture of the choice, shown as a thumbnail before its bar; a click
    /// opens it in the media viewer, with the other options' pictures.
    /// Without an `alt`, the viewer describes it by the option's label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub image: Option<FeedImage>,
}

impl FeedPoll {
    pub fn new(options: impl IntoIterator<Item = FeedPollOption>) -> Self {
        Self {
            options: options.into_iter().collect(),
            total_votes: None,
            ends_at: None,
        }
    }

    pub fn total_votes(mut self, total: u32) -> Self {
        self.total_votes = Some(total);
        self
    }

    pub fn ends_at(mut self, at: DateTime<Utc>) -> Self {
        self.ends_at = Some(at);
        self
    }
}

impl FeedPollOption {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn emoji(mut self, emoji: impl Into<String>) -> Self {
        self.emoji = Some(emoji.into());
        self
    }

    pub fn votes(mut self, votes: u32) -> Self {
        self.votes = Some(votes);
        self
    }

    pub fn image(mut self, image: FeedImage) -> Self {
        self.image = Some(image);
        self
    }
}

impl From<&str> for FeedPollOption {
    fn from(label: &str) -> Self {
        Self::new().label(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;

    #[test]
    fn serializes_only_what_is_set() {
        let poll = FeedPoll::new(["Tabs".into(), FeedPollOption::new().emoji("🚀")]);
        assert_eq!(
            serde_json::to_value(&poll).unwrap(),
            json!({"options": [{"label": "Tabs"}, {"emoji": "🚀"}]})
        );

        let ends = Utc.with_ymd_and_hms(2026, 12, 14, 12, 0, 0).unwrap();
        let poll = FeedPoll::new([
            FeedPollOption::new().label("Tabs").emoji("➡️").votes(30),
            FeedPollOption::from("Spaces").votes(12),
        ])
        .total_votes(40)
        .ends_at(ends);
        assert_eq!(
            serde_json::to_value(&poll).unwrap(),
            json!({
                "options": [
                    {"label": "Tabs", "emoji": "➡️", "votes": 30},
                    {"label": "Spaces", "votes": 12}
                ],
                "total_votes": 40,
                "ends_at": "2026-12-14T12:00:00Z"
            })
        );

        let option = FeedPollOption::from("Cover A")
            .image(FeedImage::new("https://example.com/a.jpg").size(600, 400));
        assert_eq!(
            serde_json::to_value(&option).unwrap(),
            json!({
                "label": "Cover A",
                "image": {"url": "https://example.com/a.jpg", "width": 600, "height": 400}
            })
        );
    }

    #[test]
    fn reads_without_optional_fields() {
        let poll: FeedPoll = serde_json::from_value(json!({"options": [{}]})).unwrap();
        assert_eq!(poll, FeedPoll::new([FeedPollOption::new()]));

        let poll: FeedPoll = serde_json::from_value(json!({
            "options": [{"label": "A", "image": {"url": "/demo/a.png"}}]
        }))
        .unwrap();
        assert_eq!(poll.options[0].image, Some(FeedImage::new("/demo/a.png")));
    }
}
