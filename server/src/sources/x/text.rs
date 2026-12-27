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
//! - `@handles`, `#hashtags` and `$CASHTAGS` link to X, a hashtag with its
//!   hashflag, if it has one;
//! - email addresses, which X leaves as text, become `mailto:` links.
//!
//! twscrape gives entities without their positions, so the text is scanned.

use super::{hashflags::Hashflags, tweet::TextLink};
use crate::sources::{FeedIcon, FeedSpan, FeedText};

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
    /// The pictures X shows after some hashtags, where known.
    pub hashflags: Option<&'a Hashflags>,
}

/// The text to show, or `None` when nothing is left of it.
pub fn feed_text(raw: &str, context: TextContext<'_>) -> Option<FeedText> {
    let shown = strip_reply_handles(raw, context.display_start);
    let mut rest = shown;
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

        if let Some(address) = email(&shown[..shown.len() - rest.len()], rest) {
            out.mail(address);
            previous = address.chars().next_back();
            rest = &rest[address.len()..];
            continue;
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
                if c == '#'
                    && let Some(icon) = context.hashflags.and_then(|flags| flags.icon(name))
                {
                    out.icon(icon);
                }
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

/// `text` as it is, but for the email addresses in it, which become links: for
/// text X sends unescaped and without entities.
pub(super) fn with_emails(text: &str) -> FeedText {
    let mut spans = Vec::new();
    let mut end = 0;
    for (start, address) in emails(text) {
        if start > end {
            spans.push(FeedSpan::new(&text[end..start]));
        }
        spans.push(FeedSpan::new(address).link(mailto(address)));
        end = start + address.len();
    }
    if spans.is_empty() {
        return text.into();
    }
    if end < text.len() {
        spans.push(FeedSpan::new(&text[end..]));
    }
    FeedText::Rich(spans)
}

/// The email addresses in `text`, each with the byte it starts at.
pub(super) fn emails(text: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let mut end = 0;
    for (index, _) in text.char_indices() {
        if index >= end
            && let Some(address) = email(&text[..index], &text[index..])
        {
            found.push((index, address));
            end = index + address.len();
        }
    }
    found
}

/// The link that writes to `address` (one [`email`] read: none of its
/// characters needs encoding).
pub(super) fn mailto(address: &str) -> String {
    format!("mailto:{address}")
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

    /// Shows `icon` after the link just added.
    fn icon(&mut self, icon: FeedIcon) {
        if let Some(span) = self.spans.last_mut() {
            span.icon = Some(icon);
        }
    }

    /// An email address, as a link that writes to it.
    fn mail(&mut self, address: &str) {
        self.flush();
        self.spans
            .push(FeedSpan::new(address).link(mailto(address)));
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

/// Longest name and domain of an email address (RFC 5321).
const MAX_EMAIL_NAME: usize = 64;
const MAX_EMAIL_DOMAIN: usize = 255;

/// The email address `text` starts with, where `before` is the text up to
/// there: an ASCII name (letters, digits, `.`, `_`, `+` and `-`), `@` and
/// a domain of two labels or more whose last is letters. Not one that starts
/// in the middle of a word, a handle on another network (`@ada@example.social`)
/// or a repository (`git@example.com:ada/notes`).
fn email<'a>(before: &str, text: &'a str) -> Option<&'a str> {
    // Writing without spaces and without cases (Japanese, say) may touch an
    // address on either side.
    let joins = |c: char| c == '_' || c.is_numeric() || c.is_lowercase() || c.is_uppercase();
    let goes_on = |c: char| c == '@' || joins(c);
    let mut before = before.chars().rev();
    let inside = match before.next() {
        // One of these after a word is of the word; an ellipsis is not.
        Some('.' | '+' | '-') => before.next().is_some_and(goes_on),
        Some(previous) => goes_on(previous),
        None => false,
    };
    if inside {
        return None;
    }
    let in_name = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-');
    let at = text.bytes().position(|b| !in_name(b))?;
    let (name, domain) = (&text[..at], text[at..].strip_prefix('@')?);
    let starts = name
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_');
    if !starts || name.ends_with('.') || name.contains("..") || name.len() > MAX_EMAIL_NAME {
        return None;
    }

    let len = domain
        .bytes()
        .position(|b| !(b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')))
        .unwrap_or(domain.len());
    // A full stop or an ellipsis after the address is not of it.
    let domain = &domain[..len];
    let domain = domain.split("..").next().unwrap_or(domain);
    let domain = domain.trim_end_matches(['.', '-']);
    let labels = domain
        .split('.')
        .all(|label| !label.is_empty() && !label.starts_with('-') && !label.ends_with('-'));
    let ends_in_letters = domain
        .rsplit_once('.')
        .is_some_and(|(_, last)| last.len() >= 2 && last.bytes().all(|b| b.is_ascii_alphabetic()));
    if !labels || !ends_in_letters || domain.len() > MAX_EMAIL_DOMAIN {
        return None;
    }

    let address = &text[..at + 1 + domain.len()];
    let mut after = text[address.len()..].chars();
    match after.next() {
        Some(next) if goes_on(next) => None,
        Some(':') if after.next().is_some_and(|c| c.is_ascii_alphanumeric()) => None,
        _ => Some(address),
    }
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
    fn a_hashtag_has_its_hashflag() {
        let flags = Hashflags::running(&["GoVols", "嵐"]);
        let context = TextContext {
            hashflags: Some(&flags),
            ..TextContext::default()
        };
        let Some(FeedText::Rich(spans)) = feed_text(
            "GoVols #govols, #Rust @GoVols #嵐 $GoVols a#GoVols",
            context,
        ) else {
            panic!("expected spans");
        };
        let with: Vec<&str> = spans
            .iter()
            .filter(|span| span.icon.is_some())
            .map(|span| span.text.as_str())
            .collect();
        assert_eq!(with, ["#govols", "#嵐"]);
        let icon = spans[1].icon.as_ref().unwrap();
        assert_eq!(icon.url, "https://abs.twimg.com/hashflags/GoVols.png");
        assert!(icon.until.is_some());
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
            ..TextContext::default()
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
            "me@example, me@example.c and me@10.0.0.1",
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

    /// The addresses `raw` links to, having checked that each link writes to
    /// the address it shows.
    fn mailed(raw: &str) -> Vec<String> {
        let Some(FeedText::Rich(spans)) = plain(raw) else {
            return Vec::new();
        };
        spans
            .into_iter()
            .filter(|span| {
                let link = span.link.as_deref().unwrap_or_default();
                let mail = link.strip_prefix("mailto:");
                assert!(mail.is_none_or(|to| to == span.text), "{span:?}");
                mail.is_some()
            })
            .map(|span| span.text)
            .collect()
    }

    #[test]
    fn links_email_addresses() {
        assert_eq!(
            plain("Tips &amp; ads: Ads@Example.co.uk. Thanks @ada_b"),
            Some(FeedText::rich([
                "Tips & ads: ".into(),
                FeedSpan::new("Ads@Example.co.uk").link("mailto:Ads@Example.co.uk"),
                ". Thanks ".into(),
                FeedSpan::new("@ada_b").link("https://x.com/ada_b"),
            ]))
        );
        for (raw, addresses) in [
            ("me@example.com", vec!["me@example.com"]),
            (
                "(a.b+c_d-e@mail.example.com)",
                vec!["a.b+c_d-e@mail.example.com"],
            ),
            (
                "a@example.com,b@example.org",
                vec!["a@example.com", "b@example.org"],
            ),
            ("Email:me@example.com...", vec!["me@example.com"]),
            (
                "PR/ads@example.com|me@example.com-",
                vec!["ads@example.com", "me@example.com"],
            ),
            (
                "&lt;me@example.com&gt; &amp;you@example.com",
                vec!["me@example.com", "you@example.com"],
            ),
            ("Write...me@example.com: thanks", vec!["me@example.com"]),
            ("連絡先me@example.comまで", vec!["me@example.com"]),
            ("📧me@example.com", vec!["me@example.com"]),
        ] {
            assert_eq!(mailed(raw), addresses, "{raw}");
        }
    }

    #[test]
    fn leaves_what_is_no_email_address_alone() {
        for raw in [
            "@ada@example.social",
            "@ada.b@example.social",
            "git@example.com:ada/notes",
            "me@example.com@example.org",
            "éme@example.com",
            "me@example.comé",
            "me@example.com_x",
            "a..@example.com",
            "me@-example.com",
            "me@ example.com",
            "me@example..com",
            "me@example.com2",
        ] {
            assert_eq!(mailed(raw), Vec::<String>::new(), "{raw}");
        }
        let long = format!("{}@example.com", "a".repeat(65));
        assert_eq!(mailed(&long), Vec::<String>::new());
    }

    #[test]
    fn links_only_the_email_addresses_of_unescaped_text() {
        assert_eq!(with_emails("London &amp; @ada"), "London &amp; @ada".into());
        assert_eq!(
            with_emails("📍 me@example.com, UK"),
            FeedText::rich([
                "📍 ".into(),
                FeedSpan::new("me@example.com").link("mailto:me@example.com"),
                ", UK".into(),
            ])
        );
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
