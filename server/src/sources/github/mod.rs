//! GitHub: the activity GitHub's home page shows, read-only.
//!
//! ```text
//! github_activity ─▶ people.rs  (GraphQL: the followed people's stars and repositories)
//!                 ─▶ follows.rs (GraphQL and REST: whom they followed since the last look)
//!    (Source)     ─▶ events.rs  (REST: received_events, for releases, issues, pull requests)
//!                 ─▶ details.rs (GraphQL: what the repositories, accounts and pull requests are)
//! ```
//!
//! `GET /users/{username}/received_events` tells what anyone does in the
//! repositories of the organizations an account follows, and some of what the
//! people it follows do, but few of their stars. So stars and new repositories
//! come from the people themselves, over GraphQL, and releases, issues and pull
//! requests from the events.
//!
//! Every request is made by [`GitHub`], with the token in `GITHUB_TOKEN`,
//! whose account is the one read for.

mod activity;
mod client;
mod details;
mod events;
mod follows;
mod people;
mod profile;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use activity::GitHubActivitySource;
pub use client::GitHub;
pub use profile::{GitHubProfiles, RESOLVER};

use super::{FeedBadge, FeedBadgeIcon, FeedUser};

/// Something someone did on GitHub: the payload of `github_activity`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GitHubActivity {
    /// Who did it. The `name` is empty for someone who has set none: GitHub
    /// then knows them by their login, the `handle`.
    pub author: FeedUser,
    pub action: GitHubAction,
    /// The page of what it was done to (`https`): the issue, the release, the
    /// account followed, or the repository itself. The context menu copies it.
    pub url: String,
    /// It in words, such as `starred rust-lang/rust`: what a notification says.
    pub summary: String,
    /// The issue, pull request or release it was done to; none when it was
    /// done to the repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub subject: Option<GitHubSubject>,
    /// The repository it was done to or in; when one was forked, the fork.
    /// None when an account was followed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub repository: Option<GitHubRepository>,
    /// The repository a fork was made of, unless it is gone or cannot be seen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub forked_from: Option<GitHubRepository>,
    /// The person or organization followed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub followed: Option<GitHubAccount>,
}

/// What was done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum GitHubAction {
    Starred,
    Created,
    Forked,
    Followed,
    Released,
    IssueOpened,
    IssueClosed,
    IssueReopened,
    PullRequestOpened,
    PullRequestClosed,
    PullRequestMerged,
    PullRequestReopened,
}

/// An issue, a pull request or a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GitHubSubject {
    pub title: String,
    /// The number of an issue or a pull request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub number: Option<u64>,
}

/// A repository, as a card shows it. One the token cannot read has its name
/// and link alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GitHubRepository {
    /// Its owner and name, such as `rust-lang/rust`.
    pub name: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    /// The language most of it is written in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub language: Option<GitHubLanguage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub stars: Option<u64>,
    /// The picture of its owner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub avatar: Option<String>,
    /// Whether its owner is an organization, whose picture GitHub shows square.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub organization: bool,
}

/// A person or an organization, as a card shows one. Of one GitHub tells
/// nothing of, the handle, link and picture alone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GitHubAccount {
    /// The `name` is empty for one that has set none.
    pub user: FeedUser,
    /// Whether it is an organization, whose picture GitHub shows square.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub organization: bool,
    /// What it says of itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bio: Option<String>,
    /// How many public repositories it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub repositories: Option<u64>,
    /// How many follow a person. GitHub tells it of no organization here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub followers: Option<u64>,
}

/// A programming language.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct GitHubLanguage {
    pub name: String,
    /// The colour GitHub gives it, such as `#dea584`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub color: Option<String>,
}

impl GitHubRepository {
    /// The repository of which only the `name` is known.
    fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            url: format!("https://github.com/{name}"),
            description: None,
            language: None,
            stars: None,
            avatar: None,
            organization: false,
        }
    }
}

/// The longest login GitHub gives: 39 characters, and more to the accounts a
/// company manages (`name_company`).
const MAX_LOGIN: usize = 64;

/// `login` when GitHub can have an account by it.
fn valid_login(login: &str) -> Option<&str> {
    let plain = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_');
    ((1..=MAX_LOGIN).contains(&login.len()) && !login.starts_with('-') && login.bytes().all(plain))
        .then_some(login)
}

/// The account with `login`, as an item's author, with the `name` it has set.
/// An app (`dependabot[bot]`) is named without its suffix, by a badge in its
/// place, and has no handle: a person may have the same one.
fn account(login: &str, name: Option<&str>, avatar: Option<&str>) -> FeedUser {
    let user = match login.strip_suffix("[bot]") {
        Some(app) => FeedUser {
            badges: vec![FeedBadge::new("Bot").icon(FeedBadgeIcon::Bot)],
            ..FeedUser::new(app).url(format!("https://github.com/apps/{app}"))
        },
        None => FeedUser::new(name.unwrap_or_default().trim())
            .handle(login)
            .url(format!("https://github.com/{login}")),
    };
    match avatar.and_then(picture) {
        Some(avatar) => user.avatar(avatar),
        None => user,
    }
}

/// The address of an account's picture, only when `https`. GitHub gives it
/// without a size, which is the largest it has (460 px).
fn picture(url: &str) -> Option<String> {
    // The one in an event ends in an empty query.
    let url = url.trim().trim_end_matches('?');
    url.starts_with("https://").then(|| url.to_owned())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn an_account_is_known_by_its_login() {
        let ada = account(
            "ada-byte",
            Some(" Ada Byte "),
            Some("https://avatars.githubusercontent.com/u/7?"),
        );
        assert_eq!(
            serde_json::to_value(ada).unwrap(),
            json!({
                "name": "Ada Byte",
                "handle": "ada-byte",
                "avatar": "https://avatars.githubusercontent.com/u/7",
                "url": "https://github.com/ada-byte"
            })
        );
        let quiet = account("ada", None, Some("javascript:alert(1)"));
        assert_eq!(quiet.name, "");
        assert_eq!(quiet.avatar, None, "only https");
    }

    #[test]
    fn an_app_has_a_badge_and_no_handle() {
        let bot = account("dependabot[bot]", None, None);
        assert_eq!(
            serde_json::to_value(bot).unwrap(),
            json!({
                "name": "dependabot",
                "url": "https://github.com/apps/dependabot",
                "badges": [{"label": "Bot", "icon": "bot"}]
            })
        );
    }

    #[test]
    fn a_login_is_plain() {
        for login in ["a", "ada-byte", "Ada42", "ada_engines"] {
            assert_eq!(valid_login(login), Some(login));
        }
        for none in ["", "-ada", "ada.byte", "ada/repos", "ådå", &"a".repeat(65)] {
            assert_eq!(valid_login(none), None, "{none:?}");
        }
    }
}
