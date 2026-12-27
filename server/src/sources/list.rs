//! Lists: what a list source pushes. Unlike a feed, which grows as items come
//! in, a list is a snapshot in the source's order (a ranking of trends, say),
//! and each push replaces the one before: a source with
//! [`SourceOutput::List`](super::SourceOutput) calls
//! [`FeedContext::set_list`](super::FeedContext::set_list). The web app's List
//! widget (`web/src/lib/widgets/list/`) shows it, one row per [`ListItem`].

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{FeedIcon, FeedText};

/// Most items a list holds; a push with more keeps the first ones.
pub const MAX_LIST_ITEMS: usize = 100;

/// Most actions an item holds; the web app shows at most as many. Keep in step
/// with `MAX_ACTIONS` in `web/src/lib/widgets/list/list.ts`.
pub const MAX_LIST_ACTIONS: usize = 3;

/// A list as stored and sent: its items in order, and when it last changed.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedList {
    pub items: Vec<ListItem>,
    /// When the source last pushed a different list; `null` before its first.
    pub updated_at: Option<DateTime<Utc>>,
}

/// One row of a list. Every part but the id is optional; the text is never
/// HTML.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ListItem {
    /// Stable for the same upstream thing and unique in the list, so a row
    /// keeps its identity while the list is reordered. Later repeats are dropped.
    pub id: String,
    /// An avatar or a picture at the start of the row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub media: Option<ListMedia>,
    /// One line, cut short with an ellipsis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<String>,
    /// A small picture after the title, as a [`FeedSpan`](super::FeedSpan) has
    /// one; it stays when the title is cut short.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title_icon: Option<FeedIcon>,
    /// Where the title links to (it opens in a new tab): `http(s)`; the web app
    /// drops anything else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub url: Option<String>,
    /// Up to two lines under the title: plain text, or spans whose links
    /// (`http(s)`) open in a new tab. Blocks are shown as one line of text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<FeedText>,
    /// Links shown as buttons at the end of the row, at most [`MAX_LIST_ACTIONS`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<ListAction>>")]
    pub actions: Vec<ListAction>,
}

/// The picture at the start of a row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum ListMedia {
    /// A round avatar: its picture, else initials of its name on its hue.
    Avatar(ListAvatar),
    /// A square picture, cropped to fit.
    Image(ListImage),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ListAvatar {
    /// Whose avatar it is; the initials come from it.
    pub name: String,
    /// The picture: `http(s)`, an image `data:` URL or a path on the server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub src: Option<String>,
    /// Background hue (0-359) of the initials.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hue: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ListImage {
    /// `http(s)`, an image `data:` URL or a path on the server.
    pub src: String,
    /// What the picture shows, for screen readers; none for a decorative one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub alt: Option<String>,
}

/// A link shown as a button; it opens in a new tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ListAction {
    pub label: String,
    /// `http(s)`; the web app drops anything else.
    pub url: String,
}

impl ListItem {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            media: None,
            title: None,
            title_icon: None,
            url: None,
            description: None,
            actions: Vec::new(),
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Shows `icon` after the title.
    pub fn title_icon(mut self, icon: FeedIcon) -> Self {
        self.title_icon = Some(icon);
        self
    }

    /// Makes the title a link to `url`.
    pub fn url(mut self, url: impl Into<String>) -> Self {
        self.url = Some(url.into());
        self
    }

    pub fn description(mut self, description: impl Into<FeedText>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Shows a round avatar at the start of the row (replacing any picture).
    pub fn avatar(mut self, avatar: ListAvatar) -> Self {
        self.media = Some(ListMedia::Avatar(avatar));
        self
    }

    /// Shows a square picture at the start of the row (replacing any avatar).
    pub fn image(mut self, image: ListImage) -> Self {
        self.media = Some(ListMedia::Image(image));
        self
    }

    /// Adds a link button.
    pub fn action(mut self, label: impl Into<String>, url: impl Into<String>) -> Self {
        self.actions.push(ListAction {
            label: label.into(),
            url: url.into(),
        });
        self
    }
}

impl ListAvatar {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            src: None,
            hue: None,
        }
    }

    pub fn src(mut self, src: impl Into<String>) -> Self {
        self.src = Some(src.into());
        self
    }

    pub fn hue(mut self, hue: u16) -> Self {
        self.hue = Some(hue % 360);
        self
    }
}

impl ListImage {
    pub fn new(src: impl Into<String>) -> Self {
        Self {
            src: src.into(),
            alt: None,
        }
    }

    pub fn alt(mut self, alt: impl Into<String>) -> Self {
        self.alt = Some(alt.into());
        self
    }
}

/// `items` as stored: the first [`MAX_LIST_ITEMS`], without repeated ids, each
/// with at most [`MAX_LIST_ACTIONS`] actions.
pub fn normalize(items: Vec<ListItem>) -> Vec<ListItem> {
    let mut seen = std::collections::HashSet::new();
    items
        .into_iter()
        .filter(|item| seen.insert(item.id.clone()))
        .take(MAX_LIST_ITEMS)
        .map(|mut item| {
            item.actions.truncate(MAX_LIST_ACTIONS);
            item
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn serializes_compactly() {
        let item = ListItem::new("a")
            .title("Ada")
            .url("https://example.com/ada")
            .avatar(ListAvatar::new("Ada Byte").hue(400))
            .action("Profile", "https://example.com/@ada");
        assert_eq!(
            serde_json::to_value(&item).unwrap(),
            json!({
                "id": "a",
                "title": "Ada",
                "url": "https://example.com/ada",
                "media": { "type": "avatar", "name": "Ada Byte", "hue": 40 },
                "actions": [{ "label": "Profile", "url": "https://example.com/@ada" }]
            })
        );
        assert_eq!(
            serde_json::to_value(ListItem::new("b").image(ListImage::new("/a.png"))).unwrap(),
            json!({ "id": "b", "media": { "type": "image", "src": "/a.png" } })
        );
        let read: ListItem = serde_json::from_value(json!({ "id": "c" })).unwrap();
        assert_eq!(read, ListItem::new("c"));
    }

    #[test]
    fn normalize_drops_repeats_and_caps_lengths() {
        let mut items: Vec<ListItem> = (0..MAX_LIST_ITEMS + 5)
            .map(|n| ListItem::new(n.to_string()))
            .collect();
        items.insert(1, ListItem::new("0").title("repeat"));
        items[0] = (0..5).fold(ListItem::new("0"), |item, n| {
            item.action(n.to_string(), "https://example.com")
        });
        let normalized = normalize(items);
        assert_eq!(normalized.len(), MAX_LIST_ITEMS);
        assert_eq!(normalized[0].actions.len(), MAX_LIST_ACTIONS);
        assert_eq!(normalized[1].id, "1");
    }
}
