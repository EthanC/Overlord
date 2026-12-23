//! The size X serves a picture at. X keeps the pictures of posts and cards, and
//! the posters of videos, in several sizes on `pbs.twimg.com`, and the address
//! names the one wanted (`?name=small`). An address without a name gets
//! `medium`: 1200 px at most on its longer side, and encoded once more.
//! Overlord shows the original, in a feed as in the media viewer.

use reqwest::Url;

/// The folders of `pbs.twimg.com` whose pictures have an original to ask for
/// by name. Profile pictures are not among them: X answers 404 to a `name` on
/// one (`avatar` in `post.rs` has their original).
const SIZED: [&str; 5] = [
    "media",
    "ext_tw_video_thumb",
    "amplify_video_thumb",
    "tweet_video_thumb",
    "card_img",
];

/// `url` as the address of the picture at its original size (`name=orig`, in
/// place of any size it names), where X keeps sizes of it. Any other address
/// comes back as it is.
pub(super) fn original(url: &str) -> String {
    let Ok(mut parsed) = Url::parse(url) else {
        return url.to_owned();
    };
    let folder = parsed
        .path_segments()
        .and_then(|mut segments| segments.next());
    let sized = parsed.host_str() == Some("pbs.twimg.com")
        && folder.is_some_and(|folder| SIZED.contains(&folder));
    if !sized {
        return url.to_owned();
    }
    let kept: Vec<(String, String)> = parsed
        .query_pairs()
        .filter(|(key, _)| key != "name")
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    parsed
        .query_pairs_mut()
        .clear()
        .extend_pairs(kept)
        .append_pair("name", "orig");
    parsed.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_for_the_original_where_x_keeps_sizes() {
        for (url, expected) in [
            (
                "https://pbs.twimg.com/media/a.jpg",
                "https://pbs.twimg.com/media/a.jpg?name=orig",
            ),
            (
                "https://pbs.twimg.com/media/a.png",
                "https://pbs.twimg.com/media/a.png?name=orig",
            ),
            (
                "https://pbs.twimg.com/media/a?format=jpg&name=small",
                "https://pbs.twimg.com/media/a?format=jpg&name=orig",
            ),
            (
                "https://pbs.twimg.com/media/a.jpg?name=thumb",
                "https://pbs.twimg.com/media/a.jpg?name=orig",
            ),
            (
                "https://pbs.twimg.com/ext_tw_video_thumb/1/pu/img/b.jpg",
                "https://pbs.twimg.com/ext_tw_video_thumb/1/pu/img/b.jpg?name=orig",
            ),
            (
                "https://pbs.twimg.com/amplify_video_thumb/1/img/b.jpg",
                "https://pbs.twimg.com/amplify_video_thumb/1/img/b.jpg?name=orig",
            ),
            (
                "https://pbs.twimg.com/tweet_video_thumb/c.jpg",
                "https://pbs.twimg.com/tweet_video_thumb/c.jpg?name=orig",
            ),
            (
                "https://pbs.twimg.com/card_img/8/a?name=800x419&format=jpg",
                "https://pbs.twimg.com/card_img/8/a?format=jpg&name=orig",
            ),
        ] {
            assert_eq!(original(url), expected, "{url}");
            // Asking twice changes nothing.
            assert_eq!(original(expected), expected, "{expected}");
        }
    }

    #[test]
    fn leaves_every_other_address_alone() {
        for url in [
            // X answers 404 to a name on a profile picture.
            "https://pbs.twimg.com/profile_images/1/a.jpg",
            "https://pbs.twimg.com/profile_banners/1/2",
            "https://pbs.twimg.com/",
            "https://video.twimg.com/tweet_video/c.mp4",
            "https://example.com/media/a.jpg",
            "https://media.example.com/a.jpg?name=small",
            "/demo/a.jpg",
            "data:image/png;base64,AAAA",
            "",
        ] {
            assert_eq!(original(url), url);
        }
    }
}
