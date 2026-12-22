//! A post's text as a [`FeedText`]. X sends it HTML-escaped, with every link
//! as a `t.co` address and with a link for the post's media, its quoted post
//! and its card at the end; a reply starts with the handles it answers. The
//! display hides all that, so this module does too:
//!
//! - `&amp;`, `&lt;` and `&gt;` are unescaped;
//! - a `t.co` link becomes a link span that shows the address as X displays
//!   it and leads to the real page;
//! - the `t.co` links in `hidden` are dropped;
//! - leading `@handles` covered by the post's display range are dropped;
//! - `@handles`, `#hashtags` and `$CASHTAGS` link to X.
//!
//! twscrape gives entities without their positions, so the text is scanned.

use super::tweet::TextLink;
use crate::sources::{FeedSpan, FeedText};

/// What [`feed_text`] reads besides the text itself.
#[derive(Debug, Clone, Copy, Default)]
pub struct TextContext<'a> {
    /// The post's links: how each `t.co` address displays and where it leads.
    pub links: &'a [TextLink],
    /// `t.co` addresses to leave out: the media's, the quoted post's, the card's.
    pub hidden: &'a [&'a str],
    /// Where X starts displaying the text, in code points; what precedes it in
    /// a reply are the handles it answers.
    pub display_start: usize,
}

/// The text to show, or `None` when nothing is left of it.
pub fn feed_text(raw: &str, context: TextContext<'_>) -> Option<FeedText> {
    let mut rest = strip_reply_handles(raw, context.display_start);
    let mut out = Builder::default();
    // The character before `rest`; entities start only after a non-word one.
    let mut previous: Option<char> = None;

    while let Some(c) = rest.chars().next() {
        if rest.starts_with("http") {
            if let Some(len) = context.hidden.iter().find_map(|url| url_prefix(rest, url)) {
                out.hide();
                rest = &rest[len..];
                previous = Some('/');
                continue;
            }
            let link = context.links.iter().find_map(|link| {
                let len = url_prefix(rest, link.tcourl.as_deref()?)?;
                Some((link, len))
            });
            if let Some((link, len)) = link {
                let shown = link
                    .text
                    .as_deref()
                    .filter(|text| !text.is_empty())
                    .unwrap_or(&link.url);
                out.link(shown, &link.url);
                rest = &rest[len..];
                previous = Some('/');
                continue;
            }
        }

        if previous.is_none_or(|p| !is_word(p)) {
            let entity = match c {
                '@' => handle(&rest[1..]).map(|name| (name, format!("https://x.com/{name}"))),
                '#' => hashtag(&rest[1..]).map(|tag| {
                    (
                        tag,
                        format!("https://x.com/hashtag/{}", percent_encode(tag)),
                    )
                }),
                '$' => cashtag(&rest[1..]).map(|tag| {
                    (
                        tag,
                        format!("https://x.com/search?q=%24{tag}&src=cashtag_click"),
                    )
                }),
                _ => None,
            };
            if let Some((name, url)) = entity {
                let len = 1 + name.len();
                out.link(&rest[..len], &url);
                previous = name.chars().next_back();
                rest = &rest[len..];
                continue;
            }
        }

        out.push(c);
        previous = Some(c);
        rest = &rest[c.len_utf8()..];
    }
    out.finish()
}

/// Collects spans; plain text gathers in `plain` until a link interrupts it.
#[derive(Default)]
struct Builder {
    spans: Vec<FeedSpan>,
    plain: String,
}

impl Builder {
    fn push(&mut self, c: char) {
        self.plain.push(c);
    }

    fn flush(&mut self) {
        if !self.plain.is_empty() {
            let text = unescape(&std::mem::take(&mut self.plain));
            self.spans.push(FeedSpan::new(text));
        }
    }

    /// A link showing `text`; plain text when `url` is not `http(s)`.
    fn link(&mut self, text: &str, url: &str) {
        if url.starts_with("https://") || url.starts_with("http://") {
            self.flush();
            self.spans.push(FeedSpan::new(text).link(url));
        } else {
            self.plain.push_str(text);
        }
    }

    /// Leaves a link out, along with the space that set it off.
    fn hide(&mut self) {
        let kept = self.plain.trim_end().len();
        self.plain.truncate(kept);
    }

    fn finish(mut self) -> Option<FeedText> {
        self.flush();
        tidy(self.spans)
    }
}

/// Spans as a post's text: trimmed at both ends (what a link left out leaves
/// behind may be only space), plain text when that is all that is left, and
/// none when nothing is.
pub(super) fn tidy(mut spans: Vec<FeedSpan>) -> Option<FeedText> {
    while let Some(first) = spans.first_mut().filter(|span| span.link.is_none()) {
        first.text = first.text.trim_start().to_owned();
        if !first.text.is_empty() {
            break;
        }
        spans.remove(0);
    }
    while let Some(last) = spans.last_mut().filter(|span| span.link.is_none()) {
        last.text = last.text.trim_end().to_owned();
        if !last.text.is_empty() {
            break;
        }
        spans.pop();
    }
    match spans.as_slice() {
        [] => None,
        [only] if only.link.is_none() => Some(FeedText::Plain(only.text.clone())),
        _ => Some(FeedText::Rich(spans)),
    }
}

/// `raw` without the handles a reply starts with: the first `display_start`
/// code points, when they are nothing but `@handles`. (For a long post the
/// range describes X's shortened copy of the text, hence the check.)
fn strip_reply_handles(raw: &str, display_start: usize) -> &str {
    if display_start == 0 {
        return raw;
    }
    let cut = raw
        .char_indices()
        .nth(display_start)
        .map_or(raw.len(), |(index, _)| index);
    let (prefix, rest) = raw.split_at(cut);
    let mut tokens = prefix.split_whitespace().peekable();
    let only_handles = tokens.peek().is_some()
        && tokens.all(|token| {
            token
                .strip_prefix('@')
                .is_some_and(|name| handle(name) == Some(name))
        });
    if only_handles { rest } else { raw }
}

/// The length of `url` when `text` starts with it and it ends there (a longer
/// address that merely shares the prefix is another link).
fn url_prefix(text: &str, url: &str) -> Option<usize> {
    if url.is_empty() || !text.starts_with(url) {
        return None;
    }
    let ends = text[url.len()..]
        .chars()
        .next()
        .is_none_or(|next| !next.is_ascii_alphanumeric());
    ends.then_some(url.len())
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The handle `text` starts with: 1 to 15 ASCII letters, digits or `_`.
fn handle(text: &str) -> Option<&str> {
    let len = text
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(text.len());
    (1..=15).contains(&len).then(|| &text[..len])
}

/// The hashtag `text` starts with: letters, digits and `_`, not only digits.
fn hashtag(text: &str) -> Option<&str> {
    let len = text.find(|c: char| !is_word(c)).unwrap_or(text.len());
    let tag = &text[..len];
    (!tag.is_empty() && !tag.chars().all(|c| c.is_ascii_digit())).then_some(tag)
}

/// The ticker symbol `text` starts with: 1 to 6 ASCII letters.
fn cashtag(text: &str) -> Option<&str> {
    let len = text
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(text.len());
    let ends = text[len..].chars().next().is_none_or(|next| !is_word(next));
    ((1..=6).contains(&len) && ends).then(|| &text[..len])
}

fn unescape(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Percent-encodes everything but unreserved characters, for a path segment.
pub(super) fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(url: &str, text: &str, tco: &str) -> TextLink {
        TextLink {
            url: url.into(),
            text: Some(text.into()),
            tcourl: Some(tco.into()),
        }
    }

    fn plain(raw: &str) -> Option<FeedText> {
        feed_text(raw, TextContext::default())
    }

    #[test]
    fn plain_text_stays_a_string_and_is_unescaped() {
        assert_eq!(plain("Hello world"), Some(FeedText::from("Hello world")));
        assert_eq!(
            plain("a &lt; b &amp;&amp; c &gt; d, &amp;lt; stays"),
            Some(FeedText::from("a < b && c > d, &lt; stays"))
        );
        assert_eq!(
            plain("line one\n\nline two"),
            Some("line one\n\nline two".into())
        );
        assert_eq!(plain("  \n "), None);
        assert_eq!(plain(""), None);
    }

    #[test]
    fn expands_links_and_hides_the_given_ones() {
        let links = [
            link(
                "https://example.com/article?id=1",
                "example.com/article…",
                "https://t.co/aaa",
            ),
            link(
                "https://x.com/grace/status/5",
                "x.com/grace/status/5",
                "https://t.co/quote",
            ),
        ];
        let context = TextContext {
            links: &links,
            hidden: &["https://t.co/quote", "https://t.co/media"],
            display_start: 0,
        };
        assert_eq!(
            feed_text(
                "Read https://t.co/aaa now https://t.co/quote https://t.co/media",
                context
            ),
            Some(FeedText::rich([
                "Read ".into(),
                FeedSpan::new("example.com/article…").link("https://example.com/article?id=1"),
                " now".into(),
            ]))
        );
        // Only a hidden link: nothing is left.
        assert_eq!(feed_text("https://t.co/media", context), None);
        // A hidden link between words leaves one space.
        assert_eq!(
            feed_text("before https://t.co/media after", context),
            Some("before after".into())
        );
        // A longer address is another link, and an unknown one stays as text.
        assert_eq!(
            feed_text("https://t.co/mediaX and https://t.co/zzz", context),
            Some("https://t.co/mediaX and https://t.co/zzz".into())
        );
    }

    #[test]
    fn a_link_that_is_not_http_shows_as_text() {
        let links = [link("javascript:alert(1)", "click", "https://t.co/bad")];
        let context = TextContext {
            links: &links,
            ..TextContext::default()
        };
        assert_eq!(
            feed_text("see https://t.co/bad", context),
            Some("see click".into())
        );
    }

    #[test]
    fn links_handles_hashtags_and_cashtags() {
        assert_eq!(
            plain("Thanks @ada_b! #RustLang and #日本語 beat $TSLA."),
            Some(FeedText::rich([
                "Thanks ".into(),
                FeedSpan::new("@ada_b").link("https://x.com/ada_b"),
                "! ".into(),
                FeedSpan::new("#RustLang").link("https://x.com/hashtag/RustLang"),
                " and ".into(),
                FeedSpan::new("#日本語").link("https://x.com/hashtag/%E6%97%A5%E6%9C%AC%E8%AA%9E"),
                " beat ".into(),
                FeedSpan::new("$TSLA").link("https://x.com/search?q=%24TSLA&src=cashtag_click"),
                ".".into(),
            ]))
        );
    }

    #[test]
    fn leaves_look_alikes_alone() {
        for text in [
            "mail me@example.com",
            "issue #123 costs $5 or $100",
            "a#b c$d e@f",
            "@ # $ alone",
            "@a_handle_that_is_far_too_long",
            "$TOOLONGX and $AB1",
            "R&amp;D &#39;quoted&#39;",
        ] {
            let Some(FeedText::Plain(_)) = plain(text) else {
                panic!("{text:?} should stay plain, got {:?}", plain(text));
            };
        }
    }

    #[test]
    fn drops_the_handles_a_reply_starts_with() {
        let context = |display_start| TextContext {
            display_start,
            ..TextContext::default()
        };
        assert_eq!(
            feed_text("@ada @grace_h Agreed!", context(14)),
            Some("Agreed!".into())
        );
        // A range that does not cover only handles (a long post's) is ignored.
        assert_eq!(
            feed_text("Hello @ada, welcome", context(6)),
            Some(FeedText::rich([
                "Hello ".into(),
                FeedSpan::new("@ada").link("https://x.com/ada"),
                ", welcome".into(),
            ]))
        );
        // A reply that is only media.
        let hidden = ["https://t.co/media"];
        let media_only = TextContext {
            hidden: &hidden,
            display_start: 5,
            ..TextContext::default()
        };
        assert_eq!(feed_text("@ada https://t.co/media", media_only), None);
        // A range past the end of the text.
        assert_eq!(feed_text("@ada", context(99)), None);
        assert_eq!(feed_text("Hi", context(99)), Some("Hi".into()));
    }
}
