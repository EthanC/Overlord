//! Formatted text: a post's body (or a quoted post's text) with optional
//! formatting. A [`FeedText`] is one of:
//!
//! - a plain string;
//! - a list of [`FeedSpan`]s, runs of text that are each bold, italic,
//!   underlined, struck through, inline code and/or a link, in any mix, and
//!   may state a time ("6 hours ago"), told in full when pointed at, or have a
//!   small picture after them (a hashtag's [`FeedIcon`]);
//! - a list of [`FeedBlock`]s: paragraphs and headings of spans, bulleted and
//!   numbered lists (whose items hold blocks, so lists nest), block quotes
//!   (which hold blocks too) and code blocks.
//!
//! The web app renders it as text, never as HTML
//! (`web/src/lib/sources/kit/RichText.svelte`), and `GenericItem` shows such a
//! body with no web code. Map an upstream format (HTML, Markdown, facets with
//! byte ranges) to spans and blocks in the source: cut the text where the
//! formatting changes and give each run its marks. Line breaks in span text
//! are kept.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Text with optional formatting: a plain string, spans or blocks. Plain
/// strings serialize as before, so a source can start emitting spans or
/// blocks without changing stored items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub enum FeedText {
    // Blocks come first: they carry a `type`, which spans lack, so an array of
    // spans is never read as blocks.
    Blocks(Vec<FeedBlock>),
    Plain(String),
    Rich(Vec<FeedSpan>),
}

/// A block of formatted text, tagged by `type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum FeedBlock {
    /// A paragraph. Line breaks in its spans are kept.
    Paragraph { spans: Vec<FeedSpan> },
    /// A heading: `level` 1 (largest) to 6; the web app shows 3 and below
    /// alike.
    Heading { level: u8, spans: Vec<FeedSpan> },
    /// A bulleted list, or a numbered one (`ordered`) counting from `start`
    /// (1 unless set). Each item holds blocks, nested lists included.
    List {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(optional, as = "Option<bool>")]
        ordered: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        start: Option<u32>,
        items: Vec<FeedListItem>,
    },
    /// A block quote: quoted blocks, set off from the text around them.
    Blockquote { blocks: Vec<FeedBlock> },
    /// Preformatted code: whitespace and line breaks kept, in a monospace
    /// font, scrolling sideways when wide. `language` (e.g. `rust`) labels it.
    Code {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        language: Option<String>,
    },
}

/// One item of a list: its blocks, most often one paragraph. Serialized as the
/// array of blocks (serde writes a newtype as its inner value).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedListItem(pub Vec<FeedBlock>);

/// A run of text with the same formatting. Every mark is off unless set.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedSpan {
    /// Plain text, never HTML. Line breaks are kept.
    pub text: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub bold: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub italic: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub underline: bool,
    /// Struck through.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub strike: bool,
    /// Inline code, in a monospace font.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub code: bool,
    /// Makes the span a link, opened in a new tab: `http(s)`, or `mailto:` and
    /// an email address with nothing after it. The web app shows a span with
    /// another link as plain text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub link: Option<String>,
    /// The moment the span's text states ("6 hours ago", "Yesterday"). The web
    /// app shows the text as it is and tells the date and time in a tooltip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub time: Option<DateTime<Utc>>,
    /// A small picture shown right after the text, as large as an emoji: what
    /// a network adds to some hashtags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub icon: Option<FeedIcon>,
}

/// A small picture that goes with a word, such as the one X shows after a
/// campaign's hashtag. It is decoration: whoever cannot see it, or copies the
/// text, gets the text alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedIcon {
    /// `http(s)`, an image `data:` URL or a path on the server.
    pub url: String,
    /// When it stops showing, in stored items too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub until: Option<DateTime<Utc>>,
}

impl FeedText {
    /// Formatted text from spans.
    pub fn rich(spans: impl IntoIterator<Item = FeedSpan>) -> Self {
        Self::Rich(spans.into_iter().collect())
    }

    /// Formatted text from blocks.
    pub fn blocks(blocks: impl IntoIterator<Item = FeedBlock>) -> Self {
        Self::Blocks(blocks.into_iter().collect())
    }

    /// The text without its formatting; blocks and list items on lines of
    /// their own.
    pub fn to_plain(&self) -> String {
        match self {
            Self::Plain(text) => text.clone(),
            Self::Rich(spans) => spans_plain(spans),
            Self::Blocks(blocks) => blocks_plain(blocks),
        }
    }
}

fn spans_plain(spans: &[FeedSpan]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

fn blocks_plain(blocks: &[FeedBlock]) -> String {
    let lines: Vec<String> = blocks
        .iter()
        .map(|block| match block {
            FeedBlock::Paragraph { spans } | FeedBlock::Heading { spans, .. } => spans_plain(spans),
            FeedBlock::List { items, .. } => {
                let items: Vec<String> = items.iter().map(|item| blocks_plain(&item.0)).collect();
                items.join("\n")
            }
            FeedBlock::Blockquote { blocks } => blocks_plain(blocks),
            FeedBlock::Code { text, .. } => text.clone(),
        })
        .collect();
    lines.join("\n")
}

impl FeedBlock {
    pub fn paragraph(spans: impl IntoIterator<Item = FeedSpan>) -> Self {
        Self::Paragraph {
            spans: spans.into_iter().collect(),
        }
    }

    /// A heading of `level` 1 (largest) to 6.
    pub fn heading(level: u8, spans: impl IntoIterator<Item = FeedSpan>) -> Self {
        Self::Heading {
            level,
            spans: spans.into_iter().collect(),
        }
    }

    /// A bulleted list. An item converts from a `&str`, spans (one paragraph)
    /// or blocks.
    pub fn bullets<I: Into<FeedListItem>>(items: impl IntoIterator<Item = I>) -> Self {
        Self::List {
            ordered: false,
            start: None,
            items: items.into_iter().map(Into::into).collect(),
        }
    }

    /// A numbered list counting from `start`.
    pub fn numbered<I: Into<FeedListItem>>(start: u32, items: impl IntoIterator<Item = I>) -> Self {
        Self::List {
            ordered: true,
            start: (start != 1).then_some(start),
            items: items.into_iter().map(Into::into).collect(),
        }
    }

    /// A block quote of `blocks`.
    pub fn blockquote(blocks: impl IntoIterator<Item = FeedBlock>) -> Self {
        Self::Blockquote {
            blocks: blocks.into_iter().collect(),
        }
    }

    /// A code block, labelled with its `language` if known.
    pub fn code(text: impl Into<String>, language: Option<&str>) -> Self {
        Self::Code {
            text: text.into(),
            language: language.map(Into::into),
        }
    }
}

impl From<Vec<FeedBlock>> for FeedListItem {
    fn from(blocks: Vec<FeedBlock>) -> Self {
        Self(blocks)
    }
}

impl From<Vec<FeedSpan>> for FeedListItem {
    fn from(spans: Vec<FeedSpan>) -> Self {
        Self(vec![FeedBlock::paragraph(spans)])
    }
}

impl From<&str> for FeedListItem {
    fn from(text: &str) -> Self {
        vec![FeedSpan::new(text)].into()
    }
}

impl Default for FeedText {
    fn default() -> Self {
        Self::Plain(String::new())
    }
}

impl From<String> for FeedText {
    fn from(text: String) -> Self {
        Self::Plain(text)
    }
}

impl From<&str> for FeedText {
    fn from(text: &str) -> Self {
        Self::Plain(text.into())
    }
}

impl From<Vec<FeedSpan>> for FeedText {
    fn from(spans: Vec<FeedSpan>) -> Self {
        Self::Rich(spans)
    }
}

impl From<Vec<FeedBlock>> for FeedText {
    fn from(blocks: Vec<FeedBlock>) -> Self {
        Self::Blocks(blocks)
    }
}

impl FeedSpan {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    pub fn underline(mut self) -> Self {
        self.underline = true;
        self
    }

    pub fn strike(mut self) -> Self {
        self.strike = true;
        self
    }

    pub fn code(mut self) -> Self {
        self.code = true;
        self
    }

    pub fn link(mut self, url: impl Into<String>) -> Self {
        self.link = Some(url.into());
        self
    }

    /// Says which moment the span's text states.
    pub fn time(mut self, at: DateTime<Utc>) -> Self {
        self.time = Some(at);
        self
    }

    /// Shows `icon` after the text.
    pub fn icon(mut self, icon: FeedIcon) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl FeedIcon {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            until: None,
        }
    }

    /// Shows it no longer than until `at`.
    pub fn until(mut self, at: DateTime<Utc>) -> Self {
        self.until = Some(at);
        self
    }
}

impl From<&str> for FeedSpan {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn plain_text_is_a_string() {
        let text = FeedText::from("Hello");
        assert_eq!(serde_json::to_value(&text).unwrap(), json!("Hello"));
        assert_eq!(
            serde_json::from_value::<FeedText>(json!("Hello")).unwrap(),
            text
        );
    }

    #[test]
    fn spans_serialize_only_their_marks() {
        let text = FeedText::rich([
            "Read ".into(),
            FeedSpan::new("the docs")
                .bold()
                .italic()
                .link("https://example.com/docs"),
            FeedSpan::new(" or run ").underline().strike(),
            FeedSpan::new("cargo test").code(),
        ]);
        let value = serde_json::to_value(&text).unwrap();
        assert_eq!(
            value,
            json!([
                {"text": "Read "},
                {"text": "the docs", "bold": true, "italic": true, "link": "https://example.com/docs"},
                {"text": " or run ", "underline": true, "strike": true},
                {"text": "cargo test", "code": true}
            ])
        );
        assert_eq!(serde_json::from_value::<FeedText>(value).unwrap(), text);
        assert_eq!(text.to_plain(), "Read the docs or run cargo test");
    }

    #[test]
    fn a_span_states_a_time() {
        let at = DateTime::from_timestamp(1_797_165_053, 0).unwrap();
        let text = FeedText::rich([FeedSpan::new("16 hours ago").time(at), " · News".into()]);
        let value = serde_json::to_value(&text).unwrap();
        assert_eq!(
            value,
            json!([
                {"text": "16 hours ago", "time": "2026-12-13T12:30:53Z"},
                {"text": " · News"}
            ])
        );
        assert_eq!(serde_json::from_value::<FeedText>(value).unwrap(), text);
        assert_eq!(text.to_plain(), "16 hours ago · News");
    }

    #[test]
    fn a_span_has_a_picture_after_it() {
        let ends = DateTime::from_timestamp(1_801_195_140, 0).unwrap();
        let text = FeedText::rich([
            FeedSpan::new("#a").icon(FeedIcon::new("https://example.com/a.png").until(ends)),
            FeedSpan::new("#b").icon(FeedIcon::new("/b.png")),
        ]);
        let value = serde_json::to_value(&text).unwrap();
        assert_eq!(
            value,
            json!([
                {"text": "#a", "icon": {"url": "https://example.com/a.png", "until": "2027-01-29T03:59:00Z"}},
                {"text": "#b", "icon": {"url": "/b.png"}}
            ])
        );
        assert_eq!(serde_json::from_value::<FeedText>(value).unwrap(), text);
        assert_eq!(text.to_plain(), "#a#b");
    }

    #[test]
    fn blocks_serialize_tagged_by_type() {
        let text = FeedText::blocks([
            FeedBlock::heading(2, [FeedSpan::new("Setup")]),
            FeedBlock::paragraph(["Run ".into(), FeedSpan::new("this").bold().italic()]),
            FeedBlock::bullets([
                FeedListItem::from("one"),
                vec![
                    FeedBlock::paragraph([FeedSpan::new("two")]),
                    FeedBlock::numbered(3, ["a", "b"]),
                ]
                .into(),
            ]),
            FeedBlock::blockquote([FeedBlock::paragraph([FeedSpan::new("quoted")])]),
            FeedBlock::code("cargo test\n", Some("sh")),
        ]);
        let value = serde_json::to_value(&text).unwrap();
        assert_eq!(
            value,
            json!([
                {"type": "heading", "level": 2, "spans": [{"text": "Setup"}]},
                {"type": "paragraph", "spans": [
                    {"text": "Run "},
                    {"text": "this", "bold": true, "italic": true}
                ]},
                {"type": "list", "items": [
                    [{"type": "paragraph", "spans": [{"text": "one"}]}],
                    [
                        {"type": "paragraph", "spans": [{"text": "two"}]},
                        {"type": "list", "ordered": true, "start": 3, "items": [
                            [{"type": "paragraph", "spans": [{"text": "a"}]}],
                            [{"type": "paragraph", "spans": [{"text": "b"}]}]
                        ]}
                    ]
                ]},
                {"type": "blockquote", "blocks": [
                    {"type": "paragraph", "spans": [{"text": "quoted"}]}
                ]},
                {"type": "code", "text": "cargo test\n", "language": "sh"}
            ])
        );
        assert_eq!(serde_json::from_value::<FeedText>(value).unwrap(), text);
        assert_eq!(
            text.to_plain(),
            "Setup\nRun this\none\ntwo\na\nb\nquoted\ncargo test\n"
        );
    }

    #[test]
    fn spans_are_not_read_as_blocks() {
        let value = json!([{"text": "Hi", "code": true}]);
        assert_eq!(
            serde_json::from_value::<FeedText>(value).unwrap(),
            FeedText::rich([FeedSpan::new("Hi").code()])
        );
        assert_eq!(
            FeedBlock::numbered(1, ["a"]),
            FeedBlock::List {
                ordered: true,
                start: None,
                items: vec!["a".into()]
            }
        );
    }

    #[test]
    fn reads_spans_without_marks() {
        let text: FeedText =
            serde_json::from_value(json!([{"text": "Hi", "bold": false}])).unwrap();
        assert_eq!(text, FeedText::rich([FeedSpan::new("Hi")]));
    }
}
