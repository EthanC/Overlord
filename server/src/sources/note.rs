//! Notes attached to items. A source that has something to say about an item,
//! such as added context, a correction or a content warning, puts it in its
//! payload as `note: Option<FeedNote>`; the web app shows it below the item as
//! an alert (`web/src/lib/sources/kit/Note.svelte`), and `GenericItem` does so
//! for any payload with such a `note` field.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Longest note text the web app shows, in characters; it cuts longer ones
/// short. Keep in step with `MAX_NOTE_TEXT` in `web/src/lib/sources/kit/note.ts`.
pub const MAX_NOTE_TEXT: usize = 1000;

/// Longest note title the web app shows, in characters. Keep in step with
/// `MAX_NOTE_TITLE` in `web/src/lib/sources/kit/note.ts`.
pub const MAX_NOTE_TITLE: usize = 100;

/// A note shown below an item. Its text is plain text, never HTML.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedNote {
    /// The note itself. Line breaks are kept.
    pub text: String,
    /// A short heading above the text, such as "Readers added context".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    /// How the note looks; `info` when absent.
    #[serde(default, skip_serializing_if = "FeedNoteTone::is_info")]
    #[ts(optional, as = "Option<FeedNoteTone>")]
    pub tone: FeedNoteTone,
}

/// The kind of note, which picks its colour and icon.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum FeedNoteTone {
    /// Context or a remark.
    #[default]
    Info,
    /// Something to be careful about, such as a content warning.
    Warning,
    /// Something wrong, such as a retraction or a disputed claim.
    Destructive,
}

impl FeedNoteTone {
    fn is_info(&self) -> bool {
        *self == Self::Info
    }
}

impl FeedNote {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            title: None,
            tone: FeedNoteTone::Info,
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn tone(mut self, tone: FeedNoteTone) -> Self {
        self.tone = tone;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn serializes_only_what_is_set() {
        let note = FeedNote::new("Some context.");
        assert_eq!(
            serde_json::to_value(&note).unwrap(),
            json!({"text": "Some context."})
        );

        let note = FeedNote::new("Flashing lights.")
            .title("Content warning")
            .tone(FeedNoteTone::Warning);
        assert_eq!(
            serde_json::to_value(&note).unwrap(),
            json!({"text": "Flashing lights.", "title": "Content warning", "tone": "warning"})
        );
    }

    #[test]
    fn reads_without_title_or_tone() {
        let note: FeedNote = serde_json::from_value(json!({"text": "Hi"})).unwrap();
        assert_eq!(note, FeedNote::new("Hi"));
        let note: FeedNote =
            serde_json::from_value(json!({"text": "Hi", "tone": "destructive"})).unwrap();
        assert_eq!(note.tone, FeedNoteTone::Destructive);
    }
}
