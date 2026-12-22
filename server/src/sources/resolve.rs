//! Media without a lasting address: a live broadcast plays from one place
//! while it runs and from another once it is a recording, and either stops
//! working after a while. A source with such media stores no address of it.
//! It gives the video a path on Overlord, `/api/v1/media/<resolver>/<key>`,
//! and registers a [`MediaResolver`] under that name
//! (`SourceRegistry::register_media`); when the browser plays the video,
//! the route asks the resolver where `key` plays from now and redirects
//! there (`api/media.rs`). So nothing is asked upstream for media nobody
//! plays, and a stored item holds nothing that goes stale.

use std::time::Duration;

use async_trait::async_trait;

/// Finds where media plays from, by a key the source chose for it.
#[async_trait]
pub trait MediaResolver: Send + Sync + 'static {
    /// Where `key` plays from now. `key` comes from a request's path: it is
    /// short and plain (`[A-Za-z0-9_-]`), and otherwise anything, so check
    /// it. Fails when upstream cannot be asked at all.
    async fn resolve(&self, key: &str) -> anyhow::Result<Resolved>;
}

/// What a [`MediaResolver`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    /// An `https` address the browser is sent to.
    At(String),
    /// Nothing plays by that key (any more, or yet).
    Nothing,
    /// Upstream's rate limit holds, for about `retry_after` if known.
    Busy { retry_after: Option<Duration> },
}
