//! Disclosures of an item: what its author, or the network it is from, states
//! about how it was made or why, such as "Made with AI" or "Paid partnership".
//! A source whose upstream labels a post so puts the labels in its payload as
//! `disclosures: Vec<FeedDisclosure>`, a quoted post's in
//! [`super::FeedQuote::disclosures`]; the web app shows them as a quiet line
//! below the text and gallery they are about
//! (`web/src/lib/sources/kit/Disclosures.svelte`), and `GenericItem` does so
//! for any payload with such a `disclosures` field.
//!
//! A source passes on what its upstream states, and judges nothing itself.
//! Longer remarks (added context, a correction) are a [`super::FeedNote`].

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Most disclosures the web app shows of one post. Keep in step with
/// `MAX_DISCLOSURES` in `web/src/lib/sources/kit/disclosure.ts`.
pub const MAX_DISCLOSURES: usize = 4;

/// Longest label the web app shows, in characters; it cuts longer ones short.
/// Keep in step with `MAX_DISCLOSURE_LABEL` in
/// `web/src/lib/sources/kit/disclosure.ts`.
pub const MAX_DISCLOSURE_LABEL: usize = 100;

/// One thing stated about a post. Its label is plain text, never HTML.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedDisclosure {
    /// What it says, in a few words: "Made with AI".
    pub label: String,
    /// What it is about, which picks its icon; `other` when absent.
    #[serde(default, skip_serializing_if = "FeedDisclosureKind::is_other")]
    #[ts(optional, as = "Option<FeedDisclosureKind>")]
    pub kind: FeedDisclosureKind,
}

/// What a disclosure is about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum FeedDisclosureKind {
    /// The post, or its media, was made or changed with AI.
    Ai,
    /// Someone paid for the post.
    Paid,
    /// Anything else.
    #[default]
    Other,
}

impl FeedDisclosureKind {
    fn is_other(&self) -> bool {
        *self == Self::Other
    }
}

impl FeedDisclosure {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            kind: FeedDisclosureKind::Other,
        }
    }

    pub fn kind(mut self, kind: FeedDisclosureKind) -> Self {
        self.kind = kind;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn serializes_only_what_is_set_and_reads_back() {
        for (disclosure, value) in [
            (FeedDisclosure::new("Satire"), json!({"label": "Satire"})),
            (
                FeedDisclosure::new("Made with AI").kind(FeedDisclosureKind::Ai),
                json!({"label": "Made with AI", "kind": "ai"}),
            ),
            (
                FeedDisclosure::new("Paid partnership").kind(FeedDisclosureKind::Paid),
                json!({"label": "Paid partnership", "kind": "paid"}),
            ),
        ] {
            assert_eq!(serde_json::to_value(&disclosure).unwrap(), value);
            assert_eq!(
                serde_json::from_value::<FeedDisclosure>(value).unwrap(),
                disclosure
            );
        }
    }
}
