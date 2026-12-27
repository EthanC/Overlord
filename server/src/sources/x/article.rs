//! An X Article's text as a [`FeedText`]. X sends it as the Draft.js editor's
//! content state ([`ContentState`]): one block per paragraph, heading or list
//! item, with ranges (in code points) for bold and italic runs and for links,
//! and `atomic` blocks for what is not text. This module maps:
//!
//! - `unstyled` to a paragraph (or several, split at blank lines), `header-one`/`header-two`/`header-three` to
//!   headings 1 to 3, `blockquote` to a block quote (consecutive ones join);
//! - consecutive `unordered-list-item`s or `ordered-list-item`s to a list;
//! - `Bold`, `Italic`, `Underline`, `Strikethrough` and `Code` styles to marks;
//! - `LINK` entities, and the addresses, hashtags and mentions X found in the
//!   text, to links, and so are the email addresses in it; a hashtag has its
//!   hashflag;
//! - a `MARKDOWN` entity (a fenced code block) to a code block.
//!
//! Pictures, dividers and embedded posts are left out: the article shows as a
//! preview, its cover above its text.

use super::{
    hashflags::Hashflags,
    post::http,
    text::{emails, mailto, percent_encode},
    tweet::{ArticleBlock, ContentState},
};
use crate::sources::{FeedBlock, FeedIcon, FeedListItem, FeedSpan, FeedText};

/// The article's text, from the start until it has run past `max_chars`
/// characters (the block that runs past is kept whole, so whoever shows it
/// knows to cut it short), or `None` when it has no text.
pub fn article_text(
    state: &ContentState,
    max_chars: usize,
    hashflags: &Hashflags,
) -> Option<FeedText> {
    let mut out = Builder::default();
    for block in &state.blocks {
        if out.chars > max_chars {
            break;
        }
        match block.kind.as_str() {
            "atomic" => {
                let entity = block
                    .entity_ranges
                    .first()
                    .and_then(|range| state.entity_map.get(&range.key));
                if let Some(entity) = entity
                    && entity.kind == "MARKDOWN"
                    && let Some(markdown) = entity.text("markdown")
                {
                    out.markdown(markdown);
                }
            }
            kind => {
                let spans = spans(block, state, hashflags);
                if spans.iter().all(|span| span.text.trim().is_empty()) {
                    continue;
                }
                out.chars += block.text.chars().count();
                match kind {
                    "header-one" => out.push(FeedBlock::heading(1, spans)),
                    "header-two" => out.push(FeedBlock::heading(2, spans)),
                    "header-three" => out.push(FeedBlock::heading(3, spans)),
                    "unordered-list-item" => out.item(false, spans),
                    "ordered-list-item" => out.item(true, spans),
                    "blockquote" => out.quote(FeedBlock::paragraph(spans)),
                    "code-block" => out.push(FeedBlock::code(block.text.clone(), None)),
                    _ => {
                        for paragraph in paragraphs(spans) {
                            out.push(FeedBlock::paragraph(paragraph));
                        }
                    }
                }
            }
        }
    }
    let blocks = out.finish();
    (!blocks.is_empty()).then(|| FeedText::blocks(blocks))
}

#[derive(Default)]
struct Builder {
    blocks: Vec<FeedBlock>,
    /// The list being added to: whether it is numbered, and its items.
    list: Option<(bool, Vec<FeedListItem>)>,
    /// Whether the last block is a block quote that the next one joins.
    quoting: bool,
    chars: usize,
}

impl Builder {
    fn push(&mut self, block: FeedBlock) {
        self.end_list();
        self.quoting = false;
        self.blocks.push(block);
    }

    fn item(&mut self, ordered: bool, spans: Vec<FeedSpan>) {
        if self.list.as_ref().is_some_and(|(o, _)| *o != ordered) {
            self.end_list();
        }
        self.quoting = false;
        let (_, items) = self.list.get_or_insert_with(|| (ordered, Vec::new()));
        items.push(spans.into());
    }

    fn quote(&mut self, block: FeedBlock) {
        if self.quoting
            && let Some(FeedBlock::Blockquote { blocks }) = self.blocks.last_mut()
        {
            blocks.push(block);
            return;
        }
        self.push(FeedBlock::blockquote([block]));
        self.quoting = true;
    }

    /// A fenced code block (```` ```rust ````), else the markdown as a paragraph.
    fn markdown(&mut self, markdown: &str) {
        let trimmed = markdown.trim();
        let fenced = trimmed
            .strip_prefix("```")
            .and_then(|rest| rest.strip_suffix("```"))
            .and_then(|rest| rest.split_once('\n'));
        let block = match fenced {
            Some((language, code)) => {
                let language = Some(language.trim()).filter(|language| !language.is_empty());
                let code = code.strip_suffix('\n').unwrap_or(code);
                self.chars += code.chars().count();
                FeedBlock::code(code, language)
            }
            None if !trimmed.is_empty() => {
                self.chars += trimmed.chars().count();
                FeedBlock::paragraph([FeedSpan::new(trimmed)])
            }
            None => return,
        };
        self.push(block);
    }

    fn end_list(&mut self) {
        if let Some((ordered, items)) = self.list.take() {
            self.blocks.push(if ordered {
                FeedBlock::numbered(1, items)
            } else {
                FeedBlock::bullets(items)
            });
        }
    }

    fn finish(mut self) -> Vec<FeedBlock> {
        self.end_list();
        self.blocks
    }
}

/// A paragraph's spans as paragraphs: X writes blank lines into one where
/// the author meant a new one.
fn paragraphs(spans: Vec<FeedSpan>) -> Vec<Vec<FeedSpan>> {
    let mut out = vec![Vec::new()];
    for span in spans {
        for (index, part) in span.text.split("\n\n").enumerate() {
            if index > 0 {
                out.push(Vec::new());
            }
            if !part.is_empty() {
                let mut piece = span.clone();
                piece.text = part.to_owned();
                out.last_mut().expect("never empty").push(piece);
            }
        }
    }
    out.retain(|paragraph| paragraph.iter().any(|span| !span.text.trim().is_empty()));
    out
}

/// The formatting of one character.
#[derive(Debug, Clone, Default, PartialEq)]
struct Marks {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    code: bool,
    link: Option<String>,
    icon: Option<FeedIcon>,
}

/// A block's text as spans: runs of characters with the same marks.
fn spans(block: &ArticleBlock, state: &ContentState, hashflags: &Hashflags) -> Vec<FeedSpan> {
    let chars: Vec<char> = block.text.chars().collect();
    let mut marks = vec![Marks::default(); chars.len()];
    let mut mark = |from: usize, to: usize, set: &dyn Fn(&mut Marks)| {
        for marks in marks.iter_mut().take(to).skip(from) {
            set(marks);
        }
    };

    for range in &block.inline_style_ranges {
        let set: fn(&mut Marks) = match range.style.to_ascii_lowercase().as_str() {
            "bold" => |m| m.bold = true,
            "italic" => |m| m.italic = true,
            "underline" => |m| m.underline = true,
            "strikethrough" => |m| m.strike = true,
            "code" => |m| m.code = true,
            _ => continue,
        };
        mark(range.offset, range.offset + range.length, &set);
    }

    // What X found in the text links first; links the author made win.
    let data = &block.data;
    let found = data
        .urls
        .iter()
        .filter_map(|url| Some((url, address(&url.text)?, None)))
        .chain(data.hashtags.iter().map(|tag| {
            let name = tag.text.trim_start_matches('#');
            (
                tag,
                format!("https://x.com/hashtag/{}", percent_encode(name)),
                hashflags.icon(name),
            )
        }))
        .chain(data.mentions.iter().filter_map(|mention| {
            let handle = mention.text.trim_start_matches('@');
            let valid = !handle.is_empty()
                && handle
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_');
            valid.then(|| (mention, format!("https://x.com/{handle}"), None))
        }));
    for (range, url, icon) in found {
        mark(range.from_index, range.to_index, &|m: &mut Marks| {
            m.link = Some(url.clone());
            m.icon = icon.clone();
        });
    }
    // An address over the domain X may have found in it.
    for (start, address) in emails(&block.text) {
        let from = block.text[..start].chars().count();
        mark(from, from + address.len(), &|m: &mut Marks| {
            m.link = Some(mailto(address));
            m.icon = None;
        });
    }
    for range in &block.entity_ranges {
        let Some(entity) = state.entity_map.get(&range.key) else {
            continue;
        };
        if entity.kind != "LINK" {
            continue;
        }
        let Some(url) = entity.text("url").and_then(http) else {
            continue;
        };
        mark(
            range.offset,
            range.offset + range.length,
            &|m: &mut Marks| {
                m.link = Some(url.clone());
                m.icon = None;
            },
        );
    }

    let mut out: Vec<(String, Marks)> = Vec::new();
    for (c, marks) in chars.into_iter().zip(marks) {
        match out.last_mut() {
            Some((text, last)) if *last == marks => text.push(c),
            _ => out.push((c.to_string(), marks)),
        }
    }
    // A hashtag set in more than one style has its picture once, at its end.
    for index in 1..out.len() {
        if out[index].1.link == out[index - 1].1.link {
            out[index - 1].1.icon = None;
        }
    }
    out.into_iter()
        .map(|(text, marks)| {
            let mut span = FeedSpan::new(text);
            span.bold = marks.bold;
            span.italic = marks.italic;
            span.underline = marks.underline;
            span.strike = marks.strike;
            span.code = marks.code;
            span.link = marks.link;
            span.icon = marks.icon;
            span
        })
        .collect()
}

/// An address X found in the text, written with or without its scheme
/// (`example.com/a`).
fn address(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.contains(char::is_whitespace) {
        return None;
    }
    http(text).or_else(|| (!text.contains("://")).then(|| format!("https://{text}")))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn state(value: serde_json::Value) -> ContentState {
        serde_json::from_value(value).unwrap()
    }

    fn text(value: serde_json::Value) -> serde_json::Value {
        serde_json::to_value(article_text(&state(value), 1000, &Hashflags::default())).unwrap()
    }

    #[test]
    fn a_hashtag_has_its_hashflag_once() {
        let state = state(json!({
            "blocks": [{
                "type": "unstyled",
                "text": "Go #GoVols and #Rust",
                "inlineStyleRanges": [{"offset": 0, "length": 5, "style": "Bold"}],
                "data": {"hashtags": [
                    {"fromIndex": 3, "toIndex": 10, "text": "GoVols"},
                    {"fromIndex": 15, "toIndex": 20, "text": "Rust"}
                ]}
            }],
            "entityMap": {}
        }));
        let text = article_text(&state, 1000, &Hashflags::running(&["GoVols"]));
        let Some(FeedText::Blocks(blocks)) = text else {
            panic!("expected blocks, got {text:?}");
        };
        let FeedBlock::Paragraph { spans } = &blocks[0] else {
            panic!("expected a paragraph");
        };
        let shown: Vec<(&str, bool)> = spans
            .iter()
            .map(|span| (span.text.as_str(), span.icon.is_some()))
            .collect();
        assert_eq!(
            shown,
            [
                ("Go ", false),
                ("#G", false),
                ("oVols", true),
                (" and ", false),
                ("#Rust", false)
            ]
        );
    }

    #[test]
    fn maps_blocks() {
        assert_eq!(
            text(json!({
                "blocks": [
                    {"type": "header-one", "text": "Intro"},
                    {"type": "unstyled", "text": "First line\n\nsecond"},
                    {"type": "unstyled", "text": "  "},
                    {"type": "unordered-list-item", "text": "one"},
                    {"type": "unordered-list-item", "text": "two"},
                    {"type": "ordered-list-item", "text": "first"},
                    {"type": "header-two", "text": "Quoted"},
                    {"type": "blockquote", "text": "said"},
                    {"type": "blockquote", "text": "twice"},
                    {"type": "atomic", "text": " ", "entityRanges": [{"key": "0", "offset": 0, "length": 1}]},
                    {"type": "atomic", "text": " ", "entityRanges": [{"key": "1", "offset": 0, "length": 1}]},
                    {"type": "something-new", "text": "Last"}
                ],
                "entityMap": {
                    "0": {"type": "MEDIA", "data": {"mediaItems": [{"mediaId": "1"}]}},
                    "1": {"type": "MARKDOWN", "data": {"markdown": "```rust\nfn main() {}\n```"}}
                }
            })),
            json!([
                {"type": "heading", "level": 1, "spans": [{"text": "Intro"}]},
                {"type": "paragraph", "spans": [{"text": "First line"}]},
                {"type": "paragraph", "spans": [{"text": "second"}]},
                {"type": "list", "items": [
                    [{"type": "paragraph", "spans": [{"text": "one"}]}],
                    [{"type": "paragraph", "spans": [{"text": "two"}]}]
                ]},
                {"type": "list", "ordered": true, "items": [
                    [{"type": "paragraph", "spans": [{"text": "first"}]}]
                ]},
                {"type": "heading", "level": 2, "spans": [{"text": "Quoted"}]},
                {"type": "blockquote", "blocks": [
                    {"type": "paragraph", "spans": [{"text": "said"}]},
                    {"type": "paragraph", "spans": [{"text": "twice"}]}
                ]},
                {"type": "code", "text": "fn main() {}", "language": "rust"},
                {"type": "paragraph", "spans": [{"text": "Last"}]}
            ])
        );
    }

    #[test]
    fn maps_styles_and_links_by_code_point() {
        assert_eq!(
            text(json!({
                "blocks": [{
                    "type": "unstyled",
                    // An emoji is one code point (two UTF-16 units).
                    "text": "😀 bold it, see docs.rs or #Rust by @ada",
                    "inlineStyleRanges": [
                        {"offset": 2, "length": 7, "style": "Bold"},
                        {"offset": 7, "length": 2, "style": "Italic"},
                        {"offset": 0, "length": 1, "style": "Sparkle"}
                    ],
                    "entityRanges": [{"key": "0", "offset": 7, "length": 2}],
                    "data": {
                        "urls": [{"fromIndex": 15, "toIndex": 22, "text": "docs.rs"}],
                        "hashtags": [{"fromIndex": 26, "toIndex": 31, "text": "Rust"}],
                        "mentions": [{"fromIndex": 35, "toIndex": 39, "text": "ada"}]
                    }
                }],
                "entityMap": {"0": {"type": "LINK", "data": {"url": "https://example.com/it"}}}
            })),
            json!([{"type": "paragraph", "spans": [
                {"text": "😀 "},
                {"text": "bold ", "bold": true},
                {"text": "it", "bold": true, "italic": true, "link": "https://example.com/it"},
                {"text": ", see "},
                {"text": "docs.rs", "link": "https://docs.rs"},
                {"text": " or "},
                {"text": "#Rust", "link": "https://x.com/hashtag/Rust"},
                {"text": " by "},
                {"text": "@ada", "link": "https://x.com/ada"}
            ]}])
        );
    }

    #[test]
    fn links_email_addresses() {
        assert_eq!(
            text(json!({
                "blocks": [{
                    "type": "unstyled",
                    "text": "😀 me@example.com or you@example.com",
                    "entityRanges": [{"key": "0", "offset": 20, "length": 15}],
                    "data": {"urls": [{"fromIndex": 5, "toIndex": 16, "text": "example.com"}]}
                }],
                "entityMap": {"0": {"type": "LINK", "data": {"url": "https://example.com/you"}}}
            })),
            json!([{"type": "paragraph", "spans": [
                {"text": "😀 "},
                {"text": "me@example.com", "link": "mailto:me@example.com"},
                {"text": " or "},
                {"text": "you@example.com", "link": "https://example.com/you"}
            ]}])
        );
    }

    #[test]
    fn unsafe_links_and_ranges_past_the_text_are_ignored() {
        assert_eq!(
            text(json!({
                "blocks": [{
                    "type": "unstyled",
                    "text": "Hi",
                    "inlineStyleRanges": [{"offset": 1, "length": 40, "style": "BOLD"}],
                    "entityRanges": [{"key": "0", "offset": 0, "length": 1}, {"key": "9", "offset": 0, "length": 2}]
                }],
                "entityMap": {"0": {"type": "LINK", "data": {"url": "javascript:alert(1)"}}}
            })),
            json!([{"type": "paragraph", "spans": [{"text": "H"}, {"text": "i", "bold": true}]}])
        );
    }

    #[test]
    fn stops_after_running_past_the_limit() {
        let blocks: Vec<_> = (0..10)
            .map(|i| json!({"type": "unstyled", "text": format!("{i}{}", "x".repeat(99))}))
            .collect();
        let state = state(json!({ "blocks": blocks }));
        let Some(FeedText::Blocks(blocks)) = article_text(&state, 250, &Hashflags::default())
        else {
            panic!("expected blocks");
        };
        // 300 characters: the third block runs past 250 and is kept whole.
        assert_eq!(blocks.len(), 3);
    }

    #[test]
    fn nothing_to_show_is_none() {
        assert_eq!(
            article_text(&ContentState::default(), 1000, &Hashflags::default()),
            None
        );
        let only_media = state(json!({
            "blocks": [
                {"type": "unstyled", "text": ""},
                {"type": "atomic", "text": " ", "entityRanges": [{"key": "0", "offset": 0, "length": 1}]}
            ],
            "entityMap": {"0": {"type": "DIVIDER", "data": {}}}
        }));
        assert_eq!(article_text(&only_media, 1000, &Hashflags::default()), None);
    }

    #[test]
    fn blank_lines_split_a_paragraph() {
        assert_eq!(
            text(json!({
                "blocks": [{
                    "type": "unstyled",
                    "text": "one\ntwo\n\nthree\n\n\n\n",
                    "inlineStyleRanges": [{"offset": 4, "length": 7, "style": "Bold"}]
                }]
            })),
            json!([
                {"type": "paragraph", "spans": [{"text": "one\n"}, {"text": "two", "bold": true}]},
                {"type": "paragraph", "spans": [{"text": "th", "bold": true}, {"text": "ree"}]}
            ])
        );
    }

    #[test]
    fn unfenced_markdown_is_a_paragraph() {
        assert_eq!(
            text(json!({
                "blocks": [{"type": "atomic", "text": " ", "entityRanges": [{"key": "0", "offset": 0, "length": 1}]}],
                "entityMap": {"0": {"type": "MARKDOWN", "data": {"markdown": " | a | b | "}}}
            })),
            json!([{"type": "paragraph", "spans": [{"text": "| a | b |"}]}])
        );
    }
}
