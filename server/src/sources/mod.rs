//! Data sources: the plug-in point for external data.
//!
//! A source turns a validated configuration into a stream of [`NewItem`]s by
//! implementing [`Source`]. The [`Supervisor`] runs one task per active feed
//! (a source + config referenced by at least one widget), which runs the
//! source while a client watches the feed, restarting it with backoff when it
//! fails. Items are persisted, de-duplicated by `external_id`, and pushed to
//! subscribed clients.
//!
//! To add a source, see "Adding a data source" in AGENTS.md: implement
//! `Source` in `sources/<id>.rs`, then register it in [`SourceRegistry::builtin`].

pub mod animation;
pub mod badge;
pub mod context;
pub mod demo;
pub mod demo_list;
pub mod disclosure;
pub mod github;
mod kept;
pub mod link_preview;
pub mod list;
pub mod media;
pub mod note;
pub mod parent;
pub mod poll;
pub mod post_context;
pub mod profile;
pub mod quote;
pub mod resolve;
pub mod rich_text;
pub mod schema;
pub mod stock;
pub mod supervisor;
pub mod ticker;
pub mod translation;
pub mod x;

use std::{collections::BTreeMap, sync::Arc};

use async_trait::async_trait;
use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

pub use crate::db::items::NewItem;
use crate::{config::Config, models::Feed};
pub use animation::FeedAnimation;
pub use badge::{FeedBadge, FeedBadgeIcon, FeedBadgeTone, MAX_BADGE_LABEL, MAX_BADGES};
pub use context::FeedContext;
pub use disclosure::{FeedDisclosure, FeedDisclosureKind, MAX_DISCLOSURE_LABEL, MAX_DISCLOSURES};
pub use link_preview::{FeedLinkPreview, MAX_LINK_DESCRIPTION, MAX_LINK_TITLE};
pub use list::{
    FeedList, ListAction, ListAvatar, ListImage, ListItem, ListMedia, MAX_LIST_ACTIONS,
    MAX_LIST_ITEMS,
};
pub use media::{FeedImage, FeedMedia, FeedVideo, MAX_MEDIA, MAX_TAGGED};
pub use note::{FeedNote, FeedNoteTone, MAX_NOTE_TEXT, MAX_NOTE_TITLE};
pub use parent::{FeedPost, MAX_POST_URL, PostResolver, Posted};
pub use poll::{FeedPoll, FeedPollOption, MAX_POLL_LABEL, MAX_POLL_OPTIONS};
pub use post_context::{FeedReply, FeedRepost, FeedUser};
pub use profile::{FeedProfile, MAX_HANDLE, ProfileResolver, Profiled, profile_handle};
pub use quote::{FeedQuote, FeedQuoteKind, FeedQuoteUnavailable, MAX_QUOTE_TEXT, MAX_QUOTE_TITLE};
pub use resolve::{MediaResolver, Resolved};
pub use rich_text::{FeedBlock, FeedIcon, FeedListItem, FeedSpan, FeedText};
pub use schema::{ConfigField, FieldInput, SelectOption, TermsJoin};
pub use stock::{
    FeedStock, MAX_STOCK_NAME, MAX_STOCK_POINTS, MAX_STOCK_SYMBOL, Quoted, StockQuote,
    StockResolver, stock_symbol,
};
pub use supervisor::Supervisor;
pub use ticker::Ticker;
pub use translation::FeedTranslation;

/// Describes a source to the front-end: identity and configuration form.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct SourceMeta {
    /// Stable id stored in the database, e.g. `demo`. Lowercase, `[a-z0-9_-]`.
    pub id: String,
    pub name: String,
    pub description: String,
    /// Configuration fields, rendered as a form by the web app.
    pub fields: Vec<ConfigField>,
    /// What the source produces, which decides the widgets it is offered for.
    pub output: SourceOutput,
}

/// What a source produces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SourceOutput {
    /// Items that pile up as they come in, newest first ([`FeedContext::emit`]),
    /// shown by Feed widgets.
    Feed,
    /// A list in the source's order that each push replaces
    /// ([`FeedContext::set_list`]), shown by List widgets.
    List,
}

/// What a configuration uses of a limit its source has, such as the length
/// of the search it makes. The web app shows it under the form as it is
/// filled in and refuses to save past the limit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ConfigBudget {
    /// What is counted, e.g. `Search`.
    pub label: String,
    /// What the configuration comes to, e.g. the search string.
    pub text: String,
    /// Characters used.
    pub used: u32,
    /// The most the source takes.
    pub limit: u32,
    /// Whether `text` can be edited, setting the config from it (see
    /// [`Source::apply_text`]).
    pub editable: bool,
}

/// The most characters of an edited budget text that a check reads
/// ([`Source::apply_text`]): far more than any source's limit, and little
/// enough to read on every edit of a form. A longer text is refused unread.
pub const MAX_CHECK_TEXT: usize = 10_000;

/// The answer of `POST /sources/{id}/check`: whether a configuration would be
/// accepted, and its budget if the source has one.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct ConfigCheck {
    /// Why the configuration would be refused; `null` when it is valid.
    pub error: Option<String>,
    pub budget: Option<ConfigBudget>,
    /// The config the text set, when the check was given one: what the form
    /// shows from then on. Normalized when it is valid.
    pub config: Option<Value>,
}

#[async_trait]
pub trait Source: Send + Sync + 'static {
    /// Static description of the source. Called once at registration.
    fn meta(&self) -> SourceMeta;

    /// Extra validation beyond the field schema (cross-field rules, formats).
    /// `config` has already been normalized against [`SourceMeta::fields`].
    fn validate(&self, _config: &Value) -> Result<(), String> {
        Ok(())
    }

    /// What the normalized `config` uses of a limit of the source, if it has
    /// one (see [`ConfigBudget`]). Asked for configs that [`Self::validate`]
    /// refuses too, so that one over the limit still shows by how much.
    fn budget(&self, _config: &Value) -> Option<ConfigBudget> {
        None
    }

    /// `config` with what `text` (the budget's text, edited) says in place of
    /// what the config said before; `None` when the source's config cannot
    /// be set from text. Keys the text does not cover (an interval) are kept.
    fn apply_text(&self, _config: &Value, _text: &str) -> Option<Value> {
        None
    }

    /// The words and phrases a feed with the normalized `config` finds its
    /// items by, for a source that searches: what a widget may mark in an
    /// item's text (`Feed::match_terms`). Each is a word, a phrase (its words
    /// a space apart) or a word with the `#`, `@` or `$` it is written with,
    /// without the search's operators and quotes. Empty for a source that
    /// finds its items another way.
    fn match_terms(&self, _config: &Value) -> Vec<String> {
        Vec::new()
    }

    /// Whether widgets with the same normalized config share one feed (one
    /// task, one item history). Return `false` to give every widget its own
    /// feed, as the demo does so that each widget shows different items.
    fn shared(&self) -> bool {
        true
    }

    /// Produces items until cancelled. Long-running: poll in a loop (see
    /// [`FeedContext::ticker`]) or hold a streaming connection. Returning an
    /// error makes the supervisor report it and restart the task with backoff;
    /// persist cursors with [`FeedContext::save_state`] so restarts resume.
    ///
    /// Called when the feed gets a watcher, and dropped where it waits a
    /// minute after the last one left: what it holds must stop when dropped.
    async fn run(&self, ctx: FeedContext) -> anyhow::Result<()>;
}

struct Registered {
    meta: SourceMeta,
    source: Arc<dyn Source>,
}

/// All sources known to this build, what resolves the media of theirs that
/// has no lasting address ([`MediaResolver`]), what tells the prices of the
/// assets their items name ([`StockResolver`]), what tells who the people are
/// that they name ([`ProfileResolver`]), and what tells the posts that they
/// reply to ([`PostResolver`]).
pub struct SourceRegistry {
    sources: BTreeMap<String, Registered>,
    media: BTreeMap<String, Arc<dyn MediaResolver>>,
    stocks: BTreeMap<String, Arc<dyn StockResolver>>,
    profiles: BTreeMap<String, Arc<dyn ProfileResolver>>,
    posts: BTreeMap<String, Arc<dyn PostResolver>>,
}

impl SourceRegistry {
    pub fn empty() -> Self {
        Self {
            sources: BTreeMap::new(),
            media: BTreeMap::new(),
            stocks: BTreeMap::new(),
            profiles: BTreeMap::new(),
            posts: BTreeMap::new(),
        }
    }

    /// The sources shipped with Overlord. Register new sources here; `config`
    /// carries what they read from the environment (credentials, paths).
    pub fn builtin(config: &Config) -> Self {
        let mut registry = Self::empty();
        registry.register(demo::DemoSource);
        registry.register(demo_list::DemoListSource);
        registry.register_stocks(demo::STOCKS, demo::DemoStocks);
        registry.register_profiles(demo::PROFILES, demo::DemoProfiles);
        registry.register_posts(demo::POSTS, demo::DemoPosts);

        // One account and one embedded Python for every X source.
        let x: Arc<dyn x::XApi> = Arc::new(x::TwscrapeApi::new(
            config.x_cookies.clone(),
            config.python_path.clone(),
        ));
        registry.register(x::XSearchSource::new(x.clone()));
        registry.register(x::XHomeSource::new(x.clone()));
        registry.register(x::XTrendsSource::new(x.clone()));
        registry.register_media(x::stream::RESOLVER, x::XStreams::new(x.clone()));
        registry.register_stocks(x::stock::RESOLVER, x::XStocks::new(x.clone()));
        registry.register_profiles(x::profile::RESOLVER, x::XProfiles::new(x.clone()));
        registry.register_posts(x::parent::RESOLVER, x::XPosts::new(x));

        // One account for every GitHub feed, and its rate limit.
        let github = Arc::new(github::GitHub::new(config.github_token.clone()));
        registry.register(github::GitHubActivitySource::new(github.clone()));
        registry.register_profiles(github::RESOLVER, github::GitHubProfiles::new(github));
        registry
    }

    /// Adds a source. Panics on an invalid or duplicate id (a programming error).
    pub fn register(&mut self, source: impl Source) {
        let meta = source.meta();
        assert!(
            schema::is_valid_id(&meta.id),
            "invalid source id {:?}",
            meta.id
        );
        let previous = self.sources.insert(
            meta.id.clone(),
            Registered {
                meta: meta.clone(),
                source: Arc::new(source),
            },
        );
        assert!(previous.is_none(), "source {:?} registered twice", meta.id);
    }

    /// Adds what resolves the media under `/api/v1/media/<name>/` (see
    /// [`resolve`]). Panics on an invalid or duplicate name (a programming
    /// error).
    pub fn register_media(&mut self, name: &str, resolver: impl MediaResolver) {
        assert!(schema::is_valid_id(name), "invalid resolver name {name:?}");
        let previous = self.media.insert(name.to_owned(), Arc::new(resolver));
        assert!(previous.is_none(), "resolver {name:?} registered twice");
    }

    /// The media resolver registered as `name`.
    pub fn media(&self, name: &str) -> Option<Arc<dyn MediaResolver>> {
        self.media.get(name).cloned()
    }

    /// Adds what tells the prices under `/api/v1/stocks/<name>/` (see
    /// [`stock`]). Panics on an invalid or duplicate name (a programming
    /// error).
    pub fn register_stocks(&mut self, name: &str, resolver: impl StockResolver) {
        assert!(schema::is_valid_id(name), "invalid resolver name {name:?}");
        let previous = self.stocks.insert(name.to_owned(), Arc::new(resolver));
        assert!(previous.is_none(), "resolver {name:?} registered twice");
    }

    /// The stock resolver registered as `name`.
    pub fn stocks(&self, name: &str) -> Option<Arc<dyn StockResolver>> {
        self.stocks.get(name).cloned()
    }

    /// Adds what tells the profiles under `/api/v1/profiles/<name>/` (see
    /// [`profile`]). Panics on an invalid or duplicate name (a programming
    /// error).
    pub fn register_profiles(&mut self, name: &str, resolver: impl ProfileResolver) {
        assert!(schema::is_valid_id(name), "invalid resolver name {name:?}");
        let previous = self.profiles.insert(name.to_owned(), Arc::new(resolver));
        assert!(previous.is_none(), "resolver {name:?} registered twice");
    }

    /// The profile resolver registered as `name`.
    pub fn profiles(&self, name: &str) -> Option<Arc<dyn ProfileResolver>> {
        self.profiles.get(name).cloned()
    }

    /// Adds what tells the posts under `/api/v1/posts/<name>` (see
    /// [`parent`]). Panics on an invalid or duplicate name (a programming
    /// error).
    pub fn register_posts(&mut self, name: &str, resolver: impl PostResolver) {
        assert!(schema::is_valid_id(name), "invalid resolver name {name:?}");
        let previous = self.posts.insert(name.to_owned(), Arc::new(resolver));
        assert!(previous.is_none(), "resolver {name:?} registered twice");
    }

    /// The post resolver registered as `name`.
    pub fn posts(&self, name: &str) -> Option<Arc<dyn PostResolver>> {
        self.posts.get(name).cloned()
    }

    pub fn get(&self, id: &str) -> Option<Arc<dyn Source>> {
        self.sources.get(id).map(|r| r.source.clone())
    }

    pub fn metas(&self) -> Vec<SourceMeta> {
        self.sources.values().map(|r| r.meta.clone()).collect()
    }

    /// Whether source `id` shares feeds between widgets (see [`Source::shared`]).
    pub fn is_shared(&self, id: &str) -> bool {
        self.sources.get(id).is_none_or(|r| r.source.shared())
    }

    /// Fills in `feed.match_terms`: what the feed's source finds its items by
    /// (see [`Source::match_terms`]). Nothing for a source no longer there.
    pub fn describe(&self, feed: &mut Feed) {
        feed.match_terms = self
            .sources
            .get(&feed.source)
            .map(|r| r.source.match_terms(&feed.config))
            .unwrap_or_default();
    }

    /// Checks `config` for source `id` without storing anything: the error
    /// saving it would give and its [`ConfigBudget`]. With `text`, the config
    /// is first set from it ([`Source::apply_text`]) and returned. `None` for
    /// an unknown source.
    pub fn check_config(
        &self,
        id: &str,
        config: &Value,
        text: Option<&str>,
    ) -> Option<ConfigCheck> {
        let registered = self.sources.get(id)?;
        let config = match text {
            None => config.clone(),
            Some(text) if text.chars().count() > MAX_CHECK_TEXT => {
                return Some(ConfigCheck {
                    error: Some(format!(
                        "The text is too long: at most {MAX_CHECK_TEXT} characters are read"
                    )),
                    budget: None,
                    config: None,
                });
            }
            Some(text) => match registered.source.apply_text(config, text) {
                Some(config) => config,
                None => {
                    return Some(ConfigCheck {
                        error: Some("This source cannot be set from text".into()),
                        budget: None,
                        config: None,
                    });
                }
            },
        };
        let returned = |config: Value| text.is_some().then_some(config);
        Some(match schema::normalize(&registered.meta.fields, &config) {
            Ok(normalized) => ConfigCheck {
                error: registered.source.validate(&normalized).err(),
                budget: registered.source.budget(&normalized),
                config: returned(normalized),
            },
            Err(error) => ConfigCheck {
                error: Some(error),
                budget: None,
                config: returned(config),
            },
        })
    }

    /// Validates `config` for source `id` and returns its normalized form
    /// (defaults applied, unknown keys dropped), which is what gets stored.
    pub fn normalize_config(&self, id: &str, config: &Value) -> Result<Value, String> {
        let registered = self
            .sources
            .get(id)
            .ok_or_else(|| format!("unknown source '{id}'"))?;
        let normalized = schema::normalize(&registered.meta.fields, config)?;
        registered.source.validate(&normalized)?;
        Ok(normalized)
    }
}
