//! Badges beside a person's name. A source whose authors carry marks such as
//! "Verified", "Bot" or "Staff" puts them in the person's `badges:
//! Vec<FeedBadge>` (on a [`FeedUser`](super::FeedUser), or a field of the same
//! name in its own author type). The web app shows them after the name in
//! posts and quoted posts (`web/src/lib/sources/kit/UserBadges.svelte`): an
//! icon or a picture with the label in a tooltip, or else the label as a small
//! tag.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Most badges the web app shows per person; it drops the rest. Keep in step
/// with `MAX_BADGES` in `web/src/lib/sources/kit/badge.ts`.
pub const MAX_BADGES: usize = 4;

/// Longest badge label the web app shows, in characters; it cuts longer ones
/// short. Keep in step with `MAX_BADGE_LABEL` in `web/src/lib/sources/kit/badge.ts`.
pub const MAX_BADGE_LABEL: usize = 40;

/// A mark beside a person's name. Its label is plain text, never HTML.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedBadge {
    /// What the badge means, such as "Verified" or "Bot": the tooltip and
    /// accessible name of an icon or picture, else the text of the tag. A
    /// badge without a label is not shown.
    pub label: String,
    /// One of the web app's icons, shown instead of the label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub icon: Option<FeedBadgeIcon>,
    /// A small picture (`http(s)`, a `data:image/` URL or a path on this
    /// server), such as an organization's logo, shown instead of the label and
    /// the icon (which show if it fails to load). Shown at 16 px (14 px in a
    /// quoted post) inside a hairline, cropped to a square: keep it square.
    /// Give the original, as for any picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub image: Option<String>,
    /// The colour of the icon or tag; `muted` when absent. A picture keeps
    /// its own colours.
    #[serde(default, skip_serializing_if = "FeedBadgeTone::is_muted")]
    #[ts(optional, as = "Option<FeedBadgeTone>")]
    pub tone: FeedBadgeTone,
    /// The handle (without `@`) of the account the badge stands for, such as
    /// the organization a person belongs to. Resting on the badge then
    /// previews that account's profile, where the source tells profiles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub handle: Option<String>,
    /// That account's page (`http(s)`), which its preview links to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
}

/// The icon of a badge, named by its picture rather than its meaning, so a
/// source can map its own marks to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum FeedBadgeIcon {
    /// A check in a rosette: a verified account.
    Check,
    /// A robot: an automated account.
    Bot,
    /// A shield with a check: staff, a moderator or an official account.
    Shield,
    /// A star: a subscriber, a featured or a top contributor.
    Star,
    /// A crown: an owner or a premium account.
    Crown,
    /// A padlock: a protected or private account.
    Lock,
    /// A building: an organization or a business.
    Building,
}

/// The colour of a badge.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum FeedBadgeTone {
    /// The muted text colour, such as a government account's grey check.
    #[default]
    Muted,
    /// Blue, such as a verified person's check.
    Info,
    /// Green.
    Success,
    /// Amber, such as a verified organization's gold check.
    Warning,
    /// Red.
    Destructive,
}

impl FeedBadgeTone {
    fn is_muted(&self) -> bool {
        *self == Self::Muted
    }
}

impl FeedBadge {
    /// A badge that shows `label` as a small tag, until given an icon or a picture.
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            image: None,
            tone: FeedBadgeTone::Muted,
            handle: None,
            url: None,
        }
    }

    /// The usual verified badge: a blue check labelled "Verified".
    pub fn verified() -> Self {
        Self::new("Verified")
            .icon(FeedBadgeIcon::Check)
            .tone(FeedBadgeTone::Info)
    }

    pub fn icon(mut self, icon: FeedBadgeIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn image(mut self, url: impl Into<String>) -> Self {
        self.image = Some(url.into());
        self
    }

    pub fn tone(mut self, tone: FeedBadgeTone) -> Self {
        self.tone = tone;
        self
    }

    /// The account the badge stands for: its handle, and its page.
    pub fn account(mut self, handle: impl Into<String>, url: impl Into<String>) -> Self {
        self.handle = Some(handle.into());
        self.url = Some(url.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn serializes_only_what_is_set() {
        assert_eq!(
            serde_json::to_value(FeedBadge::new("Bot")).unwrap(),
            json!({"label": "Bot"})
        );
        assert_eq!(
            serde_json::to_value(FeedBadge::verified()).unwrap(),
            json!({"label": "Verified", "icon": "check", "tone": "info"})
        );
        assert_eq!(
            serde_json::to_value(
                FeedBadge::new("Acme")
                    .image("https://example.com/acme.png")
                    .tone(FeedBadgeTone::Warning)
            )
            .unwrap(),
            json!({"label": "Acme", "image": "https://example.com/acme.png", "tone": "warning"})
        );
        assert_eq!(
            serde_json::to_value(
                FeedBadge::new("Acme").account("acme", "https://example.com/@acme")
            )
            .unwrap(),
            json!({"label": "Acme", "handle": "acme", "url": "https://example.com/@acme"})
        );
    }

    #[test]
    fn reads_without_optional_fields() {
        let badge: FeedBadge = serde_json::from_value(json!({"label": "Staff"})).unwrap();
        assert_eq!(badge, FeedBadge::new("Staff"));
        let badge: FeedBadge =
            serde_json::from_value(json!({"label": "Owner", "icon": "crown", "tone": "success"}))
                .unwrap();
        assert_eq!(
            badge,
            FeedBadge::new("Owner")
                .icon(FeedBadgeIcon::Crown)
                .tone(FeedBadgeTone::Success)
        );
    }
}
