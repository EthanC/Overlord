//! Source configuration schema: field definitions (rendered as a form by the
//! web app) and server-side validation/normalization.

use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

/// One configuration field of a source.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ConfigField {
    /// Key in the config object.
    pub key: String,
    pub label: String,
    pub help: Option<String>,
    pub required: bool,
    /// Value used when the field is omitted.
    pub default: Option<Value>,
    /// Heading of the section the field belongs to. Neighbouring fields with
    /// the same group form one collapsible section of the form.
    pub group: Option<String>,
    /// Heading of the line the field shares with its neighbours of the same
    /// row (in the same group): they show side by side under it, each under
    /// its own `label` ("Replies": "Minimum", "Maximum").
    pub row: Option<String>,
    pub input: FieldInput,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum FieldInput {
    Text {
        placeholder: Option<String>,
        multiline: bool,
        max_length: Option<u32>,
    },
    Number {
        min: Option<f64>,
        max: Option<f64>,
        step: Option<f64>,
        integer: bool,
        /// Shown as a slider between `min` and `max` instead of a number box.
        slider: bool,
        /// The key of a number field this one must not be below when both are
        /// set (a maximum's minimum).
        at_least: Option<String>,
        /// What 0 means, when it means something other than a number ("Auto").
        /// The field then takes 0 whatever its `min`, and a slider has it as
        /// its first position, one step below `min`, shown as this label.
        zero: Option<String>,
    },
    Boolean,
    /// A calendar date, picked from a calendar and stored as `YYYY-MM-DD`.
    Date,
    Select {
        options: Vec<SelectOption>,
    },
    /// Text that is a list of terms (words, phrases in double quotes, bracketed
    /// groups), separated by spaces or commas outside quotes and brackets. The
    /// form edits it one term at a time, showing `join` between the terms; the
    /// value stays one string, the terms joined by spaces.
    Terms {
        placeholder: Option<String>,
        max_length: Option<u32>,
        join: TermsJoin,
        /// Put before every term that lacks it as it is added (`@` for account
        /// names), so the terms read alike.
        prefix: Option<String>,
    },
}

/// How the terms of a [`FieldInput::Terms`] field combine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum TermsJoin {
    /// Any of them (shown with `OR` between them).
    Any,
    /// All of them (shown with `AND` between them).
    All,
}

#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
}

impl ConfigField {
    fn new(key: &str, label: &str, input: FieldInput) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            help: None,
            required: false,
            default: None,
            group: None,
            row: None,
            input,
        }
    }

    pub fn text(key: &str, label: &str) -> Self {
        Self::new(
            key,
            label,
            FieldInput::Text {
                placeholder: None,
                multiline: false,
                max_length: Some(500),
            },
        )
    }

    /// A list of terms, edited one at a time; see [`FieldInput::Terms`].
    pub fn terms(key: &str, label: &str, join: TermsJoin) -> Self {
        Self::new(
            key,
            label,
            FieldInput::Terms {
                placeholder: None,
                max_length: Some(500),
                join,
                prefix: None,
            },
        )
    }

    pub fn integer(key: &str, label: &str, min: i64, max: i64) -> Self {
        Self::new(
            key,
            label,
            FieldInput::Number {
                min: Some(min as f64),
                max: Some(max as f64),
                step: Some(1.0),
                integer: true,
                slider: false,
                at_least: None,
                zero: None,
            },
        )
    }

    pub fn number(key: &str, label: &str) -> Self {
        Self::new(
            key,
            label,
            FieldInput::Number {
                min: None,
                max: None,
                step: None,
                integer: false,
                slider: false,
                at_least: None,
                zero: None,
            },
        )
    }

    /// A calendar date, picked from a calendar; stored as `YYYY-MM-DD`.
    pub fn date(key: &str, label: &str) -> Self {
        Self::new(key, label, FieldInput::Date)
    }

    pub fn boolean(key: &str, label: &str) -> Self {
        Self::new(key, label, FieldInput::Boolean)
    }

    /// `options` are `(value, label)` pairs.
    pub fn select(key: &str, label: &str, options: &[(&str, &str)]) -> Self {
        let options = options
            .iter()
            .map(|(v, l)| SelectOption {
                value: (*v).into(),
                label: (*l).into(),
            })
            .collect();
        Self::new(key, label, FieldInput::Select { options })
    }

    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    pub fn help(mut self, help: &str) -> Self {
        self.help = Some(help.into());
        self
    }

    pub fn default(mut self, value: impl Into<Value>) -> Self {
        self.default = Some(value.into());
        self
    }

    /// Shows a number field as a slider (it needs a `min` and a `max`).
    pub fn slider(mut self) -> Self {
        if let FieldInput::Number { slider, .. } = &mut self.input {
            *slider = true;
        }
        self
    }

    /// A number field that must not be below the number field `key` when both
    /// are set (a maximum's minimum).
    pub fn at_least(mut self, key: &str) -> Self {
        if let FieldInput::Number { at_least, .. } = &mut self.input {
            *at_least = Some(key.into());
        }
        self
    }

    /// Gives a number field's 0 a meaning of its own, shown as `label`
    /// ("Auto"): 0 is then allowed below the field's `min`, and is a slider's
    /// first position.
    pub fn zero(mut self, label: &str) -> Self {
        if let FieldInput::Number { zero, .. } = &mut self.input {
            *zero = Some(label.into());
        }
        self
    }

    /// The step of a number field's control (its arrows, or its slider).
    pub fn step(mut self, size: f64) -> Self {
        if let FieldInput::Number { step, .. } = &mut self.input {
            *step = Some(size);
        }
        self
    }

    /// Puts the field in a section of the form, headed `group`.
    pub fn group(mut self, group: &str) -> Self {
        self.group = Some(group.into());
        self
    }

    /// Puts the field on a line headed `row`, beside its neighbours of the
    /// same row.
    pub fn row(mut self, row: &str) -> Self {
        self.row = Some(row.into());
        self
    }

    /// The field's name in messages: its row and its label.
    pub fn name(&self) -> String {
        match &self.row {
            Some(row) => format!("{row}: {}", self.label),
            None => self.label.clone(),
        }
    }

    pub fn placeholder(mut self, text: &str) -> Self {
        if let FieldInput::Text { placeholder, .. } | FieldInput::Terms { placeholder, .. } =
            &mut self.input
        {
            *placeholder = Some(text.into());
        }
        self
    }

    pub fn multiline(mut self) -> Self {
        if let FieldInput::Text { multiline, .. } = &mut self.input {
            *multiline = true;
        }
        self
    }

    /// The prefix every term of a terms field gets (see [`FieldInput::Terms`]).
    pub fn prefix(mut self, text: &str) -> Self {
        if let FieldInput::Terms { prefix, .. } = &mut self.input {
            *prefix = Some(text.into());
        }
        self
    }

    pub fn max_length(mut self, max: u32) -> Self {
        if let FieldInput::Text { max_length, .. } | FieldInput::Terms { max_length, .. } =
            &mut self.input
        {
            *max_length = Some(max);
        }
        self
    }
}

/// Source and widget-kind ids: lowercase ASCII, digits, `-` and `_`, starting
/// with a letter, at most 64 characters.
pub fn is_valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    matches!(chars.next(), Some('a'..='z'))
        && id.len() <= 64
        && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '-' | '_'))
}

/// Validates `input` against `fields` and returns the normalized config:
/// defaults applied, strings trimmed, empty optional values and unknown keys
/// dropped. Normalization keeps equal configurations byte-identical, which lets
/// widgets with the same configuration share one feed.
pub fn normalize(fields: &[ConfigField], input: &Value) -> Result<Value, String> {
    let empty = Map::new();
    let object = match input {
        Value::Object(map) => map,
        Value::Null => &empty,
        _ => return Err("config must be an object".into()),
    };

    let mut out = Map::new();
    for field in fields {
        let raw = match object.get(&field.key) {
            None | Some(Value::Null) => field.default.as_ref(),
            Some(Value::String(s)) if s.trim().is_empty() => field.default.as_ref(),
            Some(v) => Some(v),
        };
        let Some(raw) = raw else {
            if field.required {
                return Err(format!("{} is required", field.name()));
            }
            continue;
        };
        out.insert(field.key.clone(), normalize_value(field, raw)?);
    }
    check_ranges(fields, &out)?;
    Ok(Value::Object(out))
}

/// Refuses a number field below the field it must be at least (`at_least`).
fn check_ranges(fields: &[ConfigField], values: &Map<String, Value>) -> Result<(), String> {
    for field in fields {
        let FieldInput::Number {
            at_least: Some(other),
            ..
        } = &field.input
        else {
            continue;
        };
        let number = |key: &str| values.get(key).and_then(Value::as_f64);
        if let (Some(value), Some(floor)) = (number(&field.key), number(other))
            && value < floor
        {
            return Err(range_message(
                field,
                fields.iter().find(|f| &f.key == other),
            ));
        }
    }
    Ok(())
}

/// "Likes: Maximum must be at least Minimum", naming the other field by its
/// label alone when both share a row.
fn range_message(field: &ConfigField, other: Option<&ConfigField>) -> String {
    let other = match other {
        Some(other) if other.row.is_some() && other.row == field.row => other.label.clone(),
        Some(other) => other.name(),
        None => "its minimum".into(),
    };
    format!("{} must be at least {other}", field.name())
}

fn normalize_value(field: &ConfigField, raw: &Value) -> Result<Value, String> {
    let label = &field.name();
    match &field.input {
        FieldInput::Text { max_length, .. } | FieldInput::Terms { max_length, .. } => {
            let Value::String(s) = raw else {
                return Err(format!("{label} must be text"));
            };
            let s = s.trim();
            if let Some(max) = max_length
                && s.chars().count() > *max as usize
            {
                return Err(format!("{label} must be at most {max} characters"));
            }
            // A list of terms holds each term once.
            let unique = match &field.input {
                FieldInput::Terms { join, prefix, .. } => unique_terms(s, *join, prefix.as_deref()),
                _ => None,
            };
            Ok(Value::String(unique.unwrap_or_else(|| s.to_owned())))
        }
        FieldInput::Number {
            min,
            max,
            integer,
            zero,
            ..
        } => {
            let n = match raw {
                Value::Number(n) => n.as_f64(),
                Value::String(s) => s.trim().parse::<f64>().ok(),
                _ => None,
            }
            .filter(|n| n.is_finite())
            .ok_or_else(|| format!("{label} must be a number"))?;
            if *integer && n.fract() != 0.0 {
                return Err(format!("{label} must be a whole number"));
            }
            // A 0 with a meaning of its own stands outside the range.
            let outside = zero.is_some() && n == 0.0;
            if let Some(min) = min
                && n < *min
                && !outside
            {
                return Err(format!("{label} must be at least {min}"));
            }
            if let Some(max) = max
                && n > *max
            {
                return Err(format!("{label} must be at most {max}"));
            }
            Ok(if *integer {
                Value::from(n as i64)
            } else {
                Value::from(n)
            })
        }
        FieldInput::Date => {
            let Value::String(s) = raw else {
                return Err(format!("{label} must be a date"));
            };
            let s = s.trim();
            if s.len() == 10 && chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok() {
                Ok(Value::String(s.to_owned()))
            } else {
                Err(format!("{label} must be a date like 2026-01-31"))
            }
        }
        FieldInput::Boolean => match raw {
            Value::Bool(b) => Ok(Value::Bool(*b)),
            _ => Err(format!("{label} must be true or false")),
        },
        FieldInput::Select { options } => {
            let Value::String(s) = raw else {
                return Err(format!("{label} must be text"));
            };
            if options.iter().any(|o| &o.value == s) {
                Ok(Value::String(s.clone()))
            } else {
                Err(format!("{label} has an invalid value"))
            }
        }
    }
}

/// The terms of a [`FieldInput::Terms`] value, split as the form splits them
/// (`splitTerms` in `web/src/lib/components/terms.ts`): at the spaces and
/// commas outside double quotes and brackets. Curly quotes count as straight
/// ones, and a quote left open is closed.
fn split_terms(text: &str) -> Vec<String> {
    let mut terms = Vec::new();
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
            c if !quoted && depth == 0 && (c == ',' || c.is_whitespace()) => {
                if !current.is_empty() {
                    terms.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if quoted {
        current.push('"');
    }
    if !current.is_empty() {
        terms.push(current);
    }
    terms
}

/// What makes two terms of a field the same term: the term in lower case, with
/// the field's prefix, and in an `any` field without a leading `-` or `+`,
/// which mean nothing there. `None` for what is no term: a bare `OR` or an
/// empty phrase in an `any` field, a bare `AND` in an `all` one.
fn term_key(term: &str, join: TermsJoin, prefix: Option<&str>) -> Option<String> {
    let term = match join {
        TermsJoin::Any => term.trim_start_matches(['-', '+']),
        TermsJoin::All => term,
    };
    let none = match join {
        TermsJoin::Any => term.is_empty() || term == "OR" || term == "\"\"",
        TermsJoin::All => term == "AND",
    };
    if none {
        return None;
    }
    let prefix = prefix.filter(|prefix| !term.starts_with(prefix));
    Some(format!("{}{term}", prefix.unwrap_or_default()).to_lowercase())
}

/// `text` without the terms that repeat an earlier one, the rest as written
/// with a space between them; `None` when no term repeats, and the value stays
/// as it is. An `all` value with a bare `OR` is left alone too: `OR` binds the
/// terms beside it, so the `a` after `a OR b` repeats nothing.
///
/// Migration `0007_unique_terms` does the same to the configs stored before;
/// change both together.
fn unique_terms(text: &str, join: TermsJoin, prefix: Option<&str>) -> Option<String> {
    let terms = split_terms(text);
    if join == TermsJoin::All && terms.iter().any(|term| term == "OR") {
        return None;
    }
    let mut seen = std::collections::HashSet::new();
    let kept: Vec<&str> = terms
        .iter()
        .filter(|term| term_key(term, join, prefix).is_none_or(|key| seen.insert(key)))
        .map(String::as_str)
        .collect();
    (kept.len() < terms.len()).then(|| kept.join(" "))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn fields() -> Vec<ConfigField> {
        vec![
            ConfigField::text("query", "Query").required(),
            ConfigField::integer("interval", "Interval", 1, 60).default(5),
            ConfigField::boolean("flag", "Flag"),
            ConfigField::select("mode", "Mode", &[("a", "A"), ("b", "B")]).default("a"),
            ConfigField::date("day", "Day"),
            ConfigField::terms("words", "Words", TermsJoin::Any).max_length(10),
        ]
    }

    #[test]
    fn applies_defaults_and_drops_unknown_keys() {
        let out = normalize(&fields(), &json!({ "query": "  rust ", "extra": 1 })).unwrap();
        assert_eq!(out, json!({ "query": "rust", "interval": 5, "mode": "a" }));
    }

    #[test]
    fn coerces_numeric_strings() {
        let out = normalize(&fields(), &json!({ "query": "x", "interval": "7" })).unwrap();
        assert_eq!(out["interval"], json!(7));
    }

    #[test]
    fn rejects_invalid_values() {
        assert!(
            normalize(&fields(), &json!({}))
                .unwrap_err()
                .contains("required")
        );
        assert!(normalize(&fields(), &json!({ "query": "x", "interval": 0 })).is_err());
        assert!(normalize(&fields(), &json!({ "query": "x", "interval": 1.5 })).is_err());
        assert!(normalize(&fields(), &json!({ "query": "x", "mode": "z" })).is_err());
        assert!(normalize(&fields(), &json!({ "query": "x", "flag": "yes" })).is_err());
        assert!(normalize(&fields(), &json!([])).is_err());
        assert!(normalize(&fields(), &json!({ "query": "x", "day": "2026-02-30" })).is_err());
        assert!(normalize(&fields(), &json!({ "query": "x", "day": "2026-2-3" })).is_err());
        assert_eq!(
            normalize(&fields(), &json!({ "query": "x", "day": " 2026-02-03 " })).unwrap()["day"],
            json!("2026-02-03")
        );
    }

    #[test]
    fn terms_are_text() {
        let out = normalize(&fields(), &json!({ "query": "x", "words": " a \"b c\" " })).unwrap();
        assert_eq!(out["words"], json!("a \"b c\""));
        assert!(normalize(&fields(), &json!({ "query": "x", "words": "a b c d e f" })).is_err());
        assert!(normalize(&fields(), &json!({ "query": "x", "words": ["a"] })).is_err());
    }

    #[test]
    fn a_list_of_terms_holds_each_term_once() {
        let any = |text: &str| unique_terms(text, TermsJoin::Any, None);
        let all = |text: &str| unique_terms(text, TermsJoin::All, None);
        let accounts = |text: &str| unique_terms(text, TermsJoin::Any, Some("@"));

        // In any case; the first keeps its place and its spelling.
        assert_eq!(any("Rust tokio rust RUST smol").unwrap(), "Rust tokio smol");
        // A phrase and a group are one term each, and not their words.
        assert_eq!(
            all("\"big dog\" dog (a OR b) \"Big Dog\" (A OR b) dog").unwrap(),
            "\"big dog\" dog (a OR b)"
        );
        assert_eq!(any("“async std” \"async std\"").unwrap(), "\"async std\"");
        // Commas and any white space part terms.
        assert_eq!(any("a,b ,\ta\u{a0}b\nc").unwrap(), "a b c");
        // A `-` or `+` means nothing in an `any` field, and a term in an `all` one.
        assert_eq!(any("tokio -tokio +TOKIO").unwrap(), "tokio");
        assert_eq!(all("tokio -tokio +tokio"), None);
        // With or without the field's prefix.
        assert_eq!(accounts("@NASA nasa esa @ESA").unwrap(), "@NASA esa");
        assert_eq!(accounts("nasa @nasa").unwrap(), "nasa");

        // No repeat: the value stays as it was written.
        for text in ["a, b  c", "a \"a b\" (a OR b)", "rust lang:en", ""] {
            assert_eq!(any(text), None, "{text}");
            assert_eq!(all(text), None, "{text}");
        }
        // What is no term repeats nothing.
        assert_eq!(any("a OR b OR c"), None);
        assert_eq!(any("a OR b OR a").unwrap(), "a OR b OR");
        assert_eq!(all("a AND b AND c"), None);
        // `OR` binds its neighbours in an `all` field: nothing is read as a repeat there.
        assert_eq!(all("a OR b a"), None);
        assert_eq!(all("a a OR b"), None);

        // Reading what it wrote changes nothing more.
        for text in ["x x (a b", "x x \"open", "a) a) b"] {
            let once = all(text).unwrap();
            assert_eq!(all(&once), None, "{text}");
        }
    }

    #[test]
    fn normalizing_drops_repeated_terms() {
        let fields = [
            ConfigField::terms("words", "Words", TermsJoin::Any),
            ConfigField::terms("accounts", "Accounts", TermsJoin::Any).prefix("@"),
            ConfigField::text("phrase", "Phrase"),
        ];
        assert_eq!(
            normalize(
                &fields,
                &json!({ "words": " rust, Rust tokio ", "accounts": "@a a", "phrase": "so so" })
            )
            .unwrap(),
            json!({ "words": "rust tokio", "accounts": "@a", "phrase": "so so" })
        );
        assert_eq!(
            normalize(&fields, &json!({ "words": "rust,  tokio" })).unwrap(),
            json!({ "words": "rust,  tokio" })
        );
    }

    #[test]
    fn a_field_is_not_below_its_floor() {
        let fields = [
            ConfigField::integer("min", "Minimum", 0, 9).row("Likes"),
            ConfigField::integer("max", "Maximum", 0, 9)
                .row("Likes")
                .at_least("min"),
        ];
        assert_eq!(
            normalize(&fields, &json!({ "min": 5, "max": 4 })).unwrap_err(),
            "Likes: Maximum must be at least Minimum"
        );
        for ok in [
            json!({ "min": 5, "max": 5 }),
            json!({ "min": 5 }),
            json!({ "max": 0 }),
        ] {
            assert!(normalize(&fields, &ok).is_ok(), "{ok}");
        }
    }

    #[test]
    fn a_zero_with_a_meaning_stands_below_the_minimum() {
        let fields = [ConfigField::integer("every", "Every", 30, 60)
            .default(0)
            .zero("Auto")];
        assert_eq!(
            normalize(&fields, &json!({})).unwrap(),
            json!({ "every": 0 })
        );
        assert_eq!(
            normalize(&fields, &json!({ "every": "0" })).unwrap(),
            json!({ "every": 0 })
        );
        assert_eq!(
            normalize(&fields, &json!({ "every": 30 })).unwrap(),
            json!({ "every": 30 })
        );
        // Nothing else below the minimum passes.
        assert_eq!(
            normalize(&fields, &json!({ "every": 5 })).unwrap_err(),
            "Every must be at least 30"
        );
        assert!(normalize(&fields, &json!({ "every": -30 })).is_err());

        // Without one, 0 is a number like any other.
        let fields = [ConfigField::integer("every", "Every", 30, 60)];
        assert!(normalize(&fields, &json!({ "every": 0 })).is_err());
    }

    #[test]
    fn messages_name_the_row() {
        let fields = [ConfigField::integer("min", "Minimum", 1, 9).row("Likes")];
        assert_eq!(
            normalize(&fields, &json!({ "min": 0 })).unwrap_err(),
            "Likes: Minimum must be at least 1"
        );
    }

    #[test]
    fn validates_ids() {
        assert!(is_valid_id("demo"));
        assert!(is_valid_id("x-twitter_2"));
        assert!(!is_valid_id(""));
        assert!(!is_valid_id("Demo"));
        assert!(!is_valid_id("1demo"));
        assert!(!is_valid_id("de mo"));
    }
}
