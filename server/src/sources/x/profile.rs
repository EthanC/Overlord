//! Who an account of X is, for the profile previews of the people posts
//! name. A post stores nothing of it but the author's name, picture and
//! badges: the card asks when it opens ([`crate::sources::ProfileResolver`],
//! which [`XProfiles`] is for X), [`super::XApi::profile`] finds the account,
//! at no request where a post read lately told of it, and [`profile`] reads
//! what X tells.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Datelike, Utc};
use serde::Deserialize;
use serde_json::Value;

use super::{
    ProfileOutcome, XApi,
    hashflags::Hashflags,
    post::{http, user},
    text::{TextContext, feed_text, with_emails},
    tweet::{Affiliation, TextLink, User, lenient, nullable},
};
use crate::sources::{FeedImage, FeedProfile, ProfileResolver, Profiled};

/// The name [`XProfiles`] is registered under.
pub const RESOLVER: &str = "x";

/// The longest handle X gives.
const MAX_X_HANDLE: usize = 15;

/// The year X opened. twscrape dates an account X gives no date of 1970.
const FIRST_YEAR: i32 = 2006;

/// `handle` when X can have an account by it.
pub(super) fn x_handle(handle: &str) -> Option<&str> {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    ((1..=MAX_X_HANDLE).contains(&handle.len()) && handle.bytes().all(plain)).then_some(handle)
}

/// An account as the bridge passes it on (its `profile`): twscrape's
/// `User`, of which a post's author needs only [`User`], with the label X
/// shows beside its name.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Account {
    #[serde(flatten)]
    user: User,
    /// The label X shows beside the account's name ([`User::affiliation`]).
    #[serde(deserialize_with = "lenient")]
    affiliation: Option<Affiliation>,
    /// The bio as X sends it: HTML-escaped, with `t.co` links.
    #[serde(deserialize_with = "nullable")]
    raw_description: String,
    /// The links of the bio, then the profile's own.
    #[serde(deserialize_with = "nullable")]
    description_links: Vec<TextLink>,
    #[serde(deserialize_with = "nullable")]
    location: String,
    profile_banner_url: Option<String>,
    #[serde(deserialize_with = "lenient")]
    created: Option<DateTime<Utc>>,
    friends_count: Option<u64>,
    followers_count: Option<u64>,
}

/// The profile of the account `told` of, or `None` when it is of none; the
/// hashtags of its bio have their `hashflags`.
pub(super) fn profile(told: Value, hashflags: &Hashflags) -> Option<FeedProfile> {
    let account: Account = serde_json::from_value(told).ok()?;
    if account.user.username.is_empty() {
        return None;
    }
    let named = User {
        affiliation: account.affiliation,
        ..account.user
    };
    let bio = feed_text(
        &account.raw_description,
        TextContext {
            links: &account.description_links,
            hashflags: Some(hashflags),
            ..TextContext::default()
        },
    );
    let location = account.location.trim();
    let user = user(&named);
    let page = |name: &str| user.url.as_ref().map(|url| format!("{url}/{name}"));
    Some(FeedProfile {
        banner: account
            .profile_banner_url
            .as_deref()
            .and_then(http)
            // The plain address is of the full size: 1500 px wide, less where
            // the account uploaded less, which X does not say. It makes
            // smaller ones on request (`/600x200`).
            .map(FeedImage::new),
        bio,
        location: (!location.is_empty()).then(|| with_emails(location)),
        joined_at: account.created.filter(|at| at.year() >= FIRST_YEAR),
        following: account.friends_count,
        followers: account.followers_count,
        following_url: page("following"),
        followers_url: page("followers"),
        ..FeedProfile::new(user)
    })
}

/// Tells who the accounts of X are that posts name.
pub struct XProfiles {
    api: Arc<dyn XApi>,
}

impl XProfiles {
    pub fn new(api: Arc<dyn XApi>) -> Self {
        Self { api }
    }
}

#[async_trait]
impl ProfileResolver for XProfiles {
    async fn profile(&self, handle: &str) -> anyhow::Result<Profiled> {
        let Some(handle) = x_handle(handle) else {
            return Ok(Profiled::Nothing);
        };
        Ok(match self.api.profile(handle).await? {
            ProfileOutcome::Profile(profile) => Profiled::Profile(profile),
            ProfileOutcome::Missing => Profiled::Nothing,
            ProfileOutcome::RateLimited { retry_after } => Profiled::Busy { retry_after },
        })
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use serde_json::json;

    use super::*;

    /// An account as the bridge passes it on: `User.dict()` of twscrape, with
    /// the label.
    fn profile(told: Value) -> Option<FeedProfile> {
        super::profile(told, &Hashflags::default())
    }

    fn told() -> Value {
        json!({
            "_type": "snscrape.modules.twitter.User",
            "id": 13334762,
            "id_str": "13334762",
            "username": "ada_byte",
            "displayname": "Ada Byte",
            "url": "https://x.com/ada_byte",
            "rawDescription": "Writes programs &amp; notes at https://t.co/abc\nWith @grace_h, #WomenInTech",
            "created": "2008-02-11T04:41:50+00:00",
            "followersCount": 2_600_000,
            "friendsCount": 329,
            "statusesCount": 9000,
            "location": " London ",
            "profileImageUrl": "https://pbs.twimg.com/profile_images/1/ada_normal.jpg",
            "profileBannerUrl": "https://pbs.twimg.com/profile_banners/13334762/1796679836",
            "protected": null,
            "blue": true,
            "blueType": null,
            "descriptionLinks": [
                {"url": "https://example.com/notes", "text": "example.com/notes", "tcourl": "https://t.co/abc"},
                {"url": "http://example.com", "text": "example.com", "tcourl": "https://t.co/xyz"}
            ],
            "affiliation": {
                "userLabelType": "BusinessLabel",
                "description": "Engines",
                "badge": {"url": "https://pbs.twimg.com/profile_images/2/engines_bigger.jpg"},
                "url": {"url": "https://twitter.com/engines", "urlType": "DeepLink"}
            }
        })
    }

    #[test]
    fn reads_an_account_as_a_profile() {
        let profile = profile(told()).unwrap();
        assert_eq!(
            serde_json::to_value(&profile).unwrap(),
            json!({
                "user": {
                    "name": "Ada Byte",
                    "handle": "ada_byte",
                    "avatar": "https://pbs.twimg.com/profile_images/1/ada.jpg",
                    "url": "https://x.com/ada_byte",
                    "badges": [
                        {"label": "Verified", "icon": "check", "tone": "info"},
                        {
                            "label": "Engines",
                            "image": "https://pbs.twimg.com/profile_images/2/engines.jpg",
                            "handle": "engines",
                            "url": "https://x.com/engines"
                        }
                    ]
                },
                "banner": {
                    "url": "https://pbs.twimg.com/profile_banners/13334762/1796679836"
                },
                "bio": [
                    {"text": "Writes programs & notes at "},
                    {"text": "example.com/notes", "link": "https://example.com/notes"},
                    {"text": "\nWith "},
                    {"text": "@grace_h", "link": "https://x.com/grace_h"},
                    {"text": ", "},
                    {"text": "#WomenInTech", "link": "https://x.com/hashtag/WomenInTech"}
                ],
                "location": "London",
                "joined_at": "2008-02-11T04:41:50Z",
                "following": 329,
                "followers": 2_600_000,
                "following_url": "https://x.com/ada_byte/following",
                "followers_url": "https://x.com/ada_byte/followers"
            })
        );
    }

    #[test]
    fn a_hashtag_of_the_bio_has_its_hashflag() {
        let flags = Hashflags::running(&["womenintech"]);
        let bio = super::profile(told(), &flags).unwrap().bio;
        let Some(crate::sources::FeedText::Rich(spans)) = bio else {
            panic!("expected spans, got {bio:?}");
        };
        let last = spans.last().unwrap();
        assert_eq!(last.text, "#WomenInTech");
        assert!(last.icon.is_some());
        assert_eq!(spans.iter().filter(|span| span.icon.is_some()).count(), 1);
    }

    #[test]
    fn links_the_email_addresses_of_the_bio_and_the_location() {
        let mut account = told();
        account["rawDescription"] = json!("Ads: ads@example.com");
        account["location"] = json!("ada@example.com");
        let shown = serde_json::to_value(profile(account).unwrap()).unwrap();
        assert_eq!(
            shown["bio"],
            json!([
                {"text": "Ads: "},
                {"text": "ads@example.com", "link": "mailto:ads@example.com"}
            ])
        );
        assert_eq!(
            shown["location"],
            json!([{"text": "ada@example.com", "link": "mailto:ada@example.com"}])
        );
    }

    #[test]
    fn leaves_out_what_x_does_not_tell() {
        // What twscrape makes of an account X tells little of: a date of 1970.
        let profile_of = |told: Value| profile(told);
        let bare = profile_of(json!({
            "username": "quiet",
            "displayname": "",
            "rawDescription": "",
            "created": "1970-01-01T00:00:00+00:00",
            "location": "  ",
            "profileImageUrl": "",
            "profileBannerUrl": null,
            "descriptionLinks": null,
            "affiliation": null
        }))
        .unwrap();
        let shown = serde_json::to_value(&bare).unwrap();
        assert_eq!(shown["user"]["handle"], "quiet");
        assert_eq!(shown.as_object().unwrap().len(), 1, "{shown}");

        // Nothing of a banner whose address is none, or of a label that is odd.
        let mut odd = told();
        odd["profileBannerUrl"] = json!("javascript:alert(1)");
        odd["affiliation"] = json!("Engines");
        odd["created"] = json!("lately");
        let odd = profile_of(odd).unwrap();
        assert_eq!((odd.banner, odd.joined_at), (None, None));
        assert_eq!(odd.user.badges.len(), 1);

        // No account at all.
        for none in [json!({}), json!({"username": ""}), json!([]), json!("ada")] {
            assert_eq!(profile_of(none.clone()), None, "{none}");
        }
    }

    #[test]
    fn a_handle_of_x_is_short_and_plain() {
        for handle in ["a", "ada_byte", "ABCDEFGHIJKLMNO", "_1"] {
            assert_eq!(x_handle(handle), Some(handle));
        }
        for none in ["", "ABCDEFGHIJKLMNOP", "ada.byte", "ada-byte", "ådå"] {
            assert_eq!(x_handle(none), None, "{none:?}");
        }
    }

    #[test]
    fn a_date_before_x_is_none() {
        let mut early = told();
        early["created"] = json!("2006-03-21T20:50:14+00:00");
        assert_eq!(
            profile(early).unwrap().joined_at,
            Some(Utc.with_ymd_and_hms(2006, 3, 21, 20, 50, 14).unwrap())
        );
    }
}
