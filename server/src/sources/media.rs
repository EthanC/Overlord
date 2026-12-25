//! Media attached to items. A source that has pictures or videos puts them in its
//! payload as `media: Vec<FeedMedia>` (at most [`MAX_MEDIA`]), in the order they
//! should appear; the web app shows them as a gallery
//! (`web/src/lib/sources/kit/Gallery.svelte`) with an inline player for videos,
//! and `GenericItem` does so for any payload with such a `media` field (or an
//! older `images: Vec<FeedImage>` one). The people tagged in them go beside it,
//! as `tagged: Vec<FeedUser>` (a quoted post's in [`super::FeedQuote::tagged`]):
//! one line below the gallery names them (`TaggedPeople.svelte`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Most media a gallery shows. Keep in step with `MAX_GALLERY_MEDIA` in
/// `web/src/lib/sources/kit/gallery.ts`; the web app ignores any beyond it.
pub const MAX_MEDIA: usize = 20;

/// Most people tagged in an item's media the web app names. Keep in step with
/// `MAX_TAGGED` in `web/src/lib/sources/kit/tagged.ts`.
pub const MAX_TAGGED: usize = 20;

/// One picture or video of an item's gallery, tagged by `type` in JSON
/// (`{"type": "image", "url": ...}`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "lowercase")]
#[ts(export)]
pub enum FeedMedia {
    Image(FeedImage),
    Video(FeedVideo),
}

impl FeedMedia {
    /// Marks the picture or video as explicit (see [`FeedImage::explicit`]).
    pub fn explicit(self, explicit: bool) -> Self {
        match self {
            Self::Image(image) => Self::Image(image.explicit(explicit)),
            Self::Video(video) => Self::Video(video.explicit(explicit)),
        }
    }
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
    /// Whether the picture is explicit: the web app then shows it blurred, under
    /// the word "Explicit", until it is clicked (unless the dashboard's "Blur
    /// Explicit Media" is off).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub explicit: bool,
}

impl FeedImage {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            width: None,
            height: None,
            alt: None,
            animated: None,
            explicit: false,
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

    /// Marks the picture as explicit (see [`FeedImage::explicit`]).
    pub fn explicit(mut self, explicit: bool) -> Self {
        self.explicit = explicit;
        self
    }
}

/// One video of an item's gallery. Browsers play MP4 (H.264/AAC) and WebM
/// (VP9/AV1/Opus) files. A streaming manifest is played only as a `stream`
/// (HLS), and only by a browser with an HLS player of its own; DASH is not
/// supported.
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
    /// Whether `url` is a stream (an HLS playlist) rather than a file, as a
    /// broadcast is. The web app loads nothing of one before it is played,
    /// plays it with the browser's own HLS player (where there is none, a
    /// click opens the item's link instead) and offers no download of it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub stream: bool,
    /// Whether it is being broadcast now: the tile says "Live" in place of a
    /// length. Emit the item again once it has ended.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub live: bool,
    /// How many have watched it, or are watching while it is `live`, if
    /// known: shown on the tile before it plays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub views: Option<u64>,
    /// Whether it is sound alone, as an audio room's recording is: a short
    /// tile without a picture, which plays in place.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub audio: bool,
    /// Whether the video is explicit: the web app then shows it blurred, under
    /// the word "Explicit", until it is clicked (unless the dashboard's "Blur
    /// Explicit Media" is off). One of sound alone has nothing to blur.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub explicit: bool,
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
            stream: false,
            live: false,
            views: None,
            audio: false,
            explicit: false,
        }
    }

    /// Marks `url` as a stream, not a file (see [`FeedVideo::stream`]).
    pub fn stream(mut self, stream: bool) -> Self {
        self.stream = stream;
        self
    }

    /// Marks it as being broadcast now (see [`FeedVideo::live`]).
    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    pub fn views(mut self, views: u64) -> Self {
        self.views = Some(views);
        self
    }

    /// Marks it as sound alone (see [`FeedVideo::audio`]).
    pub fn audio(mut self, audio: bool) -> Self {
        self.audio = audio;
        self
    }

    /// Marks the video as explicit (see [`FeedVideo::explicit`]).
    pub fn explicit(mut self, explicit: bool) -> Self {
        self.explicit = explicit;
        self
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
            FeedVideo::new("/api/v1/media/x/28_1")
                .stream(true)
                .live(true)
                .views(31_172)
                .into(),
            FeedVideo::new("/api/v1/media/x/28_2")
                .stream(true)
                .audio(true)
                .into(),
            FeedImage::new("https://example.com/e.jpg")
                .explicit(true)
                .into(),
            FeedMedia::from(FeedVideo::new("https://example.com/f.mp4")).explicit(true),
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
                {"type": "video", "url": "https://example.com/d.mp4", "loop": true},
                {
                    "type": "video",
                    "url": "/api/v1/media/x/28_1",
                    "stream": true,
                    "live": true,
                    "views": 31172
                },
                {"type": "video", "url": "/api/v1/media/x/28_2", "stream": true, "audio": true},
                {"type": "image", "url": "https://example.com/e.jpg", "explicit": true},
                {"type": "video", "url": "https://example.com/f.mp4", "explicit": true}
            ])
        );
        let back: Vec<FeedMedia> = serde_json::from_value(value).unwrap();
        assert_eq!(back, media);
    }
}
