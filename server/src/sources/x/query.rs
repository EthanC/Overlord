//! The `x_search` query builder: the form's fields, the search string X gets,
//! made from them ([`QueryConfig::compose`]), and the fields read back from a
//! search string as typed ([`parse`]).
//!
//! The operators are those of X's search box, as listed in
//! <https://github.com/igorbrigadir/twitter-advanced-search>. Most fields map
//! to one of them. "All of these words" is passed on as typed, so it holds
//! anything the other fields cannot (any operator, brackets, `OR`), and every
//! search can be shown in the builder.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::sources::{ConfigField, TermsJoin};

/// The longest search sent to X, in characters.
pub const MAX_QUERY: usize = 500;

/// The most characters of a text field that takes many terms: past the
/// search's own limit, so that a long one is reported by the search's count.
const MAX_TERMS: u32 = 2000;
/// How deep bracketed groups are read when a search is read back into the
/// fields ([`parse`]). A group nested deeper stays in the words as typed.
const MAX_NESTING: u32 = 8;
/// The largest engagement count a field takes.
const MAX_COUNT: u64 = 10_000_000;

const WORDS: &str = "Words";
const ACCOUNTS: &str = "Accounts";
const POST_TYPE: &str = "Post type";
const MEDIA: &str = "Media and links";
const ENGAGEMENT: &str = "Engagement";
const DATE_PLACE: &str = "Date and place";

/// Languages offered, by X's `lang:` code: the languages X detects, then its
/// codes for posts without a language of their own.
const LANGUAGES: &[(&str, &str)] = &[
    ("any", "Any language"),
    ("am", "Amharic"),
    ("ar", "Arabic"),
    ("hy", "Armenian"),
    ("bn", "Bengali"),
    ("bg", "Bulgarian"),
    ("my", "Burmese"),
    ("ca", "Catalan"),
    ("zh", "Chinese"),
    ("cs", "Czech"),
    ("da", "Danish"),
    ("dv", "Divehi"),
    ("nl", "Dutch"),
    ("en", "English"),
    ("et", "Estonian"),
    ("fi", "Finnish"),
    ("fr", "French"),
    ("ka", "Georgian"),
    ("de", "German"),
    ("el", "Greek"),
    ("gu", "Gujarati"),
    ("ht", "Haitian Creole"),
    ("iw", "Hebrew"),
    ("hi", "Hindi"),
    ("hu", "Hungarian"),
    ("is", "Icelandic"),
    ("in", "Indonesian"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("kn", "Kannada"),
    ("km", "Khmer"),
    ("ko", "Korean"),
    ("lo", "Lao"),
    ("lv", "Latvian"),
    ("lt", "Lithuanian"),
    ("ml", "Malayalam"),
    ("ne", "Nepali"),
    ("no", "Norwegian"),
    ("or", "Odia"),
    ("fa", "Persian"),
    ("pl", "Polish"),
    ("pt", "Portuguese"),
    ("pa", "Punjabi"),
    ("ro", "Romanian"),
    ("ru", "Russian"),
    ("si", "Sinhala"),
    ("sk", "Slovak"),
    ("sl", "Slovenian"),
    ("es", "Spanish"),
    ("sv", "Swedish"),
    ("tl", "Tagalog"),
    ("ta", "Tamil"),
    ("te", "Telugu"),
    ("th", "Thai"),
    ("bo", "Tibetan"),
    ("tr", "Turkish"),
    ("uk", "Ukrainian"),
    ("ur", "Urdu"),
    ("vi", "Vietnamese"),
    ("und", "Undetermined"),
    ("qam", "Only mentions"),
    ("qct", "Only cashtags"),
    ("qht", "Only hashtags"),
    ("qme", "Only media links"),
    ("qst", "Very short text"),
    ("zxx", "Only media or a card, no text"),
];

/// The form: one field per search filter, in sections.
pub fn fields() -> Vec<ConfigField> {
    // One line per count: posts with at least `min` and at most `max` of it.
    let min = |key, row| {
        ConfigField::integer(key, "Minimum", 1, MAX_COUNT as i64)
            .group(ENGAGEMENT)
            .row(row)
    };
    let max = |key, row, min| {
        ConfigField::integer(key, "Maximum", 0, MAX_COUNT as i64 - 1)
            .group(ENGAGEMENT)
            .row(row)
            .at_least(min)
    };
    vec![
        ConfigField::terms("all_words", "All of these words", TermsJoin::All)
            .group(WORDS)
            .max_length(MAX_TERMS)
            .placeholder("rust")
            .help("Passed on as typed: X's search operators, brackets and OR work here too."),
        ConfigField::text("exact_phrase", "This exact phrase")
            .group(WORDS)
            .placeholder("state of the art"),
        ConfigField::terms("any_words", "Any of these words", TermsJoin::Any)
            .group(WORDS)
            .max_length(MAX_TERMS)
            .placeholder("tokio")
            .help("Put a phrase in \"double quotes\" to keep it together."),
        ConfigField::text("none_words", "None of these words")
            .group(WORDS)
            .max_length(MAX_TERMS)
            .placeholder("giveaway \"follow back\""),
        ConfigField::terms("hashtags", "Any of these hashtags", TermsJoin::Any)
            .group(WORDS)
            .prefix("#")
            .placeholder("#rustlang"),
        ConfigField::select("language", "Language", LANGUAGES)
            .group(WORDS)
            .default("any")
            .help("X detects a post's language itself, and not always rightly."),
        ConfigField::terms(
            "from_accounts",
            "From any of these accounts",
            TermsJoin::Any,
        )
        .group(ACCOUNTS)
        .prefix("@")
        .placeholder("@NASA"),
        ConfigField::terms(
            "to_accounts",
            "Replying to any of these accounts",
            TermsJoin::Any,
        )
        .group(ACCOUNTS)
        .prefix("@")
        .placeholder("@NASA"),
        ConfigField::terms(
            "mentioning",
            "Mentioning any of these accounts",
            TermsJoin::Any,
        )
        .group(ACCOUNTS)
        .prefix("@")
        .placeholder("@NASA"),
        ConfigField::text("list", "From members of a list")
            .group(ACCOUNTS)
            .max_length(100)
            .placeholder("715919216927322112")
            .help("The number at the end of the list's link; the list must be public."),
        ConfigField::select(
            "account_type",
            "Account type",
            &[
                ("any", "Any account"),
                ("verified", "Verified"),
                ("premium", "X Premium subscribers"),
            ],
        )
        .group(ACCOUNTS)
        .default("any"),
        ConfigField::boolean("following", "Only accounts I follow")
            .group(ACCOUNTS)
            .default(false)
            .help("Those the account Overlord reads X with follows."),
        ConfigField::select(
            "replies",
            "Replies",
            &[
                ("any", "Show replies"),
                ("only", "Only replies"),
                ("threads", "Only threads (replies to oneself)"),
                ("exclude", "Hide replies"),
            ],
        )
        .group(POST_TYPE)
        .default("any"),
        ConfigField::select(
            "reposts",
            "Reposts",
            &[
                ("exclude", "Hide reposts"),
                ("include", "Show reposts"),
                ("only", "Only reposts"),
            ],
        )
        .group(POST_TYPE)
        .default("exclude")
        .help("X finds only the reposts of the last week or so."),
        ConfigField::select(
            "quotes",
            "Quote posts",
            &[
                ("any", "Show quote posts"),
                ("only", "Only quote posts"),
                ("exclude", "Hide quote posts"),
            ],
        )
        .group(POST_TYPE)
        .default("any"),
        ConfigField::select(
            "media",
            "Media",
            &[
                ("any", "With or without media"),
                ("media", "With any media"),
                ("images", "With images"),
                ("videos", "With videos"),
                ("gifs", "With GIFs"),
                ("none", "Without media"),
            ],
        )
        .group(MEDIA)
        .default("any"),
        ConfigField::select(
            "links",
            "Links",
            &[
                ("any", "With or without links"),
                ("links", "With a link"),
                ("news", "With a link to a news site"),
                ("none", "Without links"),
            ],
        )
        .group(MEDIA)
        .default("any"),
        ConfigField::text("url", "Linking to")
            .group(MEDIA)
            .max_length(200)
            .placeholder("example.com")
            .help("A site's address, or part of a link."),
        ConfigField::boolean("safe", "Hide sensitive posts")
            .group(MEDIA)
            .default(false)
            .help("Leaves out posts marked as potentially sensitive."),
        ConfigField::select(
            "engagement",
            "Interactions",
            &[
                ("any", "With or without"),
                ("some", "With replies, likes or reposts"),
                ("none", "Without any"),
            ],
        )
        .group(ENGAGEMENT)
        .default("any"),
        min("min_replies", "Replies"),
        max("max_replies", "Replies", "min_replies"),
        min("min_likes", "Likes"),
        max("max_likes", "Likes", "min_likes"),
        min("min_reposts", "Reposts"),
        max("max_reposts", "Reposts", "min_reposts"),
        ConfigField::date("since", "Posted on or after")
            .group(DATE_PLACE)
            .help("From the start of the day, in UTC."),
        ConfigField::date("until", "Posted before")
            .group(DATE_PLACE)
            .help("Up to the start of the day, in UTC. The feed stops filling once it has passed."),
        ConfigField::text("within_time", "Posted in the last")
            .group(DATE_PLACE)
            .max_length(12)
            .placeholder("2d")
            .help("A number of days, hours, minutes or seconds: 2d, 3h, 30m, 45s."),
        ConfigField::text("near", "Near")
            .group(DATE_PLACE)
            .max_length(100)
            .placeholder("San Francisco")
            .help("Few posts say where they were written."),
        ConfigField::text("within", "Within")
            .group(DATE_PLACE)
            .max_length(20)
            .placeholder("10km")
            .help("How far from that place, in km or mi."),
    ]
}

/// The form's values. Every field is optional; selects left out mean their
/// default.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct QueryConfig {
    all_words: Option<String>,
    exact_phrase: Option<String>,
    any_words: Option<String>,
    none_words: Option<String>,
    hashtags: Option<String>,
    language: Option<String>,
    from_accounts: Option<String>,
    to_accounts: Option<String>,
    mentioning: Option<String>,
    list: Option<String>,
    account_type: Option<String>,
    following: bool,
    replies: Option<String>,
    reposts: Option<String>,
    quotes: Option<String>,
    media: Option<String>,
    links: Option<String>,
    url: Option<String>,
    safe: bool,
    engagement: Option<String>,
    min_replies: Option<u64>,
    min_likes: Option<u64>,
    min_reposts: Option<u64>,
    max_replies: Option<u64>,
    max_likes: Option<u64>,
    max_reposts: Option<u64>,
    since: Option<String>,
    until: Option<String>,
    within_time: Option<String>,
    near: Option<String>,
    within: Option<String>,
}

impl QueryConfig {
    /// The search string for X, or what is wrong with the fields.
    pub fn build(&self) -> Result<String, String> {
        let query = self.compose()?;
        if query.is_empty() {
            return Err("Fill in at least one field of the search".into());
        }
        let length = query.chars().count();
        if length > MAX_QUERY {
            return Err(format!(
                "The search is {length} characters long, operators included; \
                 X takes at most {MAX_QUERY}"
            ));
        }
        Ok(query)
    }

    /// The search string the fields make, whatever its length (empty when
    /// nothing is filled in). Choices left at their default add nothing.
    pub fn compose(&self) -> Result<String, String> {
        let mut parts: Vec<String> = Vec::new();
        let text = |value: &Option<String>| {
            value
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let choice = |value: &Option<String>| value.clone().unwrap_or_default();

        parts.extend(text(&self.all_words));
        if let Some(phrase) = text(&self.exact_phrase) {
            let phrase = unquoted(&phrase);
            if !phrase.is_empty() {
                parts.push(format!("\"{phrase}\""));
            }
        }
        if let Some(words) = text(&self.any_words) {
            parts.extend(any_of(terms(&words)));
        }
        if let Some(words) = text(&self.none_words) {
            parts.extend(terms(&words).into_iter().map(|term| format!("-{term}")));
        }
        if let Some(tags) = text(&self.hashtags) {
            parts.extend(any_of(hashtags(&tags)?));
        }
        match choice(&self.language).as_str() {
            "" | "any" => {}
            code => parts.push(format!("lang:{code}")),
        }

        for (value, label, operator) in [
            (&self.from_accounts, "From any of these accounts", "from:"),
            (
                &self.to_accounts,
                "Replying to any of these accounts",
                "to:",
            ),
            (&self.mentioning, "Mentioning any of these accounts", "@"),
        ] {
            if let Some(value) = text(value) {
                let handles = handles(label, &value)?;
                parts.extend(any_of(
                    handles.iter().map(|h| format!("{operator}{h}")).collect(),
                ));
            }
        }
        if let Some(list) = text(&self.list) {
            parts.push(format!("list:{}", list_id(&list)?));
        }
        match choice(&self.account_type).as_str() {
            "verified" => parts.push("filter:verified".into()),
            "premium" => parts.push("filter:blue_verified".into()),
            _ => {}
        }
        if self.following {
            parts.push("filter:follows".into());
        }

        match choice(&self.replies).as_str() {
            "only" => parts.push("filter:replies".into()),
            "threads" => parts.push("filter:self_threads".into()),
            "exclude" => parts.push("-filter:replies".into()),
            _ => {}
        }
        // X leaves reposts out unless asked.
        match choice(&self.reposts).as_str() {
            "include" => parts.push("include:nativeretweets".into()),
            "only" => parts.push("filter:nativeretweets".into()),
            _ => {}
        }
        match choice(&self.quotes).as_str() {
            "only" => parts.push("filter:quote".into()),
            "exclude" => parts.push("-filter:quote".into()),
            _ => {}
        }

        match choice(&self.media).as_str() {
            "media" => parts.push("filter:media".into()),
            "images" => parts.push("filter:images".into()),
            "videos" => parts.push("filter:videos".into()),
            "gifs" => parts.push("card_name:animated_gif".into()),
            "none" => parts.push("-filter:media".into()),
            _ => {}
        }
        match choice(&self.links).as_str() {
            "links" => parts.push("filter:links".into()),
            "news" => parts.push("filter:news".into()),
            "none" => parts.push("-filter:links".into()),
            _ => {}
        }
        if let Some(url) = text(&self.url) {
            parts.push(format!("url:{}", url_term(&url)?));
        }
        if self.safe {
            parts.push("filter:safe".into());
        }

        match choice(&self.engagement).as_str() {
            "some" => parts.push("filter:has_engagement".into()),
            "none" => parts.push("-filter:has_engagement".into()),
            _ => {}
        }
        // The schema keeps each maximum at least its minimum (`at_least`).
        let counts = [
            (self.min_replies, self.max_replies, "min_replies"),
            (self.min_likes, self.max_likes, "min_faves"),
            (self.min_reposts, self.max_reposts, "min_retweets"),
        ];
        for (min, _, operator) in counts {
            parts.extend(min.map(|min| format!("{operator}:{min}")));
        }
        // At most 499 likes: `-min_faves:500`, not 500 likes or more.
        for (_, max, operator) in counts {
            parts.extend(max.map(|max| format!("-{operator}:{}", max + 1)));
        }

        let since = text(&self.since)
            .map(|s| date("Posted on or after", &s))
            .transpose()?;
        let until = text(&self.until)
            .map(|s| date("Posted before", &s))
            .transpose()?;
        if let (Some(since), Some(until)) = (since, until)
            && since >= until
        {
            return Err("Posted before must be later than Posted on or after".into());
        }
        parts.extend(since.map(|d| format!("since:{d}")));
        parts.extend(until.map(|d| format!("until:{d}")));
        if let Some(span) = text(&self.within_time) {
            parts.push(format!("within_time:{}", time_span(&span)?));
        }

        let near = text(&self.near)
            .map(|s| unquoted(&s))
            .filter(|s| !s.is_empty());
        match (near, text(&self.within)) {
            (Some(near), within) => {
                parts.push(format!("near:\"{near}\""));
                if let Some(within) = within {
                    parts.push(format!("within:{}", radius(&within)?));
                }
            }
            (None, Some(_)) => return Err("Within needs a place in Near".into()),
            (None, None) => {}
        }

        Ok(parts.join(" "))
    }

    /// The words and phrases the search finds posts by, for marking them in
    /// a post's text (`Source::match_terms`): each word, phrase (without its
    /// quotes), `#hashtag`, `@mention` and `$CASHTAG` the search asks for, in
    /// its order, once each whatever its case. What it excludes (`-word`)
    /// and its operators (`from:`, `filter:`, `lang:`) say nothing of the
    /// text, so they are left out. Empty when the fields make no search.
    pub fn match_terms(&self) -> Vec<String> {
        let mut found = Vec::new();
        if let Ok(query) = self.compose() {
            collect_match_terms(&query, &mut found);
        }
        found
    }
}

/// Adds the terms of `text` (a search, or the inside of a bracketed group of
/// one) that a post's text may show. How its terms combine does not matter
/// here, so `OR` is skipped and every group read through; one nested deeper
/// than [`MAX_NESTING`] is left out, which also bounds the recursion.
fn collect_match_terms(text: &str, found: &mut Vec<String>) {
    for token in tokenize(text) {
        if encloses(&token) {
            collect_match_terms(&token[1..token.len() - 1], found);
        } else if let Some(term) = match_term(&token) {
            let lower = term.to_lowercase();
            if !found.iter().any(|known| known.to_lowercase() == lower) {
                found.push(term);
            }
        }
    }
}

/// What a post's text shows of one token of a search, if anything.
fn match_term(token: &str) -> Option<String> {
    if token == "OR" || token.starts_with(['-', '(']) || operator(token).is_some() {
        return None;
    }
    // A phrase's words, a space apart; a quote left open is read the same.
    let term = token
        .trim_start_matches('+')
        .replace('"', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    (!term.is_empty()).then_some(term)
}

/// The fields a search string sets: the reverse of [`QueryConfig::compose`].
/// Each term goes to the field that makes it; a term no other field takes,
/// or a second one for a field that takes one, goes to "All of these words"
/// as typed, so the search means what it did. A term typed again, in any
/// case, is read once: among a group's alternatives, the words and what the
/// search excludes.
pub fn parse(text: &str) -> Map<String, Value> {
    let mut parsed = Parsed::default();
    for term in units(text) {
        parsed.position += 1;
        match term {
            Term::One(token) => parsed.one(token),
            Term::Any(items) => parsed.any(items),
        }
    }
    parsed.finish()
}

/// A top-level term of a search: one token, or alternatives joined by `OR`.
#[derive(Debug)]
enum Term {
    One(String),
    Any(Vec<String>),
}

/// Splits a search at the spaces outside quotes and brackets. Curly quotes
/// count as straight ones.
fn tokenize(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let (mut depth, mut quoted) = (0u32, false);
    for c in text.chars() {
        match c {
            '"' | '“' | '”' => {
                quoted = !quoted;
                current.push('"');
            }
            '(' if !quoted => {
                depth += 1;
                current.push(c);
            }
            ')' if !quoted => {
                depth = depth.saturating_sub(1);
                current.push(c);
            }
            c if c.is_whitespace() && !quoted && depth == 0 => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// Whether `token` is one bracketed group to read: its `(` closes at its last
/// character, and nothing in it is nested deeper than [`MAX_NESTING`]. That
/// bounds [`expand`], which calls itself once per level: a search of nothing
/// but brackets would otherwise overflow the stack.
fn encloses(token: &str) -> bool {
    if !token.starts_with('(') || !token.ends_with(')') {
        return false;
    }
    let (mut depth, mut deepest, mut quoted) = (0u32, 0u32, false);
    let last = token.chars().count() - 1;
    for (i, c) in token.chars().enumerate() {
        match c {
            '"' => quoted = !quoted,
            '(' if !quoted => {
                depth += 1;
                deepest = deepest.max(depth);
            }
            ')' if !quoted => {
                depth = depth.saturating_sub(1);
                if depth == 0 && i != last {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0 && deepest <= MAX_NESTING
}

/// The terms of a search. `OR` binds the tokens beside it (X reads `a b OR c`
/// as `a (b OR c)`), and a bracketed group is read as the terms inside it
/// (one nested deeper than [`MAX_NESTING`] is a term as typed).
fn units(text: &str) -> Vec<Term> {
    let mut chains: Vec<Vec<String>> = Vec::new();
    let mut joining = false;
    for token in tokenize(text) {
        if token == "OR" {
            if joining || chains.is_empty() {
                // `OR` with nothing before it: kept as a word of its own.
                chains.push(vec![token]);
                joining = false;
            } else {
                joining = true;
            }
            continue;
        }
        match chains.last_mut() {
            Some(chain) if joining => chain.push(token),
            _ => chains.push(vec![token]),
        }
        joining = false;
    }
    if joining {
        chains.push(vec!["OR".into()]);
    }
    chains.into_iter().flat_map(chain_terms).collect()
}

fn chain_terms(chain: Vec<String>) -> Vec<Term> {
    if let [token] = chain.as_slice() {
        return expand(token);
    }
    let mut items = Vec::new();
    for token in &chain {
        match expand(token).as_mut_slice() {
            [Term::One(one)] => items.push(std::mem::take(one)),
            [Term::Any(any)] => items.append(any),
            // An alternative that is itself several terms: kept whole.
            _ => return vec![Term::One(format!("({})", chain.join(" OR ")))],
        }
    }
    vec![Term::Any(items)]
}

fn expand(token: &str) -> Vec<Term> {
    if encloses(token) {
        units(&token[1..token.len() - 1])
    } else {
        vec![Term::One(token.to_owned())]
    }
}

/// `key:value` with a key of letters and `_`, read case-insensitively.
fn operator(token: &str) -> Option<(String, &str)> {
    let (key, value) = token.split_once(':')?;
    let valid = !key.is_empty()
        && !value.is_empty()
        && key.chars().all(|c| c.is_ascii_alphabetic() || c == '_');
    valid.then(|| (key.to_ascii_lowercase(), value))
}

/// An account name, with or without its `@`.
fn handle(text: &str) -> Option<&str> {
    let name = text.strip_prefix('@').unwrap_or(text);
    let valid = (1..=15).contains(&name.len())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    valid.then_some(name)
}

fn is_hashtag(token: &str) -> bool {
    token.strip_prefix('#').is_some_and(|name| {
        !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
    })
}

/// A phrase in quotes, whole: `"a b"`.
fn phrase(token: &str) -> Option<&str> {
    let inner = token.strip_prefix('"')?.strip_suffix('"')?;
    (!inner.trim().is_empty() && !inner.contains('"')).then_some(inner)
}

/// A word or phrase that no operator or prefix gives a meaning of its own.
fn is_plain(token: &str) -> bool {
    phrase(token).is_some()
        || !(token.is_empty()
            || token == "OR"
            || token.starts_with(['-', '(', '#', '@', '"'])
            || operator(token).is_some())
}

#[derive(Default)]
struct Parsed {
    fields: Map<String, Value>,
    /// The term each field was set from, as typed, and its position.
    raws: HashMap<String, (usize, String)>,
    /// Terms for "All of these words", by their position in the search.
    all_words: Vec<(usize, String)>,
    /// The position of the term being read.
    position: usize,
    none_words: Vec<String>,
}

impl Parsed {
    /// Sets `key` from the term `raw`. The last term for a field wins and
    /// an earlier one goes to the words, as typed: compose puts the words
    /// first, so the search keeps its order and reads back the same.
    fn set(&mut self, key: &str, value: impl Into<Value>, raw: &str) {
        let term = (self.position, raw.to_owned());
        if let Some(earlier) = self.raws.insert(key.to_owned(), term) {
            self.all_words.push(earlier);
        }
        self.fields.insert(key.to_owned(), value.into());
    }

    /// Adds a term to "All of these words", as typed.
    fn word(&mut self, term: String) {
        self.all_words.push((self.position, term));
    }

    fn free(&self, key: &str) -> bool {
        !self.fields.contains_key(key)
    }

    fn any(&mut self, items: Vec<String>) {
        // An alternative given twice is one alternative, and one alone is a
        // term like any other.
        let mut items = unique(items);
        if items.len() == 1 {
            return self.one(items.remove(0));
        }
        let raw = format!("({})", items.join(" OR "));
        let accounts = |prefix: &str| -> Option<String> {
            items
                .iter()
                .map(|item| {
                    item.strip_prefix(prefix)
                        .and_then(handle)
                        .map(|h| format!("@{h}"))
                })
                .collect::<Option<Vec<_>>>()
                .map(|handles| handles.join(" "))
        };
        let field = if items.iter().all(|item| is_hashtag(item)) {
            Some(("hashtags", items.join(" ")))
        } else if let Some(handles) = accounts("from:") {
            Some(("from_accounts", handles))
        } else if let Some(handles) = accounts("to:") {
            Some(("to_accounts", handles))
        } else if let Some(handles) = accounts("@") {
            Some(("mentioning", handles))
        } else if items.iter().all(|item| is_plain(item)) {
            Some(("any_words", items.join(" ")))
        } else {
            None
        };
        match field {
            Some((key, value)) => self.set(key, value, &raw),
            None => self.word(raw),
        }
    }

    fn one(&mut self, token: String) {
        if let Some(negated) = token.strip_prefix('-').filter(|rest| !rest.is_empty()) {
            if let Some((key, value)) = operator(negated) {
                self.negated(&token, &key, value);
            } else if negated.starts_with(['(', '-']) {
                self.word(token);
            } else {
                self.none_words.push(negated.to_owned());
            }
        } else if let Some((key, value)) = operator(&token) {
            self.operator(&token, &key, value);
        } else if let Some(phrase) = phrase(&token) {
            self.set("exact_phrase", phrase, &token);
        } else if is_hashtag(&token) {
            self.set("hashtags", token.as_str(), &token);
        } else if let Some(name) = token.strip_prefix('@').and_then(handle) {
            self.set("mentioning", format!("@{name}"), &token);
        } else {
            self.word(token);
        }
    }

    fn negated(&mut self, token: &str, key: &str, value: &str) {
        let field = match (key, value) {
            ("filter", "replies") => Some(("replies", Value::from("exclude"))),
            ("filter", "quote") => Some(("quotes", "exclude".into())),
            ("filter", "media") => Some(("media", "none".into())),
            ("filter", "links") => Some(("links", "none".into())),
            ("filter", "nativeretweets") => Some(("reposts", "exclude".into())),
            ("filter", "has_engagement") => Some(("engagement", "none".into())),
            // Not `n` or more: at most `n - 1`.
            ("min_replies", _) => count(value).map(|n| ("max_replies", (n - 1).into())),
            ("min_faves", _) => count(value).map(|n| ("max_likes", (n - 1).into())),
            ("min_retweets", _) => count(value).map(|n| ("max_reposts", (n - 1).into())),
            _ => None,
        };
        match field {
            Some((key, value)) => self.set(key, value, token),
            None => self.word(token.to_owned()),
        }
    }

    fn operator(&mut self, token: &str, key: &str, value: &str) {
        let field = match key {
            "lang" if value != "any" && LANGUAGES.iter().any(|(code, _)| *code == value) => {
                Some(("language", Value::from(value)))
            }
            "from" => handle(value).map(|h| ("from_accounts", format!("@{h}").into())),
            "to" => handle(value).map(|h| ("to_accounts", format!("@{h}").into())),
            "list" if list_id(value).is_ok() => Some(("list", value.into())),
            "filter" => match value {
                "verified" => Some(("account_type", "verified".into())),
                "blue_verified" => Some(("account_type", "premium".into())),
                "follows" => Some(("following", true.into())),
                "replies" => Some(("replies", "only".into())),
                "self_threads" => Some(("replies", "threads".into())),
                "nativeretweets" => Some(("reposts", "only".into())),
                "quote" => Some(("quotes", "only".into())),
                "media" | "images" | "videos" => Some(("media", value.into())),
                "links" | "news" => Some(("links", value.into())),
                "safe" => Some(("safe", true.into())),
                "has_engagement" => Some(("engagement", "some".into())),
                _ => None,
            },
            "include" if value == "nativeretweets" => Some(("reposts", "include".into())),
            "card_name" if value == "animated_gif" => Some(("media", "gifs".into())),
            "url" if url_term(value).is_ok() => Some(("url", value.into())),
            "min_replies" => count(value).map(|n| ("min_replies", n.into())),
            "min_faves" => count(value).map(|n| ("min_likes", n.into())),
            "min_retweets" => count(value).map(|n| ("min_reposts", n.into())),
            "since" if date(key, value).is_ok() => Some(("since", value.into())),
            "until" if date(key, value).is_ok() => Some(("until", value.into())),
            "within_time" => time_span(value)
                .ok()
                .map(|span| ("within_time", span.into())),
            "near" if !unquoted(value).is_empty() => Some(("near", unquoted(value).into())),
            "within" => radius(value).ok().map(|r| ("within", r.into())),
            _ => None,
        };
        match field {
            Some((key, value)) => self.set(key, value, token),
            None => self.word(token.to_owned()),
        }
    }

    fn finish(mut self) -> Map<String, Value> {
        // A radius means nothing without its place.
        if self.free("near")
            && self.fields.remove("within").is_some()
            && let Some(term) = self.raws.remove("within")
        {
            self.all_words.push(term);
        }
        self.all_words.sort_by_key(|(position, _)| *position);
        // A term typed again adds nothing to a search: the words hold each
        // once, and none that a field was set from. `OR` and `AND` kept as
        // typed are no terms, and stay.
        let mut seen: HashSet<String> = self.raws.values().map(|(_, raw)| folded(raw)).collect();
        let all_words: Vec<String> = self
            .all_words
            .into_iter()
            .map(|(_, term)| term)
            .filter(|term| term == "OR" || term == "AND" || seen.insert(folded(term)))
            .collect();
        let none_words = unique(self.none_words);
        for (key, words) in [("all_words", all_words), ("none_words", none_words)] {
            if !words.is_empty() {
                self.fields.insert(key.into(), words.join(" ").into());
            }
        }
        self.fields
    }
}

/// A term as X compares it: without regard to case.
fn folded(term: &str) -> String {
    term.to_lowercase()
}

/// `terms` without those that repeat an earlier one, in any case.
fn unique(terms: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    terms
        .into_iter()
        .filter(|term| seen.insert(folded(term)))
        .collect()
}

fn count(text: &str) -> Option<u64> {
    text.parse::<u64>()
        .ok()
        .filter(|n| (1..=MAX_COUNT).contains(n))
}

/// `text` without double quotes (straight or curly), which would end the
/// phrase it goes into.
fn unquoted(text: &str) -> String {
    text.replace(['"', '“', '”'], "").trim().to_owned()
}

/// The terms of a list typed with spaces or commas between them. A phrase in
/// double quotes is one term and keeps its quotes; a leading `-` or `+` and a
/// bare `OR` are dropped, since the field says how its terms combine.
fn terms(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut flush = |current: &mut String| {
        let term = current.trim_start_matches(['-', '+']);
        if !term.is_empty() && term != "OR" && term != "\"\"" {
            out.push(term.to_owned());
        }
        current.clear();
    };
    for c in text.chars() {
        match c {
            '"' | '“' | '”' => {
                quoted = !quoted;
                current.push('"');
            }
            c if !quoted && (c.is_whitespace() || c == ',') => flush(&mut current),
            c => current.push(c),
        }
    }
    if quoted {
        current.push('"');
    }
    flush(&mut current);
    out
}

/// One term as it is, several as `(a OR b)`.
fn any_of(mut terms: Vec<String>) -> Option<String> {
    match terms.len() {
        0 => None,
        1 => terms.pop(),
        _ => Some(format!("({})", terms.join(" OR "))),
    }
}

fn split(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
}

fn hashtags(text: &str) -> Result<Vec<String>, String> {
    split(text)
        .map(|tag| {
            let name = tag.trim_start_matches('#');
            if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                Ok(format!("#{name}"))
            } else {
                Err(format!("\"{tag}\" is not a hashtag"))
            }
        })
        .collect()
}

/// Account names without their `@`.
fn handles(label: &str, text: &str) -> Result<Vec<String>, String> {
    split(text)
        .map(|name| {
            handle(name)
                .map(str::to_owned)
                .ok_or_else(|| format!("{label}: \"{name}\" is not an account name"))
        })
        .collect()
}

/// A list's id, also taken from its link, or an old `owner/slug` name.
fn list_id(text: &str) -> Result<String, String> {
    let id = text
        .rsplit_once("/lists/")
        .map_or(text, |(_, id)| id)
        .trim_matches('/');
    let valid = !id.is_empty()
        && id.split('/').count() <= 2
        && id.split('/').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        });
    if valid {
        Ok(id.to_owned())
    } else {
        Err("From members of a list must be the list's number or link".into())
    }
}

/// What `url:` takes: no scheme, and `_` for `-`, which X would read as "not".
fn url_term(text: &str) -> Result<String, String> {
    let url = text
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_end_matches('/');
    if url.is_empty()
        || url
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, '"' | '(' | ')'))
    {
        return Err("Linking to must be one address without spaces".into());
    }
    Ok(url.replace('-', "_"))
}

fn date(label: &str, text: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .ok()
        .filter(|_| text.len() == 10)
        .ok_or_else(|| format!("{label} must be a date like 2026-01-31"))
}

/// A span such as `2d`, `3h`, `30m` or `45s`.
fn time_span(text: &str) -> Result<String, String> {
    let span: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let span = span.to_ascii_lowercase();
    let valid = span.len() >= 2
        && span.ends_with(['d', 'h', 'm', 's'])
        && span[..span.len() - 1].parse::<u32>().is_ok_and(|n| n > 0);
    if valid {
        Ok(span)
    } else {
        Err("Posted in the last must be a span like 2d, 3h, 30m or 45s".into())
    }
}

/// A distance such as `10km` or `2.5 mi`.
fn radius(text: &str) -> Result<String, String> {
    let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let compact = compact.to_ascii_lowercase();
    let number = compact
        .strip_suffix("km")
        .or_else(|| compact.strip_suffix("mi"));
    match number {
        Some(n) if n.parse::<f64>().is_ok_and(|n| n.is_finite() && n > 0.0) => Ok(compact),
        _ => Err("Within must be a distance like 10km or 5mi".into()),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::sources::schema::normalize;

    fn config(value: Value) -> Result<QueryConfig, String> {
        let normalized = normalize(&fields(), &value)?;
        QueryConfig::deserialize(&normalized).map_err(|e| e.to_string())
    }

    /// Through the schema, as the API does it.
    fn build(value: Value) -> Result<String, String> {
        config(value)?.build()
    }

    fn compose(value: Value) -> Result<String, String> {
        config(value)?.compose()
    }

    fn parsed(text: &str) -> Value {
        Value::Object(parse(text))
    }

    /// The search that the fields `text` sets make.
    fn recomposed(text: &str) -> String {
        compose(parsed(text)).unwrap()
    }

    #[test]
    fn all_of_these_words_is_passed_on_as_typed() {
        assert_eq!(
            build(json!({ "all_words": " rust lang:en -filter:replies " })).unwrap(),
            "rust lang:en -filter:replies"
        );
    }

    #[test]
    fn words_combine_as_their_fields_say() {
        assert_eq!(
            build(json!({
                "all_words": "rust async",
                "exact_phrase": "\"state of the art\"",
                "any_words": "tokio, smol \"async std\"",
                "none_words": "giveaway -spam \"follow back\"",
                "hashtags": "rustlang #webdev",
                "language": "en",
            }))
            .unwrap(),
            "rust async \"state of the art\" (tokio OR smol OR \"async std\") \
             -giveaway -spam -\"follow back\" (#rustlang OR #webdev) lang:en"
        );
        assert_eq!(build(json!({ "any_words": "one" })).unwrap(), "one");
        assert_eq!(build(json!({ "any_words": "a OR b" })).unwrap(), "(a OR b)");
        assert_eq!(
            build(json!({ "any_words": "“curly quotes” x" })).unwrap(),
            "(\"curly quotes\" OR x)"
        );
    }

    #[test]
    fn accounts_become_operators() {
        assert_eq!(
            build(json!({
                "from_accounts": "@NASA, esa",
                "to_accounts": "nasa",
                "mentioning": "@cern @esa",
                "list": "https://x.com/i/lists/715919216927322112",
                "account_type": "premium",
                "following": true,
            }))
            .unwrap(),
            "(from:NASA OR from:esa) to:nasa (@cern OR @esa) list:715919216927322112 \
             filter:blue_verified filter:follows"
        );
        assert_eq!(
            build(json!({ "list": "esa/astronauts" })).unwrap(),
            "list:esa/astronauts"
        );
        assert!(build(json!({ "from_accounts": "not a/handle" })).is_err());
        assert!(build(json!({ "from_accounts": "a_name_that_is_too_long" })).is_err());
        assert!(build(json!({ "list": "a b" })).is_err());
    }

    #[test]
    fn choices_become_filters() {
        assert_eq!(
            build(json!({
                "all_words": "cat",
                "replies": "exclude",
                "reposts": "include",
                "quotes": "only",
                "media": "gifs",
                "links": "none",
                "url": "https://t-mobile.com/",
                "safe": true,
                "engagement": "some",
                "min_replies": 5,
                "min_likes": "100",
                "min_reposts": 10,
                "max_likes": 499,
            }))
            .unwrap(),
            "cat -filter:replies include:nativeretweets filter:quote card_name:animated_gif \
             -filter:links url:t_mobile.com filter:safe filter:has_engagement min_replies:5 \
             min_faves:100 min_retweets:10 -min_faves:500"
        );
        // The defaults add nothing.
        assert_eq!(build(json!({ "all_words": "cat" })).unwrap(), "cat");
        assert_eq!(
            build(json!({ "media": "images", "replies": "threads", "reposts": "only" })).unwrap(),
            "filter:self_threads filter:nativeretweets filter:images"
        );
        assert!(build(json!({ "all_words": "cat", "media": "audio" })).is_err());
        assert!(build(json!({ "all_words": "cat", "min_likes": 0 })).is_err());
        assert_eq!(
            build(
                json!({ "all_words": "cat", "max_likes": 0, "min_replies": 3, "max_replies": 3 })
            )
            .unwrap(),
            "cat min_replies:3 -min_replies:4 -min_faves:1"
        );
        assert_eq!(
            build(json!({ "all_words": "cat", "min_likes": 10, "max_likes": 9 })).unwrap_err(),
            "Likes: Maximum must be at least Minimum"
        );
        assert!(build(json!({ "url": "two words" })).is_err());
    }

    #[test]
    fn dates_and_places_are_checked() {
        assert_eq!(
            build(json!({
                "all_words": "fire",
                "since": "2026-01-31",
                "until": "2026-02-01",
                "within_time": "3H",
                "near": "\"The Hague\"",
                "within": "10 KM",
            }))
            .unwrap(),
            "fire since:2026-01-31 until:2026-02-01 within_time:3h near:\"The Hague\" within:10km"
        );
        for value in [
            json!({ "all_words": "x", "since": "2026-1-31" }),
            json!({ "all_words": "x", "since": "2026-02-30" }),
            json!({ "all_words": "x", "since": "yesterday" }),
            json!({ "all_words": "x", "since": "2026-02-01", "until": "2026-02-01" }),
            json!({ "all_words": "x", "within_time": "2w" }),
            json!({ "all_words": "x", "within_time": "0d" }),
            json!({ "all_words": "x", "within": "10km" }),
            json!({ "all_words": "x", "near": "Paris", "within": "far" }),
        ] {
            assert!(build(value.clone()).is_err(), "{value}");
        }
    }

    #[test]
    fn an_empty_or_overlong_search_is_refused() {
        assert!(build(json!({})).is_err());
        assert!(build(json!({ "exact_phrase": "\"\"" })).is_err());
        assert!(build(json!({ "all_words": "x ".repeat(249) + "x" })).is_ok());
        let long = json!({ "all_words": "x".repeat(400), "none_words": "y".repeat(200) });
        assert!(build(long.clone()).unwrap_err().contains("602"));
        // Composing has no limit: the form shows the count.
        assert_eq!(compose(long).unwrap().len(), 602);
        assert_eq!(compose(json!({})).unwrap(), "");
    }

    fn match_terms(value: Value) -> Vec<String> {
        config(value).unwrap().match_terms()
    }

    #[test]
    fn the_words_of_a_search_are_its_match_terms() {
        assert_eq!(
            match_terms(json!({
                "all_words": "rust async",
                "exact_phrase": "state of  the art",
                "any_words": "tokio, smol \"async std\"",
                "none_words": "giveaway \"follow back\"",
                "hashtags": "rustlang #webdev",
                "mentioning": "@cern esa",
                "language": "en",
            })),
            [
                "rust",
                "async",
                "state of the art",
                "tokio",
                "smol",
                "async std",
                "#rustlang",
                "#webdev",
                "@cern",
                "@esa"
            ]
        );
        // One term is no group, and a term is listed once whatever its case.
        assert_eq!(
            match_terms(json!({ "all_words": "Rust", "any_words": "rust" })),
            ["Rust"]
        );
    }

    #[test]
    fn operators_and_exclusions_are_no_match_terms() {
        assert_eq!(
            match_terms(json!({
                "all_words": "$TSLA (cat OR \"big dog\") -(fish OR bird) -spam from:nasa \
                              min_faves:10 url:example.com OR +exact ((deep OR deeper) owl)",
                "from_accounts": "@NASA",
                "to_accounts": "esa",
                "replies": "exclude",
                "media": "images",
                "min_likes": 5,
                "since": "2026-01-31",
            })),
            ["$TSLA", "cat", "big dog", "exact", "deep", "deeper", "owl"]
        );
        // A search of filters alone has nothing to show in a post's text.
        assert!(match_terms(json!({ "from_accounts": "nasa", "links": "news" })).is_empty());
        // Neither has a search the fields cannot make.
        assert!(match_terms(json!({ "all_words": "rust", "hashtags": "not/a/tag" })).is_empty());
        assert!(match_terms(json!({})).is_empty());
    }

    #[test]
    fn a_group_nested_too_deep_has_no_match_terms() {
        let deep = format!("{}cat{}", "(".repeat(9), ")".repeat(9));
        assert_eq!(
            match_terms(json!({ "all_words": format!("dog {deep}") })),
            ["dog"]
        );
        let brackets = "(".repeat(MAX_QUERY);
        assert!(match_terms(json!({ "all_words": brackets })).is_empty());
    }

    #[test]
    fn every_field_has_a_group() {
        assert!(fields().iter().all(|field| field.group.is_some()));
    }

    #[test]
    fn a_search_is_read_back_into_the_fields() {
        assert_eq!(
            parsed(
                "rust async \"state of the art\" (tokio OR smol OR \"async std\") -giveaway \
                 -\"follow back\" (#rustlang OR #webdev) lang:en (from:NASA OR from:esa) to:nasa \
                 @cern list:715919216927322112 filter:blue_verified filter:follows \
                 filter:self_threads include:nativeretweets filter:quote card_name:animated_gif \
                 -filter:links url:t_mobile.com filter:safe -filter:has_engagement min_replies:5 \
                 min_faves:100 min_retweets:10 -min_replies:50 -min_faves:1000 -min_retweets:20 \
                 since:2026-01-31 until:2026-02-01 within_time:2d near:\"The Hague\" within:10km"
            ),
            json!({
                "all_words": "rust async",
                "exact_phrase": "state of the art",
                "any_words": "tokio smol \"async std\"",
                "none_words": "giveaway \"follow back\"",
                "hashtags": "#rustlang #webdev",
                "language": "en",
                "from_accounts": "@NASA @esa",
                "to_accounts": "@nasa",
                "mentioning": "@cern",
                "list": "715919216927322112",
                "account_type": "premium",
                "following": true,
                "replies": "threads",
                "reposts": "include",
                "quotes": "only",
                "media": "gifs",
                "links": "none",
                "url": "t_mobile.com",
                "safe": true,
                "engagement": "none",
                "min_replies": 5,
                "min_likes": 100,
                "min_reposts": 10,
                "max_replies": 49,
                "max_likes": 999,
                "max_reposts": 19,
                "since": "2026-01-31",
                "until": "2026-02-01",
                "within_time": "2d",
                "near": "The Hague",
                "within": "10km",
            })
        );
    }

    #[test]
    fn what_no_other_field_takes_goes_to_all_of_these_words() {
        assert_eq!(
            parsed(
                "(\"SHGames\" OR \"Sledgehammer Games\") lang:en -filter:replies \
                 since_time:1561720321 -(a OR b) (c OR -d) source:tweetdeck lang:xx"
            ),
            json!({
                "any_words": "\"SHGames\" \"Sledgehammer Games\"",
                "language": "en",
                "replies": "exclude",
                "all_words": "since_time:1561720321 -(a OR b) (c OR -d) source:tweetdeck lang:xx",
            })
        );
        // A field that takes one value takes the last; the others stay words.
        assert_eq!(
            parsed("from:ada from:bob lang:en lang:fr filter:images filter:videos"),
            json!({
                "from_accounts": "@bob",
                "language": "fr",
                "media": "videos",
                "all_words": "from:ada lang:en filter:images",
            })
        );
        // A radius without a place, and dates X would not read.
        assert_eq!(
            parsed("x within:10km"),
            json!({ "all_words": "x within:10km" })
        );
        assert_eq!(
            parsed("since:2026-02-30 since:yesterday"),
            json!({ "all_words": "since:2026-02-30 since:yesterday" })
        );
    }

    #[test]
    fn or_binds_its_neighbours_into_one_group() {
        assert_eq!(
            parsed("a OR b c"),
            json!({ "any_words": "a b", "all_words": "c" })
        );
        assert_eq!(
            parsed("(a OR b) OR \"c d\""),
            json!({ "any_words": "a b \"c d\"" })
        );
        assert_eq!(
            parsed("from:a OR from:b"),
            json!({ "from_accounts": "@a @b" })
        );
        // Brackets without OR are only words.
        assert_eq!(parsed("(nasa esa)"), json!({ "all_words": "nasa esa" }));
        // An alternative that is several terms keeps the group whole.
        assert_eq!(parsed("a OR (b c)"), json!({ "all_words": "(a OR (b c))" }));
        assert_eq!(parsed("OR x OR"), json!({ "all_words": "OR x OR" }));
    }

    #[test]
    fn groups_nested_too_deep_are_kept_as_typed() {
        let nested = |levels: usize| format!("{}a OR b{}", "(".repeat(levels), ")".repeat(levels));
        let limit = MAX_NESTING as usize;
        assert_eq!(parsed(&nested(limit)), json!({ "any_words": "a b" }));

        let deeper = nested(limit + 1);
        assert_eq!(parsed(&deeper), json!({ "all_words": deeper }));
        assert_eq!(recomposed(&deeper), deeper);
        // Only the group that is too deep: its neighbours are read as usual.
        assert_eq!(
            parsed(&format!("lang:en {deeper} (c OR d)")),
            json!({ "language": "en", "all_words": deeper, "any_words": "c d" })
        );

        // However deep: reading a group must not recurse once per level.
        let abyss = nested(100_000);
        assert_eq!(parsed(&abyss), json!({ "all_words": abyss }));
    }

    #[test]
    fn single_terms_take_their_fields_last_one_first() {
        assert_eq!(
            parsed("#a #b @c @d \"one\" \"two\" “curly words” +exact $TWTR -#no"),
            json!({
                "hashtags": "#b",
                "mentioning": "@d",
                "exact_phrase": "curly words",
                "all_words": "#a @c \"one\" \"two\" +exact $TWTR",
                "none_words": "#no",
            })
        );
    }

    #[test]
    fn a_term_typed_again_is_read_once() {
        // The words, in any case: the first keeps its place and its spelling.
        assert_eq!(
            parsed("Rust async rust RUST"),
            json!({ "all_words": "Rust async" })
        );
        // A group's alternatives; one left alone is a term like any other.
        assert_eq!(parsed("(a OR b OR A)"), json!({ "any_words": "a b" }));
        assert_eq!(parsed("(a OR a)"), json!({ "all_words": "a" }));
        assert_eq!(parsed("(#x OR #X)"), json!({ "hashtags": "#x" }));
        assert_eq!(
            parsed("from:a OR from:A OR from:b"),
            json!({ "from_accounts": "@a @b" })
        );
        // The term a field was set from, typed before it or after.
        assert_eq!(parsed("#a #a"), json!({ "hashtags": "#a" }));
        assert_eq!(
            parsed("#a #b #a"),
            json!({ "hashtags": "#a", "all_words": "#b" })
        );
        assert_eq!(
            parsed("lang:en rust lang:en"),
            json!({ "language": "en", "all_words": "rust" })
        );
        assert_eq!(parsed("\"one\" \"One\""), json!({ "exact_phrase": "One" }));
        assert_eq!(
            parsed("(a OR b) x (a OR b)"),
            json!({ "any_words": "a b", "all_words": "x" })
        );
        // What the search excludes.
        assert_eq!(
            parsed("x -spam -Spam -\"follow back\" -spam"),
            json!({ "all_words": "x", "none_words": "spam \"follow back\"" })
        );

        // A term that means something else where it stands again is no repeat.
        assert_eq!(
            parsed("rust (rust OR tokio)"),
            json!({ "all_words": "rust", "any_words": "rust tokio" })
        );
        assert_eq!(
            parsed("from:a (from:a OR from:b)"),
            json!({ "all_words": "from:a", "from_accounts": "@a @b" })
        );
        assert_eq!(
            parsed("rust -rust"),
            json!({ "all_words": "rust", "none_words": "rust" })
        );
        // Nor is what is no term.
        assert_eq!(
            parsed("cat AND dog AND bird"),
            json!({ "all_words": "cat AND dog AND bird" })
        );

        assert_eq!(
            recomposed("rust Rust (a OR a) #x #x -no -no"),
            "rust a -no #x"
        );
    }

    #[test]
    fn the_fields_make_the_search_they_were_read_from() {
        for text in [
            "rust lang:en -filter:replies",
            "rust async \"state of the art\" (tokio OR smol) -giveaway (#rustlang OR #webdev) \
             lang:en (from:NASA OR from:esa) filter:verified filter:replies \
             filter:nativeretweets -filter:quote filter:media filter:news min_faves:100 \
             -min_faves:500 since:2026-01-31 within_time:2d near:\"The Hague\" within:10km",
            "(\"SHGames\" OR \"Sledgehammer Games\") since_time:1561720321 -(a OR b) (c OR -d)",
            "a OR (b c) from:x from:y \"p\" \"q\" #a #b",
        ] {
            let once = recomposed(text);
            assert_eq!(recomposed(&once), once, "{text}");
        }
        assert_eq!(
            recomposed("lang:en rust -filter:replies"),
            "rust lang:en -filter:replies"
        );
        assert_eq!(recomposed(""), "");
        assert_eq!(parsed("   "), json!({}));
    }
}
