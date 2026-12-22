//! Where X's broadcasts and Spaces play from. Each plays by a media key,
//! from an address X tells when asked: a live stream's while it runs, its
//! replay's after, neither for long. So a post stores none: its video's
//! address is a path on Overlord that names the key ([`path`]), and
//! [`XStreams`] resolves it when the video is played
//! ([`crate::sources::MediaResolver`]).

use std::sync::Arc;

use async_trait::async_trait;

use super::{StreamOutcome, XApi};
use crate::sources::{MediaResolver, Resolved};

/// The name [`XStreams`] is registered under.
pub const RESOLVER: &str = "x";

/// Whether `key` can be a media key of X's: digits and `_` (`28_2135...`).
pub(super) fn is_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 64 && key.bytes().all(|b| b.is_ascii_digit() || b == b'_')
}

/// The address a post gives the video that plays by `key`.
pub(super) fn path(key: &str) -> String {
    format!("/api/v1/media/{RESOLVER}/{key}")
}

/// Resolves a media key to the stream X plays it from now.
pub struct XStreams {
    api: Arc<dyn XApi>,
}

impl XStreams {
    pub fn new(api: Arc<dyn XApi>) -> Self {
        Self { api }
    }
}

#[async_trait]
impl MediaResolver for XStreams {
    async fn resolve(&self, key: &str) -> anyhow::Result<Resolved> {
        if !is_key(key) {
            return Ok(Resolved::Nothing);
        }
        Ok(match self.api.stream(key).await? {
            StreamOutcome::Stream(url) => Resolved::At(url),
            StreamOutcome::Missing => Resolved::Nothing,
            StreamOutcome::RateLimited { retry_after } => Resolved::Busy { retry_after },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_media_key_is_digits_and_underscores() {
        assert!(is_key("28_2135019140309987329"));
        assert!(!is_key(""));
        assert!(!is_key("28_2135/../x"));
        assert!(!is_key("abc"));
        assert!(!is_key(&"1".repeat(65)));
        assert_eq!(path("28_1"), "/api/v1/media/x/28_1");
    }
}
