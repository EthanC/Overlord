//! What repositories, accounts and pull requests are and what people are called: a
//! repository's description, language and stars, a pull request's title and a
//! person's name, none of which an event holds. Asked for many at once over
//! GraphQL and kept for a while.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt::Write,
    time::{Duration, Instant},
};

use serde::Deserialize;
use serde_json::{Map, Value};

use super::{
    GitHubAccount, GitHubLanguage, GitHubRepository, account,
    client::{Answer, GitHub, Reply},
    follows::Followed,
    picture,
};

/// How long what is looked up is kept. The items it shows in are stored again
/// with what changed the next time they are read after that.
const KEPT: Duration = Duration::from_secs(60 * 60);

/// The most repositories asked about in one request, their pull requests with
/// them.
const REPOSITORIES_A_REQUEST: usize = 50;

/// The most people asked about in one request.
const PEOPLE_A_REQUEST: usize = 100;

/// The most followed accounts asked about in one request.
const ACCOUNTS_A_REQUEST: usize = 50;

/// What to look up.
#[derive(Debug, Default)]
pub(super) struct Wanted {
    /// Repositories by name (`owner/name`), each with the numbers of its pull
    /// requests.
    pub repositories: BTreeMap<String, BTreeSet<u64>>,
    /// People by login, for their names.
    pub logins: BTreeSet<String>,
    /// Accounts that were followed, by login.
    pub accounts: BTreeSet<String>,
}

/// What was looked up lately. A `None` is something the token cannot see.
#[derive(Default)]
pub(super) struct Details {
    repositories: HashMap<String, (Instant, Option<GitHubRepository>)>,
    titles: HashMap<(String, u64), (Instant, Option<String>)>,
    /// What people are called, by login; `None` for one who has set no name.
    names: HashMap<String, (Instant, Option<String>)>,
}

/// What is known of the [`Wanted`].
#[derive(Debug, Default)]
pub(super) struct Described {
    repositories: HashMap<String, GitHubRepository>,
    titles: HashMap<(String, u64), String>,
    names: HashMap<String, String>,
    accounts: HashMap<String, GitHubAccount>,
}

impl Described {
    /// The repository `name`; its name and link alone when GitHub tells no more.
    pub fn repository(&self, name: &str) -> GitHubRepository {
        self.repositories
            .get(name)
            .cloned()
            .unwrap_or_else(|| GitHubRepository::named(name))
    }

    /// The title of the pull request `number` in the repository `name`.
    pub fn title(&self, name: &str, number: u64) -> Option<&str> {
        self.titles
            .get(&(name.to_owned(), number))
            .map(String::as_str)
    }

    /// The name the person with `login` has set.
    pub fn name(&self, login: &str) -> Option<&str> {
        self.names.get(login).map(String::as_str)
    }

    /// The account that was `followed`; what the follow told when GitHub tells
    /// no more.
    pub fn account(&self, followed: &Followed) -> GitHubAccount {
        let known = self.accounts.get(&followed.login).cloned();
        known.unwrap_or_else(|| GitHubAccount {
            user: account(&followed.login, None, followed.avatar.as_deref()),
            organization: followed.organization,
            bio: None,
            repositories: None,
            followers: None,
        })
    }
}

impl GitHub {
    /// What the `wanted` are, asking GitHub about those not known already.
    pub(super) async fn describe(&self, wanted: &Wanted) -> Answer<Described> {
        let mut details = self.details.lock().await;
        details.forget_stale();
        let unknown: Vec<(String, Vec<u64>)> = wanted
            .repositories
            .iter()
            .filter_map(|(name, numbers)| {
                let title = |number: &u64| !details.titles.contains_key(&(name.clone(), *number));
                let numbers: Vec<u64> = numbers.iter().copied().filter(title).collect();
                (!numbers.is_empty() || !details.repositories.contains_key(name))
                    .then(|| (name.clone(), numbers))
            })
            .collect();
        let looked_up = self
            .in_batches(unknown, REPOSITORIES_A_REQUEST, |batch| async move {
                let (query, variables) = question(&batch);
                let reply = self.query(&query, variables).await?;
                Ok((batch, reply))
            })
            .await?;
        for (batch, reply) in looked_up {
            details.learn(&batch, &reply);
        }
        let unnamed = wanted.logins.iter();
        let unnamed = unnamed.filter(|login| !details.names.contains_key(*login));
        let looked_up = self
            .in_batches(
                unnamed.cloned().collect(),
                PEOPLE_A_REQUEST,
                |batch| async move {
                    let (query, variables) = question_of_names(&batch);
                    let reply = self.query(&query, variables).await?;
                    Ok((batch, reply))
                },
            )
            .await?;
        for (batch, reply) in looked_up {
            details.learn_names(&batch, &reply);
        }
        let mut described = details.of(wanted);
        // Not kept: each is asked about once, when it is followed.
        let told = self
            .in_batches(
                wanted.accounts.iter().cloned().collect(),
                ACCOUNTS_A_REQUEST,
                |batch| async move {
                    let (query, variables) = question_of_accounts(&batch);
                    let reply = self.query(&query, variables).await?;
                    Ok((batch, reply))
                },
            )
            .await?;
        for (batch, reply) in told {
            for (index, login) in batch.into_iter().enumerate() {
                if let Some(account) = read_account(&reply.data[format!("a{index}")]) {
                    described.accounts.insert(login, account);
                }
            }
        }
        Ok(described)
    }
}

impl Details {
    fn forget_stale(&mut self) {
        self.repositories.retain(|_, (at, _)| at.elapsed() < KEPT);
        self.titles.retain(|_, (at, _)| at.elapsed() < KEPT);
        self.names.retain(|_, (at, _)| at.elapsed() < KEPT);
    }

    /// Takes in the `reply` to the [`question`] about `batch`. What GitHub
    /// failed to look up is asked for again next time.
    fn learn(&mut self, batch: &[(String, Vec<u64>)], reply: &Reply) {
        let now = Instant::now();
        for (index, (name, numbers)) in batch.iter().enumerate() {
            let alias = format!("r{index}");
            let told = &reply.data[&alias];
            let repository = read_repository(told);
            if repository.is_some() || reply.is_missing(&[&alias]) {
                self.repositories
                    .insert(name.clone(), (now, repository.clone()));
            }
            for number in numbers {
                let pull = format!("p{number}");
                let title = told[&pull]["title"].as_str().map(str::to_owned);
                let gone = repository.is_none() && reply.is_missing(&[&alias]);
                if title.is_some() || gone || reply.is_missing(&[&alias, &pull]) {
                    self.titles.insert((name.clone(), *number), (now, title));
                }
            }
        }
    }

    /// Takes in the `reply` to the [`question_of_names`] about `logins`.
    fn learn_names(&mut self, logins: &[String], reply: &Reply) {
        let now = Instant::now();
        for (index, login) in logins.iter().enumerate() {
            let alias = format!("u{index}");
            let told = &reply.data[&alias];
            if told.is_object() || reply.is_missing(&[&alias]) {
                let name = told["name"].as_str().map(str::trim);
                let name = name.filter(|name| !name.is_empty()).map(str::to_owned);
                self.names.insert(login.clone(), (now, name));
            }
        }
    }

    fn of(&self, wanted: &Wanted) -> Described {
        let mut described = Described::default();
        for login in &wanted.logins {
            if let Some((_, Some(name))) = self.names.get(login) {
                described.names.insert(login.clone(), name.clone());
            }
        }
        for (name, numbers) in &wanted.repositories {
            if let Some((_, Some(repository))) = self.repositories.get(name) {
                described
                    .repositories
                    .insert(name.clone(), repository.clone());
            }
            for number in numbers {
                let key = (name.clone(), *number);
                if let Some((_, Some(title))) = self.titles.get(&key) {
                    described.titles.insert(key, title.clone());
                }
            }
        }
        described
    }
}

/// The query about the repositories and pull requests of `batch`, the `n`th
/// repository as `r<n>` and in it each pull request as `p<number>`, with its
/// variables. Names go in as variables, never into the query.
fn question(batch: &[(String, Vec<u64>)]) -> (String, Value) {
    let mut parameters = String::new();
    let mut lookups = String::new();
    let mut variables = Map::new();
    for (index, (name, numbers)) in batch.iter().enumerate() {
        let (owner, repository) = name.split_once('/').unwrap_or((name, ""));
        variables.insert(format!("o{index}"), owner.into());
        variables.insert(format!("n{index}"), repository.into());
        // Writing to a string cannot fail.
        let _ = write!(parameters, "$o{index}:String! $n{index}:String! ");
        let _ = write!(
            lookups,
            "r{index}:repository(owner:$o{index},name:$n{index}){{\
             nameWithOwner url description stargazerCount \
             primaryLanguage{{name color}} owner{{__typename avatarUrl}}"
        );
        for number in numbers {
            let _ = write!(lookups, " p{number}:pullRequest(number:{number}){{title}}");
        }
        lookups.push_str("} ");
    }
    (
        format!("query({parameters}){{{lookups}}}"),
        variables.into(),
    )
}

/// The query for the names of the people with `logins`, the `n`th as `u<n>`,
/// with its variables.
fn question_of_names(logins: &[String]) -> (String, Value) {
    let mut parameters = String::new();
    let mut lookups = String::new();
    let mut variables = Map::new();
    for (index, login) in logins.iter().enumerate() {
        variables.insert(format!("l{index}"), login.as_str().into());
        let _ = write!(parameters, "$l{index}:String! ");
        let _ = write!(lookups, "u{index}:user(login:$l{index}){{name}} ");
    }
    (
        format!("query({parameters}){{{lookups}}}"),
        variables.into(),
    )
}

/// The query about the accounts with `logins`, the `n`th as `a<n>`, with its
/// variables.
fn question_of_accounts(logins: &[String]) -> (String, Value) {
    let mut parameters = String::new();
    let mut lookups = String::new();
    let mut variables = Map::new();
    for (index, login) in logins.iter().enumerate() {
        variables.insert(format!("l{index}"), login.as_str().into());
        let _ = write!(parameters, "$l{index}:String! ");
        let _ = write!(
            lookups,
            "a{index}:repositoryOwner(login:$l{index}){{__typename login avatarUrl \
             ... on User{{name bio followers{{totalCount}}}} \
             ... on Organization{{name bio:description}} \
             repositories(privacy:PUBLIC,ownerAffiliations:OWNER){{totalCount}}}} "
        );
    }
    (
        format!("query({parameters}){{{lookups}}}"),
        variables.into(),
    )
}

/// A person or an organization as GraphQL tells of one.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ToldAccount {
    #[serde(rename = "__typename")]
    kind: String,
    login: String,
    name: Option<String>,
    bio: Option<String>,
    avatar_url: Option<String>,
    followers: Option<Count>,
    repositories: Option<Count>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Count {
    total_count: u64,
}

fn read_account(told: &Value) -> Option<GitHubAccount> {
    let told = ToldAccount::deserialize(told).ok()?;
    let bio = told.bio.unwrap_or_default().trim().to_owned();
    Some(GitHubAccount {
        user: account(
            &told.login,
            told.name.as_deref(),
            told.avatar_url.as_deref(),
        ),
        organization: told.kind == "Organization",
        bio: (!bio.is_empty()).then_some(bio),
        repositories: told.repositories.map(|count| count.total_count),
        followers: told.followers.map(|count| count.total_count),
    })
}

/// A repository as GraphQL tells of one.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Told {
    name_with_owner: String,
    url: String,
    description: Option<String>,
    stargazer_count: Option<u64>,
    primary_language: Option<GitHubLanguage>,
    owner: Option<Owner>,
}

#[derive(Deserialize)]
struct Owner {
    #[serde(rename = "__typename")]
    kind: String,
    #[serde(rename = "avatarUrl")]
    avatar: Option<String>,
}

fn read_repository(told: &Value) -> Option<GitHubRepository> {
    let told = Told::deserialize(told).ok()?;
    let description = told.description.unwrap_or_default().trim().to_owned();
    Some(GitHubRepository {
        name: told.name_with_owner,
        url: told.url,
        description: (!description.is_empty()).then_some(description),
        language: told.primary_language,
        stars: told.stargazer_count,
        organization: told
            .owner
            .as_ref()
            .is_some_and(|owner| owner.kind == "Organization"),
        avatar: told.owner.and_then(|owner| picture(&owner.avatar?)),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn asks_for_repositories_with_their_pull_requests() {
        let (query, variables) = question(&[
            ("rust-lang/rust".into(), vec![7, 12]),
            ("ada/\"){x}".into(), vec![]),
        ]);
        assert_eq!(
            query,
            "query($o0:String! $n0:String! $o1:String! $n1:String! ){\
             r0:repository(owner:$o0,name:$n0){nameWithOwner url description stargazerCount \
             primaryLanguage{name color} owner{__typename avatarUrl} \
             p7:pullRequest(number:7){title} p12:pullRequest(number:12){title}} \
             r1:repository(owner:$o1,name:$n1){nameWithOwner url description stargazerCount \
             primaryLanguage{name color} owner{__typename avatarUrl}} }"
        );
        assert_eq!(
            variables,
            json!({"o0": "rust-lang", "n0": "rust", "o1": "ada", "n1": "\"){x}"})
        );
    }

    #[test]
    fn asks_for_names() {
        let (query, variables) = question_of_names(&["ada".into(), "grace".into()]);
        assert_eq!(
            query,
            "query($l0:String! $l1:String! ){u0:user(login:$l0){name} u1:user(login:$l1){name} }"
        );
        assert_eq!(variables, json!({"l0": "ada", "l1": "grace"}));
    }

    #[test]
    fn reads_an_account() {
        let (query, variables) = question_of_accounts(&["engines".into()]);
        assert_eq!(query.matches('{').count(), query.matches('}').count());
        assert_eq!(variables, json!({"l0": "engines"}));
        let told = json!({
            "__typename": "Organization",
            "login": "engines",
            "name": "Analytical Engines",
            "bio": " Looms. ",
            "avatarUrl": "https://avatars.githubusercontent.com/u/9?v=4",
            "repositories": {"totalCount": 10}
        });
        assert_eq!(
            serde_json::to_value(read_account(&told).unwrap()).unwrap(),
            json!({
                "user": {
                    "name": "Analytical Engines",
                    "handle": "engines",
                    "avatar": "https://avatars.githubusercontent.com/u/9?v=4",
                    "url": "https://github.com/engines"
                },
                "organization": true,
                "bio": "Looms.",
                "repositories": 10
            })
        );
        assert_eq!(read_account(&Value::Null), None);
    }

    #[test]
    fn reads_a_repository() {
        let told = json!({
            "nameWithOwner": "rust-lang/rust",
            "url": "https://github.com/rust-lang/rust",
            "description": " Empowering everyone. ",
            "stargazerCount": 122_221,
            "primaryLanguage": {"name": "Rust", "color": "#dea584"},
            "owner": {
                "__typename": "Organization",
                "avatarUrl": "https://avatars.githubusercontent.com/u/5430905?v=4"
            }
        });
        assert_eq!(
            serde_json::to_value(read_repository(&told).unwrap()).unwrap(),
            json!({
                "name": "rust-lang/rust",
                "url": "https://github.com/rust-lang/rust",
                "description": "Empowering everyone.",
                "language": {"name": "Rust", "color": "#dea584"},
                "stars": 122_221,
                "avatar": "https://avatars.githubusercontent.com/u/5430905?v=4",
                "organization": true
            })
        );

        let bare = json!({
            "nameWithOwner": "ada/notes",
            "url": "https://github.com/ada/notes",
            "description": null,
            "stargazerCount": 0,
            "primaryLanguage": null,
            "owner": {"__typename": "User", "avatarUrl": "javascript:alert(1)"}
        });
        assert_eq!(
            serde_json::to_value(read_repository(&bare).unwrap()).unwrap(),
            json!({
                "name": "ada/notes",
                "url": "https://github.com/ada/notes",
                "stars": 0
            })
        );
        assert_eq!(read_repository(&Value::Null), None);
    }
}
