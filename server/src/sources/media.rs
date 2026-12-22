//! Media attached to items. A source that has pictures or videos puts them in its
//! payload as `media: Vec<FeedMedia>` (at most [`MAX_MEDIA`]), in the order they
//! should appear; the web app shows them as a gallery
//! (`web/src/lib/sources/kit/Gallery.svelte`) with an inline player for videos,
//! and `GenericItem` does so for any payload with such a `media` field (or an
//! older `images: Vec<FeedImage>` one).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Most media a gallery shows. Keep in step with `MAX_GALLERY_MEDIA` in
/// `web/src/lib/sources/kit/gallery.ts`; the web app ignores any beyond it.
pub const MAX_MEDIA: usize = 20;

/// One picture or video of an item's gallery, tagged by `type` in JSON
/// (`{"type": "image", "url": ...}`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "lowercase")]
#[ts(export)]
pub enum FeedMedia {
    Image(FeedImage),
    Video(FeedVideo),
}

impl From<FeedImage> for FeedMedia {
    fn from(image: FeedImage) -> Self {
        Self::Image(image)
    }
}

impl From<FeedVideo> for FeedMedia {
    fn from(video: FeedVideo) -> Self {
        Self::Video(video)
    }
}

/// One image of an item's gallery. Animated images (GIF, APNG, animated WebP
/// or AVIF) play in the gallery and the media viewer, with a badge and a
/// play/pause button; set `animated` when the source knows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedImage {
    /// `http(s)` URL, a `data:image/...` URL, or a path on the Overlord server
    /// itself (`/...`). Others are not shown.
    pub url: String,
    /// Intrinsic width in pixels, if known. With `height` it reserves the
    /// image's space before it loads, so the feed does not jump.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub width: Option<u32>,
    /// Intrinsic height in pixels, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub height: Option<u32>,
    /// Text alternative, also shown as the caption in the media viewer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub alt: Option<String>,
    /// Whether the image is animated, if known. Without it, the web app takes
    /// GIF and APNG files (by the URL's extension or `data:` type) for
    /// animated and others for still, so set it for animated WebP and AVIF
    /// files, and to `false` for a still GIF.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub animated: Option<bool>,
}

impl FeedImage {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            width: None,
            height: None,
            alt: None,
            animated: None,
        }
    }

    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.width = Some(width);
        self.height = Some(height);
        self
    }

    pub fn alt(mut self, alt: impl Into<String>) -> Self {
        self.alt = Some(alt.into());
        self
    }

    pub fn animated(mut self, animated: bool) -> Self {
        self.animated = Some(animated);
        self
    }
}

/// One video of an item's gallery. Browsers play MP4 (H.264/AAC) and WebM
/// (VP9/AV1/Opus) files; streaming manifests (HLS, DASH) are not supported.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct FeedVideo {
    /// `http(s)` URL of the video file, or a path on the Overlord server itself
    /// (`/...`). Others are not shown.
    pub url: String,
    /// Still shown before the video plays, with the same rules as
    /// [`FeedImage::url`]. Without one, the browser shows the first frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub poster: Option<String>,
    /// Intrinsic width in pixels, if known. With `height` it reserves the
    /// video's space before it loads, so the feed does not jump.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub width: Option<u32>,
    /// Intrinsic height in pixels, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub height: Option<u32>,
    /// Length in seconds, if known: shown on the tile before the video loads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub duration: Option<f64>,
    /// Text alternative, also shown as the caption in the media viewer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub alt: Option<String>,
    /// Whether the video starts over when it ends, as a GIF does: set it for
    /// GIFs a source delivers as video files (X's are MP4s).
    #[serde(rename = "loop", default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub looped: bool,
}

impl FeedVideo {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            poster: None,
            width: None,
            height: None,
            duration: None,
            alt: None,
            looped: false,
        }
    }

    /// Plays the video over and over (see [`FeedVideo::looped`]).
    pub fn looped(mut self, looped: bool) -> Self {
        self.looped = looped;
        self
    }

    pub fn poster(mut self, url: impl Into<String>) -> Self {
        self.poster = Some(url.into());
        self
    }

    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.width = Some(width);
        self.height = Some(height);
        self
    }

    pub fn duration(mut self, seconds: f64) -> Self {
        self.duration = Some(seconds);
        self
    }

    pub fn alt(mut self, alt: impl Into<String>) -> Self {
        self.alt = Some(alt.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn media_are_tagged_by_type() {
        let media: Vec<FeedMedia> = vec![
            FeedImage::new("https://example.com/a.png")
                .size(4, 3)
                .into(),
            FeedImage::new("https://example.com/c.webp")
                .animated(true)
                .into(),
            FeedVideo::new("https://example.com/b.mp4")
                .poster("https://example.com/b.jpg")
                .duration(12.5)
                .alt("A clip")
                .into(),
            FeedVideo::new("https://example.com/d.mp4")
                .looped(true)
                .into(),
        ];
        let value = serde_json::to_value(&media).unwrap();
        assert_eq!(
            value,
            json!([
                {"type": "image", "url": "https://example.com/a.png", "width": 4, "height": 3},
                {"type": "image", "url": "https://example.com/c.webp", "animated": true},
                {
                    "type": "video",
                    "url": "https://example.com/b.mp4",
                    "poster": "https://example.com/b.jpg",
                    "duration": 12.5,
                    "alt": "A clip"
                },
                {"type": "video", "url": "https://example.com/d.mp4", "loop": true}
            ])
        );
        let back: Vec<FeedMedia> = serde_json::from_value(value).unwrap();
        assert_eq!(back, media);
    }
}
