//! Who an account of GitHub is, for the profile previews of the people items
//! name: asked as a card opens ([`ProfileResolver`]) and kept for a while.

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    account,
    client::{GitHub, Refusal},
    valid_login,
};
use crate::sources::{FeedProfile, ProfileResolver, Profiled, kept::Known};

/// The name [`GitHubProfiles`] is registered under.
pub const RESOLVER: &str = "github";

/// How long who an account is is kept.
pub(super) const PROFILE_KEPT: Duration = Duration::from_secs(15 * 60);

const PROFILE: &str = "query($login:String!){user(login:$login){\
    login name avatarUrl bio location createdAt \
    following{totalCount} followers{totalCount}}}";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct User {
    login: String,
    name: Option<String>,
    avatar_url: Option<String>,
    bio: Option<String>,
    location: Option<String>,
    created_at: Option<DateTime<Utc>>,
    following: Option<Count>,
    followers: Option<Count>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Count {
    total_count: u64,
}

fn profile(told: &Value) -> Option<FeedProfile> {
    let told = User::deserialize(told).ok()?;
    let page = |tab: &str| format!("https://github.com/{}?tab={tab}", told.login);
    let written = |text: &Option<String>| {
        let text = text.as_deref().unwrap_or_default().trim();
        (!text.is_empty()).then(|| text.into())
    };
    Some(FeedProfile {
        bio: written(&told.bio),
        location: written(&told.location),
        joined_at: told.created_at,
        following: told.following.map(|count| count.total_count),
        followers: told.followers.map(|count| count.total_count),
        following_url: Some(page("following")),
        followers_url: Some(page("followers")),
        ..FeedProfile::new(account(
            &told.login,
            told.name.as_deref(),
            told.avatar_url.as_deref(),
        ))
    })
}

/// Tells who the accounts of GitHub are that items name.
pub struct GitHubProfiles {
    github: Arc<GitHub>,
}

impl GitHubProfiles {
    pub fn new(github: Arc<GitHub>) -> Self {
        Self { github }
    }
}

#[async_trait]
impl ProfileResolver for GitHubProfiles {
    async fn profile(&self, handle: &str) -> anyhow::Result<Profiled> {
        let Some(login) = valid_login(handle) else {
            return Ok(Profiled::Nothing);
        };
        let answer = |known| match known {
            Known::Answer(Some(profile)) => Profiled::Profile(Box::new(profile)),
            Known::Answer(None) => Profiled::Nothing,
            Known::Held(wait) => Profiled::Busy {
                retry_after: Some(wait),
            },
        };
        // GitHub's logins are the same in any case.
        let key = login.to_ascii_lowercase();
        let kept = &self.github.profiles;
        if let Some(known) = kept.known(&key) {
            return Ok(answer(known));
        }
        let _asking = kept.turn().await;
        // Another card may have asked the same while this one waited.
        if let Some(known) = kept.known(&key) {
            return Ok(answer(known));
        }
        match self.github.query(PROFILE, json!({ "login": login })).await {
            Ok(reply) => {
                let profile = profile(&reply.data["user"]);
                // That there is no such account is kept too, but not that
                // GitHub failed to look.
                if profile.is_some() || reply.is_missing(&["user"]) {
                    kept.keep(key, profile.clone());
                }
                Ok(answer(Known::Answer(profile)))
            }
            Err(Refusal::RateLimited { retry_after }) => {
                kept.hold(retry_after);
                Ok(Profiled::Busy { retry_after })
            }
            Err(refusal) => Err(refusal.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_an_account_as_a_profile() {
        let told = json!({
            "login": "ada",
            "name": "Ada Byte",
            "avatarUrl": "https://avatars.githubusercontent.com/u/7?v=4",
            "bio": "Counts things.\n",
            "location": "London",
            "createdAt": "2011-09-03T15:26:22Z",
            "following": {"totalCount": 0},
            "followers": {"totalCount": 335_892}
        });
        assert_eq!(
            serde_json::to_value(profile(&told).unwrap()).unwrap(),
            json!({
                "user": {
                    "name": "Ada Byte",
                    "handle": "ada",
                    "avatar": "https://avatars.githubusercontent.com/u/7?v=4",
                    "url": "https://github.com/ada"
                },
                "bio": "Counts things.",
                "location": "London",
                "joined_at": "2011-09-03T15:26:22Z",
                "following": 0,
                "followers": 335_892,
                "following_url": "https://github.com/ada?tab=following",
                "followers_url": "https://github.com/ada?tab=followers"
            })
        );
    }

    #[test]
    fn leaves_out_what_an_account_does_not_tell() {
        let told = json!({"login": "quiet", "name": null, "bio": " ", "location": null});
        let shown = serde_json::to_value(profile(&told).unwrap()).unwrap();
        assert_eq!(shown["user"]["name"], "");
        for absent in ["bio", "location", "joined_at", "following", "followers"] {
            assert!(shown.get(absent).is_none(), "{absent}: {shown}");
        }
        assert_eq!(profile(&Value::Null), None);
    }
}
