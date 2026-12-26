//! Translations of an item's text. A source whose upstream gives a post's
//! text in another language too (X's own translation of a post) puts it in its
//! payload as `translation: Option<FeedTranslation>`, beside the text it
//! translates: a post's `body`, or a quoted post's `text`
//! ([`super::FeedQuote::translation`]). The web app shows it in that text's
//! place (`web/src/lib/sources/kit/PostText.svelte`) while the dashboard
//! translates posts (`Dashboard::translate_posts`), and gives the post a
//! button that switches it between the two.
//!
//! A source passes on a translation its upstream made, asking it for one where
//! it must; it translates nothing itself. The original text stays in the payload as it was written.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::FeedText;

/// Longest language code kept, in characters: BCP 47's own bound on a tag.
const MAX_LANGUAGE: usize = 35;

/// A text in another language than it was written in. Its text is plain or
/// formatted ([`FeedText`]), never HTML.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedTranslation {
    /// The translated text, shown in the place of the text it translates.
    /// Line breaks are kept.
    pub text: FeedText,
    /// The language the text was written in, as a BCP 47 code (`zh`, `ja`,
    /// `pt-BR`): the web app names it ("Translated from Chinese"). Absent
    /// when the upstream does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source_language: Option<String>,
}

impl FeedTranslation {
    pub fn new(text: impl Into<FeedText>) -> Self {
        Self {
            text: text.into(),
            source_language: None,
        }
    }

    /// Names the language the text was written in. A `code` that cannot be a
    /// language tag (letters and digits in parts joined by `-`, or by `_` as
    /// some upstreams write it) names none.
    pub fn source_language(mut self, code: impl AsRef<str>) -> Self {
        let code = code.as_ref().trim().replace('_', "-");
        let parts_are_words = code
            .split('-')
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric()));
        let is_tag = code.len() <= MAX_LANGUAGE
            && parts_are_words
            && code.starts_with(|c: char| c.is_ascii_alphabetic());
        self.source_language = is_tag.then_some(code);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::FeedSpan;
    use serde_json::json;

    #[test]
    fn serializes_only_what_is_set() {
        let translation = FeedTranslation::new("Hello");
        assert_eq!(
            serde_json::to_value(&translation).unwrap(),
            json!({"text": "Hello"})
        );

        let translation = FeedTranslation::new(FeedText::rich([
            "Read ".into(),
            FeedSpan::new("this").link("https://example.com/a"),
        ]))
        .source_language("zh");
        let value = serde_json::to_value(&translation).unwrap();
        assert_eq!(
            value,
            json!({
                "text": [{"text": "Read "}, {"text": "this", "link": "https://example.com/a"}],
                "source_language": "zh"
            })
        );
        assert_eq!(
            serde_json::from_value::<FeedTranslation>(value).unwrap(),
            translation
        );
    }

    #[test]
    fn a_language_is_a_tag_or_none() {
        let language = |code: &str| {
            FeedTranslation::new("Hi")
                .source_language(code)
                .source_language
        };
        assert_eq!(language("ja").as_deref(), Some("ja"));
        assert_eq!(language(" pt-BR ").as_deref(), Some("pt-BR"));
        assert_eq!(language("zh_TW").as_deref(), Some("zh-TW"));
        assert_eq!(language("es-419").as_deref(), Some("es-419"));
        for odd in ["", "-", "ja-", "419", "en us", "<b>", &"a".repeat(36)] {
            assert_eq!(language(odd), None, "{odd:?}");
        }
        // The last word stands.
        let renamed = FeedTranslation::new("Hi")
            .source_language("ja")
            .source_language("?");
        assert_eq!(renamed.source_language, None);
    }

    #[test]
    fn reads_without_a_language() {
        let translation: FeedTranslation = serde_json::from_value(json!({"text": "Hi"})).unwrap();
        assert_eq!(translation, FeedTranslation::new("Hi"));
        assert!(
            serde_json::from_value::<FeedTranslation>(json!({"source_language": "ja"})).is_err()
        );
    }
}
