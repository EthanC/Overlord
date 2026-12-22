//! Link previews: a card for a page an item links to, such as an article
//! shared in a post. A source that knows the page's title, description or
//! image (from its Open Graph tags, an oEmbed answer or the upstream API) puts
//! it in its payload as `link_preview: Option<FeedLinkPreview>`; the web app
//! shows it inside the item, below its text and gallery, as a card that opens
//! the page: the image on top, then the site, the title and the description
//! (`web/src/lib/sources/kit/LinkPreview.svelte`). `GenericItem` does so for
//! any payload with such a `link_preview` field.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::FeedImage;

/// Longest title the web app shows, in characters; it cuts longer ones short.
/// Keep in step with `MAX_LINK_TITLE` in `web/src/lib/sources/kit/link-preview.ts`.
pub const MAX_LINK_TITLE: usize = 200;

/// Longest description the web app shows, in characters. Keep in step with
/// `MAX_LINK_DESCRIPTION` in `web/src/lib/sources/kit/link-preview.ts`.
pub const MAX_LINK_DESCRIPTION: usize = 500;

/// A preview of a linked page. Its text is plain text, never HTML. A preview
/// without an `http(s)` `url`, or with neither title, description nor image,
/// is not shown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedLinkPreview {
    /// The page (`http(s)`); the card opens it in a new tab.
    pub url: String,
    /// The page's title, such as its `og:title`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    /// A sentence or two about the page, such as its `og:description`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// The site's name, such as its `og:site_name`; the web app shows the
    /// link's host without one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub site_name: Option<String>,
    /// The page's picture, such as its `og:image`, shown at the top of the
    /// card. Give its size when known: it sets the picture's aspect (within
    /// limits) before it loads, so rows keep their height.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub image: Option<FeedImage>,
}

impl FeedLinkPreview {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            title: None,
            description: None,
            site_name: None,
            image: None,
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn site_name(mut self, site_name: impl Into<String>) -> Self {
        self.site_name = Some(site_name.into());
        self
    }

    pub fn image(mut self, image: FeedImage) -> Self {
        self.image = Some(image);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn serializes_only_what_is_set() {
        let preview = FeedLinkPreview::new("https://example.com/a").title("A");
        assert_eq!(
            serde_json::to_value(&preview).unwrap(),
            json!({"url": "https://example.com/a", "title": "A"})
        );

        let preview = FeedLinkPreview::new("https://example.com/a")
            .title("A")
            .description("About A.")
            .site_name("Example")
            .image(FeedImage::new("https://example.com/a.png").size(1200, 630));
        assert_eq!(
            serde_json::to_value(&preview).unwrap(),
            json!({
                "url": "https://example.com/a",
                "title": "A",
                "description": "About A.",
                "site_name": "Example",
                "image": {"url": "https://example.com/a.png", "width": 1200, "height": 630}
            })
        );
    }

    #[test]
    fn reads_without_optional_fields() {
        let preview: FeedLinkPreview =
            serde_json::from_value(json!({"url": "https://example.com"})).unwrap();
        assert_eq!(preview, FeedLinkPreview::new("https://example.com"));
    }
}
