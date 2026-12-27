//! What the people the account follows do: the repositories they star, create
//! and fork, as GitHub's own feed shows. No event tells the account of most of
//! it (see the module's documentation), so it is read from the people
//! themselves: the newest few of each.

use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    GitHubAction, account,
    activity::Happening,
    client::{Answer, GitHub},
};

/// How often the people are asked about. Each round takes GitHub a while: 20
/// seconds of its time for 49 people, measured on 2026-12-26.
pub(super) const PEOPLE_INTERVAL: Duration = Duration::from_secs(5 * 60);

/// The most people asked about in one round, to stay under the minute of
/// GraphQL time GitHub allows in a minute. An account that follows more has
/// them take turns.
const PEOPLE_A_ROUND: usize = 100;

/// The most people asked about in one request: GitHub gives up on one that
/// takes it 10 seconds, which 20 people came near.
const PEOPLE_A_REQUEST: usize = 10;

/// The most items a round brings, the newest: a person who last starred
/// something years ago has no place in the feed.
const ITEMS_A_ROUND: usize = 100;

/// The people the account follows, a hundred at a time.
const FOLLOWED: &str = "query($after:String){viewer{following(first:100,after:$after){\
    pageInfo{hasNextPage endCursor} nodes{id}}}}";

const STARS: &str = "starredRepositories(first:10,orderBy:{field:STARRED_AT,direction:DESC}){\
    edges{starredAt node{databaseId nameWithOwner}}}";

const REPOSITORIES: &str = "repositories(first:5,ownerAffiliations:OWNER,\
    orderBy:{field:CREATED_AT,direction:DESC}){\
    nodes{databaseId nameWithOwner createdAt isFork parent{nameWithOwner}}}";

/// Which of the people's doings to show.
#[derive(Debug, Clone, Copy)]
pub(super) struct Kinds {
    pub stars: bool,
    /// Repositories created and forked.
    pub repositories: bool,
}

impl GitHub {
    /// What the people the account follows did lately, of `kinds`; `round`
    /// counts the rounds, for an account that follows more people than one asks
    /// about.
    pub(super) async fn followed(&self, kinds: Kinds, round: usize) -> Answer<Vec<Happening>> {
        let people = turn(self.followed_ids().await?, round);
        let query = question(kinds);
        let query = query.as_str();
        let told = self
            .in_batches(people, PEOPLE_A_REQUEST, |ids| async move {
                Ok(self.query(query, json!({ "ids": ids })).await?.data)
            })
            .await?;
        let mut found: Vec<Happening> = told
            .iter()
            .filter_map(|data| data["nodes"].as_array())
            .flatten()
            .flat_map(read)
            .collect();
        found.sort_by_key(|happening| std::cmp::Reverse(happening.at));
        found.truncate(ITEMS_A_ROUND);
        Ok(found)
    }

    async fn followed_ids(&self) -> Answer<Vec<String>> {
        let mut ids = Vec::new();
        let mut after = Value::Null;
        loop {
            let reply = self.query(FOLLOWED, json!({ "after": after })).await?;
            let following = &reply.data["viewer"]["following"];
            let nodes = following["nodes"].as_array().into_iter().flatten();
            ids.extend(nodes.filter_map(|node| node["id"].as_str().map(str::to_owned)));
            if following["pageInfo"]["hasNextPage"] != true {
                return Ok(ids);
            }
            after = following["pageInfo"]["endCursor"].clone();
        }
    }
}

/// The people asked about in the `round`th round.
fn turn(mut people: Vec<String>, round: usize) -> Vec<String> {
    let rounds = people.len().div_ceil(PEOPLE_A_ROUND).max(1);
    let start = round % rounds * PEOPLE_A_ROUND;
    people.drain(..start);
    people.truncate(PEOPLE_A_ROUND);
    people
}

fn question(kinds: Kinds) -> String {
    let stars = if kinds.stars { STARS } else { "" };
    let repositories = if kinds.repositories { REPOSITORIES } else { "" };
    format!(
        "query($ids:[ID!]!){{nodes(ids:$ids){{... on User{{\
         databaseId login name avatarUrl {stars} {repositories}}}}}}}"
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Person {
    database_id: u64,
    login: String,
    name: Option<String>,
    avatar_url: Option<String>,
    #[serde(default)]
    starred_repositories: Option<Stars>,
    #[serde(default)]
    repositories: Option<Repositories>,
}

#[derive(Deserialize)]
struct Stars {
    edges: Vec<Option<Star>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Star {
    starred_at: DateTime<Utc>,
    node: Starred,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Starred {
    database_id: u64,
    name_with_owner: String,
}

#[derive(Deserialize)]
struct Repositories {
    nodes: Vec<Option<Owned>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Owned {
    database_id: u64,
    name_with_owner: String,
    created_at: DateTime<Utc>,
    is_fork: bool,
    /// What it was forked from, unless that is gone or cannot be seen.
    parent: Option<Parent>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Parent {
    name_with_owner: String,
}

/// What a person GitHub told of did. Someone who is gone did nothing.
fn read(told: &Value) -> Vec<Happening> {
    if told.is_null() {
        return Vec::new();
    }
    let person = match Person::deserialize(told) {
        Ok(person) => person,
        Err(err) => {
            tracing::warn!("skipping a person of GitHub's that cannot be read: {err}");
            return Vec::new();
        }
    };
    let author = account(
        &person.login,
        person.name.as_deref(),
        person.avatar_url.as_deref(),
    );
    let stars = person.starred_repositories.map_or(vec![], |s| s.edges);
    let stars = stars.into_iter().flatten().map(|star| Happening {
        // A repository starred again moves up instead of showing twice.
        external_id: format!("star:{}:{}", person.database_id, star.node.database_id),
        at: star.starred_at,
        author: author.clone(),
        unnamed: false,
        action: GitHubAction::Starred,
        repository: star.node.name_with_owner,
        forked_from: None,
        url: None,
        subject: None,
    });
    let owned = person.repositories.map_or(vec![], |r| r.nodes);
    let owned = owned.into_iter().flatten().map(|repository| {
        let action = if repository.is_fork {
            GitHubAction::Forked
        } else {
            GitHubAction::Created
        };
        Happening {
            external_id: format!("repository:{}", repository.database_id),
            at: repository.created_at,
            author: author.clone(),
            unnamed: false,
            action,
            repository: repository.name_with_owner,
            forked_from: repository.parent.map(|parent| parent.name_with_owner),
            url: None,
            subject: None,
        }
    });
    stars.chain(owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_a_person_did() {
        let told = json!({
            "databaseId": 7,
            "login": "ada",
            "name": "Ada Byte",
            "avatarUrl": "https://avatars.githubusercontent.com/u/7?v=4",
            "starredRepositories": {"edges": [
                {"starredAt": "2026-12-23T07:16:46Z", "node": {"databaseId": 11, "nameWithOwner": "engines/loom"}},
                // One the token may not see.
                null
            ]},
            "repositories": {"nodes": [
                {
                    "databaseId": 12, "nameWithOwner": "ada/notes",
                    "createdAt": "2026-12-22T00:00:00Z", "isFork": false, "parent": null
                },
                {
                    "databaseId": 13, "nameWithOwner": "ada/loom",
                    "createdAt": "2026-12-21T00:00:00Z", "isFork": true,
                    "parent": {"nameWithOwner": "engines/loom"}
                },
                {
                    "databaseId": 14, "nameWithOwner": "ada/lost",
                    "createdAt": "2026-12-20T00:00:00Z", "isFork": true, "parent": null
                }
            ]}
        });
        let did: Vec<_> = read(&told)
            .into_iter()
            .map(|did| {
                assert_eq!(did.author.handle.as_deref(), Some("ada"));
                assert_eq!(did.author.name, "Ada Byte");
                (did.external_id, did.action, did.repository, did.forked_from)
            })
            .collect();
        let row = |id: &str, action, repository: &str, forked_from: Option<&str>| {
            (
                id.to_owned(),
                action,
                repository.to_owned(),
                forked_from.map(str::to_owned),
            )
        };
        assert_eq!(
            did,
            [
                row("star:7:11", GitHubAction::Starred, "engines/loom", None),
                row("repository:12", GitHubAction::Created, "ada/notes", None),
                row(
                    "repository:13",
                    GitHubAction::Forked,
                    "ada/loom",
                    Some("engines/loom")
                ),
                row("repository:14", GitHubAction::Forked, "ada/lost", None),
            ]
        );
        assert!(read(&Value::Null).is_empty());
        assert!(read(&json!({"login": 3})).is_empty());
    }

    #[test]
    fn asks_only_for_the_kinds_wanted() {
        let both = question(Kinds {
            stars: true,
            repositories: true,
        });
        assert!(both.contains("starredRepositories") && both.contains(" repositories("));
        let stars = question(Kinds {
            stars: true,
            repositories: false,
        });
        assert!(stars.contains("starredRepositories") && !stars.contains(" repositories("));
        for query in [both, stars] {
            assert_eq!(query.matches('{').count(), query.matches('}').count());
        }
    }

    #[test]
    fn many_people_take_turns() {
        let people = |range: std::ops::Range<usize>| range.map(|n| n.to_string()).collect();
        let few: Vec<String> = people(0..3);
        assert_eq!(turn(few.clone(), 0), few);
        assert_eq!(turn(few.clone(), 5), few);
        let many: Vec<String> = people(0..250);
        assert_eq!(turn(many.clone(), 0), people(0..100));
        assert_eq!(turn(many.clone(), 2), people(200..250));
        assert_eq!(turn(many, 3), people(0..100));
        assert!(turn(Vec::new(), 1).is_empty());
    }
}
