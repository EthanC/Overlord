//! What the people the account follows do: the repositories they star, create
//! and fork and whom they follow, as GitHub's own feed shows. No event tells the account of most of
//! it (see the module's documentation), so it is read from the people
//! themselves: the newest few of each. A follow has no date and is told by
//! `follows.rs`.

use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{
    GitHubAction, account,
    activity::{Happening, Target},
    client::{Answer, GitHub},
    follows::{Followed, Following},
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
    pageInfo{hasNextPage endCursor} nodes{id login}}}}";

const STARS: &str = "starredRepositories(first:10,orderBy:{field:STARRED_AT,direction:DESC}){\
    edges{starredAt node{databaseId nameWithOwner}}}";

const REPOSITORIES: &str = "repositories(first:5,ownerAffiliations:OWNER,\
    orderBy:{field:CREATED_AT,direction:DESC}){\
    nodes{databaseId nameWithOwner createdAt isFork parent{nameWithOwner}}}";

/// Newest first, as GitHub gives them; organizations are not among them.
const FOLLOWING: &str = "following(first:20){totalCount nodes{databaseId login avatarUrl}}";

/// Which of the people's doings to show.
#[derive(Debug, Clone, Copy)]
pub(super) struct Kinds {
    pub stars: bool,
    /// Repositories created and forked.
    pub repositories: bool,
    pub follows: bool,
}

/// What a round brought.
#[derive(Debug, Default)]
pub(super) struct Round {
    pub found: Vec<Happening>,
    /// Whom each of the people follows, when asked for.
    pub following: Vec<Following>,
}

/// Someone the account follows.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Whom {
    id: String,
    login: String,
}

impl GitHub {
    /// What the people the account follows did lately, of `kinds`; `round`
    /// counts the rounds, for an account that follows more people than one asks
    /// about.
    pub(super) async fn followed(&self, kinds: Kinds, round: usize) -> Answer<Round> {
        let people = turn(self.whom().await?, round);
        let query = question(kinds);
        let query = query.as_str();
        let (ids, logins) = people.into_iter().map(|one| (one.id, one.login)).unzip();
        let told = self.in_batches(ids, PEOPLE_A_REQUEST, |ids: Vec<String>| async move {
            Ok(self.query(query, json!({ "ids": ids })).await?.data)
        });
        let logins = if kinds.follows { logins } else { Vec::new() };
        let organizations = self.followed_organizations(logins);
        let (told, mut organizations) = tokio::try_join!(told, organizations)?;

        let mut all = Round::default();
        let people = told.iter().filter_map(|data| data["nodes"].as_array());
        for person in people.flatten() {
            let (did, following) = read(person);
            all.found.extend(did);
            all.following.extend(following.map(|mut following| {
                let login = following.author.handle.as_deref().unwrap_or_default();
                following.organizations = organizations.remove(login);
                following
            }));
        }
        all.found
            .sort_by_key(|happening| std::cmp::Reverse(happening.at));
        all.found.truncate(ITEMS_A_ROUND);
        Ok(all)
    }

    async fn whom(&self) -> Answer<Vec<Whom>> {
        let mut people = Vec::new();
        let mut after = Value::Null;
        loop {
            let reply = self.query(FOLLOWED, json!({ "after": after })).await?;
            let following = &reply.data["viewer"]["following"];
            let nodes = following["nodes"].as_array().into_iter().flatten();
            people.extend(nodes.filter_map(|node| {
                Some(Whom {
                    id: node["id"].as_str()?.to_owned(),
                    login: node["login"].as_str()?.to_owned(),
                })
            }));
            if following["pageInfo"]["hasNextPage"] != true {
                return Ok(people);
            }
            after = following["pageInfo"]["endCursor"].clone();
        }
    }
}

/// The people asked about in the `round`th round.
fn turn<T>(mut people: Vec<T>, round: usize) -> Vec<T> {
    let rounds = people.len().div_ceil(PEOPLE_A_ROUND).max(1);
    let start = round % rounds * PEOPLE_A_ROUND;
    people.drain(..start);
    people.truncate(PEOPLE_A_ROUND);
    people
}

fn question(kinds: Kinds) -> String {
    let stars = if kinds.stars { STARS } else { "" };
    let repositories = if kinds.repositories { REPOSITORIES } else { "" };
    let following = if kinds.follows { FOLLOWING } else { "" };
    format!(
        "query($ids:[ID!]!){{nodes(ids:$ids){{... on User{{\
         databaseId login name avatarUrl {stars} {repositories} {following}}}}}}}"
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
    #[serde(default)]
    following: Option<Follows>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Follows {
    total_count: u64,
    nodes: Vec<Option<Follow>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Follow {
    database_id: u64,
    login: String,
    avatar_url: Option<String>,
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

/// What a person GitHub told of did, and whom they follow (but for the
/// organizations). Someone who is gone did nothing.
fn read(told: &Value) -> (Vec<Happening>, Option<Following>) {
    if told.is_null() {
        return (Vec::new(), None);
    }
    let person = match Person::deserialize(told) {
        Ok(person) => person,
        Err(err) => {
            tracing::warn!("skipping a person of GitHub's that cannot be read: {err}");
            return (Vec::new(), None);
        }
    };
    let author = account(
        &person.login,
        person.name.as_deref(),
        person.avatar_url.as_deref(),
    );
    let following = person.following.map(|following| Following {
        id: person.database_id,
        author: author.clone(),
        people: following
            .nodes
            .into_iter()
            .flatten()
            .map(|one| Followed {
                id: one.database_id,
                login: one.login,
                avatar: one.avatar_url,
                organization: false,
            })
            .collect(),
        total: following.total_count,
        organizations: None,
    });
    let stars = person.starred_repositories.map_or(vec![], |s| s.edges);
    let stars = stars.into_iter().flatten().map(|star| Happening {
        // A repository starred again moves up instead of showing twice.
        external_id: format!("star:{}:{}", person.database_id, star.node.database_id),
        at: star.starred_at,
        author: author.clone(),
        unnamed: false,
        action: GitHubAction::Starred,
        target: Target::Repository(star.node.name_with_owner),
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
            target: Target::Repository(repository.name_with_owner),
            forked_from: repository.parent.map(|parent| parent.name_with_owner),
            url: None,
            subject: None,
        }
    });
    (stars.chain(owned).collect(), following)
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
            ]},
            "following": {"totalCount": 30, "nodes": [
                {"databaseId": 8, "login": "grace", "avatarUrl": null},
                null
            ]}
        });
        let (did, following) = read(&told);
        let following = following.unwrap();
        assert_eq!((following.id, following.total), (7, 30));
        assert_eq!(following.author.name, "Ada Byte");
        assert_eq!(following.people.len(), 1);
        assert_eq!(following.people[0].login, "grace");
        let did: Vec<_> = did
            .into_iter()
            .map(|did| {
                assert_eq!(did.author.handle.as_deref(), Some("ada"));
                assert_eq!(did.author.name, "Ada Byte");
                (did.external_id, did.action, did.target, did.forked_from)
            })
            .collect();
        let row = |id: &str, action, repository: &str, forked_from: Option<&str>| {
            (
                id.to_owned(),
                action,
                Target::Repository(repository.to_owned()),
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
        assert!(read(&Value::Null).0.is_empty());
        assert!(read(&json!({"login": 3})).0.is_empty());
    }

    #[test]
    fn asks_only_for_the_kinds_wanted() {
        let all = question(Kinds {
            stars: true,
            repositories: true,
            follows: true,
        });
        assert!(all.contains("starredRepositories") && all.contains(" repositories("));
        assert!(all.contains(" following("));
        let stars = question(Kinds {
            stars: true,
            repositories: false,
            follows: false,
        });
        assert!(stars.contains("starredRepositories") && !stars.contains(" repositories("));
        assert!(!stars.contains(" following("));
        for query in [all, stars] {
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
        assert!(turn(Vec::<String>::new(), 1).is_empty());
    }
}
