//! Whom the people the account follows have followed since they were last
//! asked about.
//!
//! GitHub tells whom someone follows and never since when, and its API has no
//! event of it, so a follow is found by comparing what someone's list holds
//! with what it held. It is dated when it is found. What someone followed
//! before they were first asked about is not shown: nothing tells when it was.
//!
//! The lists differ by API. GraphQL gives the people followed, the newest
//! first, and leaves organizations out. REST gives both, in the order the
//! accounts were made: a list to be read whole.

use std::collections::BTreeMap;

use anyhow::Context;
use chrono::{DateTime, TimeDelta, Utc};
use reqwest::{
    StatusCode,
    header::{ETAG, LINK},
};
use serde::{Deserialize, Serialize};

use super::{
    GitHubAction,
    activity::{Happening, Target},
    client::{Answer, GitHub, Refusal},
    valid_login,
};
use crate::sources::FeedUser;

/// The most pages (of 100) read to find the organizations someone follows.
/// Those of someone who follows more accounts are left out: of a list read in
/// part, nothing tells what is new.
const PAGES: u32 = 5;

/// An account someone follows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Followed {
    pub id: u64,
    pub login: String,
    pub avatar: Option<String>,
    pub organization: bool,
}

/// Whom someone follows, as read.
#[derive(Debug)]
pub(super) struct Following {
    pub id: u64,
    pub author: FeedUser,
    /// The people followed last, newest first.
    pub people: Vec<Followed>,
    /// How many people they follow.
    pub total: u64,
    /// All organizations they follow; `None` when that could not be told.
    pub organizations: Option<Vec<Followed>>,
}

/// Whom someone followed when they were last asked about, by id.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Known {
    people: Vec<u64>,
    total: u64,
    /// `None` until their organizations were read.
    organizations: Option<Vec<u64>>,
}

/// What is known of each person, by id. Saved with the feed.
pub(super) type Seen = BTreeMap<u64, Known>;

/// The people of `read` (newest first) followed since `known`: those before
/// the first known one. One further down only moved up as others were unfollowed.
fn newer<'a>(known: &Known, read: &'a [Followed], total: u64) -> &'a [Followed] {
    match read.iter().position(|one| known.people.contains(&one.id)) {
        Some(at) => &read[..at],
        // More are new than are read, or all those known were unfollowed.
        None if total > known.total => read,
        None => &[],
    }
}

/// The follows in `read` that are not in `seen`, dated `now`, and what is
/// known from then on. Someone not in `seen` has none yet.
pub(super) fn news(
    seen: &Seen,
    read: Vec<Following>,
    now: DateTime<Utc>,
) -> (Vec<Happening>, Seen) {
    let mut found = Vec::new();
    let mut next = seen.clone();
    for following in read {
        let known = seen.get(&following.id);
        let people = known.map_or(&[][..], |known| {
            newer(known, &following.people, following.total)
        });
        let held = known.and_then(|known| known.organizations.as_ref());
        let organizations = following.organizations.iter().flatten();
        let organizations =
            organizations.filter(|one| held.is_some_and(|held| !held.contains(&one.id)));
        for followed in people.iter().chain(organizations) {
            // A moment apart, so that they stay in order and by person.
            let after = TimeDelta::milliseconds(i64::try_from(found.len()).unwrap_or(0));
            found.push(Happening {
                // One followed again moves up instead of showing twice.
                external_id: format!("follow:{}:{}", following.id, followed.id),
                at: now - after,
                author: following.author.clone(),
                unnamed: false,
                action: GitHubAction::Followed,
                target: Target::Account(followed.clone()),
                forked_from: None,
                url: None,
                subject: None,
            });
        }
        let ids = |all: &[Followed]| all.iter().map(|one| one.id).collect();
        let known = Known {
            people: ids(&following.people),
            total: following.total,
            organizations: following
                .organizations
                .as_deref()
                .map(ids)
                .or_else(|| held.cloned()),
        };
        next.insert(following.id, known);
    }
    (found, next)
}

/// A page of whom someone follows, kept to be asked for again at no cost.
#[derive(Debug, Clone)]
pub(super) struct Page {
    etag: String,
    organizations: Vec<Followed>,
    more: bool,
}

#[derive(Deserialize)]
struct Account {
    id: u64,
    login: String,
    avatar_url: Option<String>,
    #[serde(rename = "type")]
    kind: String,
}

impl GitHub {
    /// The organizations each of the people with `logins` follows, by login.
    /// Someone it cannot be told of is left out.
    pub(super) async fn followed_organizations(
        &self,
        logins: Vec<String>,
    ) -> Answer<BTreeMap<String, Vec<Followed>>> {
        let told = self
            .in_batches(logins, 1, |batch| async move {
                let mut told = Vec::new();
                for login in batch {
                    match self.organizations_of(&login).await {
                        Ok(Some(organizations)) => told.push((login, organizations)),
                        Ok(None) => {}
                        Err(Refusal::Failed(err)) => {
                            tracing::warn!("skipping whom someone on GitHub follows: {err:#}");
                        }
                        Err(refusal) => return Err(refusal),
                    }
                }
                Ok(told)
            })
            .await?;
        Ok(told.into_iter().flatten().collect())
    }

    async fn organizations_of(&self, login: &str) -> Answer<Option<Vec<Followed>>> {
        let Some(login) = valid_login(login) else {
            return Ok(None);
        };
        let mut all = Vec::new();
        for number in 1..=PAGES {
            let path = format!("/users/{login}/following?per_page=100&page={number}");
            let page = self.following_page(path).await?;
            all.extend(page.organizations);
            if !page.more {
                return Ok(Some(all));
            }
        }
        Ok(None)
    }

    async fn following_page(&self, path: String) -> Answer<Page> {
        let held = self.following.lock().await.get(&path).cloned();
        let etag = held.as_ref().map(|page| page.etag.as_str());
        let response = self.get(&path, etag).await?;
        if response.status() == StatusCode::NOT_MODIFIED
            && let Some(held) = held
        {
            return Ok(held);
        }
        let header = |name| {
            let value = response.headers().get(name)?;
            value.to_str().ok().map(str::to_owned)
        };
        let etag = header(ETAG);
        let next = header(LINK).is_some_and(|links| links.contains("rel=\"next\""));
        let accounts: Vec<Account> = response
            .json()
            .await
            .context("reading whom someone follows")?;
        let mut page = Page {
            etag: String::new(),
            // A page that was full is not known to be the last once it is held.
            more: next || accounts.len() >= 100,
            organizations: accounts
                .into_iter()
                .filter(|account| account.kind == "Organization")
                .map(|account| Followed {
                    id: account.id,
                    login: account.login,
                    avatar: account.avatar_url,
                    organization: true,
                })
                .collect(),
        };
        if let Some(etag) = etag {
            page.etag = etag;
            self.following.lock().await.insert(path, page.clone());
        }
        Ok(page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accounts(ids: &[u64], organization: bool) -> Vec<Followed> {
        let account = |id: &u64| Followed {
            id: *id,
            login: format!("a{id}"),
            avatar: None,
            organization,
        };
        ids.iter().map(account).collect()
    }

    fn following(people: &[u64], total: u64, organizations: Option<&[u64]>) -> Following {
        Following {
            id: 7,
            author: FeedUser::new("").handle("ada"),
            people: accounts(people, false),
            total,
            organizations: organizations.map(|ids| accounts(ids, true)),
        }
    }

    /// The ids of the follows found when `read` comes after `before`.
    fn found(before: Following, read: Following) -> Vec<String> {
        let now = Utc::now();
        let (none, seen) = news(&Seen::new(), vec![before], now);
        assert!(none.is_empty(), "the first look says who is new to nobody");
        let (found, _) = news(&seen, vec![read], now);
        assert!(found.is_sorted_by(|a, b| a.at > b.at));
        let ids = found.into_iter().map(|did| did.external_id);
        ids.collect()
    }

    #[test]
    fn finds_whom_someone_followed_since() {
        let before = || following(&[3, 2, 1], 3, Some(&[20]));
        assert!(found(before(), before()).is_empty());
        assert_eq!(
            found(before(), following(&[5, 4, 3, 2], 5, Some(&[10, 20]))),
            ["follow:7:5", "follow:7:4", "follow:7:10"]
        );
        // The first ever.
        assert_eq!(
            found(following(&[], 0, Some(&[])), following(&[1], 1, Some(&[]))),
            ["follow:7:1"]
        );
        // More than are read at a time.
        assert_eq!(
            found(before(), following(&[9, 8], 12, None)),
            ["follow:7:9", "follow:7:8"]
        );
    }

    #[test]
    fn an_unfollow_is_no_follow() {
        let before = || following(&[5, 4], 9, Some(&[10, 20]));
        // Older ones move up into what is read.
        assert!(found(before(), following(&[4, 3], 8, Some(&[20]))).is_empty());
        assert!(found(before(), following(&[3, 2], 7, Some(&[]))).is_empty());
    }

    #[test]
    fn what_could_not_be_read_stays_known() {
        let now = Utc::now();
        let (_, seen) = news(&Seen::new(), vec![following(&[1], 1, None)], now);
        // Read for the first time: none is new.
        let (found, seen) = news(&seen, vec![following(&[1], 1, Some(&[10]))], now);
        assert!(found.is_empty());
        let (_, seen) = news(&seen, vec![following(&[1], 1, None)], now);
        let (found, seen) = news(&seen, vec![following(&[1], 1, Some(&[10, 11]))], now);
        assert_eq!(found.len(), 1);
        // As it is saved with the feed.
        let saved = serde_json::to_value(&seen).unwrap();
        assert_eq!(serde_json::from_value::<Seen>(saved).unwrap(), seen);
    }
}
