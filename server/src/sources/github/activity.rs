//! `github_activity`: what the people and organizations the account follows are
//! doing, polled.

use std::{sync::Arc, time::Duration};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::time::Instant;

use super::{
    GitHubAction, GitHubActivity, GitHubSubject,
    client::{Answer, GitHub, Refusal},
    details::{Described, Wanted},
    events::{self, Position},
    people::{self, PEOPLE_INTERVAL},
};
use crate::sources::{
    ConfigField, FeedContext, FeedUser, NewItem, Source, SourceMeta, SourceOutput,
};

/// What the feed says while GitHub's rate limit holds (clients count down to
/// its end).
const RATE_LIMITED: &str = "Encountered a rate-limit from GitHub.";

/// How long to wait when GitHub does not say how long its limit holds: the
/// least it asks for.
const HELD: Duration = Duration::from_secs(60);

/// Something that happened, as read: what its repository and pull request are,
/// and who did it, is looked up afterwards.
#[derive(Debug, Clone)]
pub(super) struct Happening {
    pub external_id: String,
    pub at: DateTime<Utc>,
    pub author: FeedUser,
    /// Whether the author's name is still to be looked up: an event tells their
    /// login alone.
    pub unnamed: bool,
    pub action: GitHubAction,
    /// The repository's owner and name.
    pub repository: String,
    /// Those of the repository it is a fork of, when it was forked.
    pub forked_from: Option<String>,
    /// The page of what was done; the repository's without one.
    pub url: Option<String>,
    pub subject: Option<Subject>,
}

/// What it was done to, when not to the repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Subject {
    Release(String),
    Issue(u64, String),
    /// Known by its number alone.
    PullRequest(u64),
}

impl Happening {
    /// What to look up about `all`.
    fn wanted(all: &[Self]) -> Wanted {
        let mut wanted = Wanted::default();
        for happening in all {
            let numbers = wanted
                .repositories
                .entry(happening.repository.clone())
                .or_default();
            if let Some(Subject::PullRequest(number)) = happening.subject {
                numbers.insert(number);
            }
            if let Some(original) = &happening.forked_from {
                wanted.repositories.entry(original.clone()).or_default();
            }
            // An app has no handle, and its name already.
            if let Some(login) = happening
                .author
                .handle
                .as_ref()
                .filter(|_| happening.unnamed)
            {
                wanted.logins.insert(login.clone());
            }
        }
        wanted
    }

    fn item(mut self, described: &Described) -> anyhow::Result<NewItem> {
        if self.unnamed
            && let Some(name) = self
                .author
                .handle
                .as_deref()
                .and_then(|login| described.name(login))
        {
            self.author.name = name.to_owned();
        }
        let repository = described.repository(&self.repository);
        let forked_from = self.forked_from.map(|name| described.repository(&name));
        // It is the original that was forked, not the fork.
        let done_to = forked_from.as_ref().unwrap_or(&repository);
        let subject = self.subject.map(|subject| match subject {
            Subject::Release(title) => GitHubSubject {
                title,
                number: None,
            },
            Subject::Issue(number, title) => GitHubSubject {
                title,
                number: Some(number),
            },
            Subject::PullRequest(number) => GitHubSubject {
                title: described
                    .title(&self.repository, number)
                    .map_or_else(|| format!("Pull request #{number}"), str::to_owned),
                number: Some(number),
            },
        });
        let payload = GitHubActivity {
            author: self.author,
            action: self.action,
            url: self.url.unwrap_or_else(|| repository.url.clone()),
            summary: summary(self.action, &done_to.name, subject.as_ref()),
            subject,
            repository,
            forked_from,
        };
        Ok(NewItem {
            external_id: self.external_id,
            published_at: self.at,
            payload: serde_json::to_value(&payload)?,
        })
    }
}

/// What was done, in words.
fn summary(action: GitHubAction, repository: &str, subject: Option<&GitHubSubject>) -> String {
    let done = match action {
        GitHubAction::Starred => "starred",
        GitHubAction::Created => "created",
        GitHubAction::Forked => "forked",
        GitHubAction::Released => "released",
        GitHubAction::IssueOpened => "opened issue",
        GitHubAction::IssueClosed => "closed issue",
        GitHubAction::IssueReopened => "reopened issue",
        GitHubAction::PullRequestOpened => "opened pull request",
        GitHubAction::PullRequestClosed => "closed pull request",
        GitHubAction::PullRequestMerged => "merged pull request",
        GitHubAction::PullRequestReopened => "reopened pull request",
    };
    match subject {
        None => format!("{done} {repository}"),
        Some(GitHubSubject {
            title,
            number: None,
        }) => format!("{done} {title} in {repository}"),
        Some(GitHubSubject {
            title,
            number: Some(number),
        }) => format!("{done} {repository}#{number}: {title}"),
    }
}

/// The switches, one a kind of activity.
#[derive(Debug, Clone, Copy, Deserialize)]
struct Config {
    stars: bool,
    repositories: bool,
    releases: bool,
    repository_activity: bool,
}

impl Config {
    /// What to ask of the people the account follows, if anything.
    fn people(self) -> Option<people::Kinds> {
        (self.stars || self.repositories).then_some(people::Kinds {
            stars: self.stars,
            repositories: self.repositories,
        })
    }

    /// What to ask of the events it receives, if anything.
    fn events(self) -> Option<events::Kinds> {
        (self.releases || self.repository_activity).then_some(events::Kinds {
            releases: self.releases,
            repository_activity: self.repository_activity,
        })
    }
}

/// Persisted between restarts via `FeedContext::{load,save}_state`.
#[derive(Debug, Default, Serialize, Deserialize)]
struct State {
    /// The events of the first page last read: a poll reads back to them.
    #[serde(default)]
    seen: Vec<String>,
}

pub struct GitHubActivitySource {
    github: Arc<GitHub>,
}

impl GitHubActivitySource {
    pub fn new(github: Arc<GitHub>) -> Self {
        Self { github }
    }
}

#[async_trait]
impl Source for GitHubActivitySource {
    fn meta(&self) -> SourceMeta {
        SourceMeta {
            id: "github_activity".into(),
            name: "GitHub Activity".into(),
            description: "What the people and organizations a GitHub account follows are doing."
                .into(),
            fields: vec![
                ConfigField::boolean("stars", "Stars")
                    .default(true)
                    .help("Repositories starred by the people the account follows."),
                ConfigField::boolean("repositories", "Repositories")
                    .default(true)
                    .help("Repositories created or forked by the people the account follows."),
                ConfigField::boolean("releases", "Releases")
                    .default(false)
                    .help("Releases from the people and organizations the account follows."),
                ConfigField::boolean("repository_activity", "Repository activity")
                    .default(false)
                    .help(
                        "Issues and pull requests opened, closed, merged or reopened, from the \
                         people and organizations the account follows.",
                    ),
            ],
            output: SourceOutput::Feed,
        }
    }

    fn validate(&self, config: &Value) -> Result<(), String> {
        let config = Config::deserialize(config).map_err(|err| err.to_string())?;
        if config.people().is_none() && config.events().is_none() {
            return Err("Turn on at least one kind of activity".into());
        }
        Ok(())
    }

    async fn run(&self, ctx: FeedContext) -> anyhow::Result<()> {
        let State { seen } = ctx.load_state().await?;
        let mut run = Run {
            github: &self.github,
            config: ctx.config_as()?,
            login: None,
            position: Position { etag: None, seen },
            round: 0,
            people_due: Instant::now(),
            events_due: Instant::now(),
        };
        loop {
            let wait = match run.poll(&ctx).await {
                Ok(wait) => wait,
                Err(Refusal::RateLimited { retry_after }) => {
                    ctx.stall(RATE_LIMITED, retry_after);
                    retry_after.unwrap_or(HELD)
                }
                Err(Refusal::TooSlow) => anyhow::bail!("GitHub took too long to answer"),
                Err(Refusal::Failed(err)) => return Err(err),
            };
            if !ctx.sleep(wait).await {
                return Ok(());
            }
        }
    }
}

/// A feed while it is watched.
struct Run<'a> {
    github: &'a GitHub,
    config: Config,
    /// The account's login, once it was needed.
    login: Option<String>,
    position: Position,
    /// How many times the people were asked about.
    round: usize,
    people_due: Instant,
    events_due: Instant,
}

impl Run<'_> {
    /// Reads whatever is due, stores it and returns how long to wait. Both
    /// halves of the first poll are stored at once, since what a feed's first
    /// emit brings is what it missed, and what a later one does is new.
    async fn poll(&mut self, ctx: &FeedContext) -> Answer<Duration> {
        let now = Instant::now();
        let people = self.config.people().filter(|_| self.people_due <= now);
        let events = self.config.events().filter(|_| self.events_due <= now);

        let mut found = Vec::new();
        if let Some(kinds) = people {
            found.extend(self.github.followed(kinds, self.round).await?);
        }
        let mut read = None;
        if let Some(kinds) = events {
            let login = match &self.login {
                Some(login) => login,
                None => self.login.insert(self.github.login().await?),
            };
            let mut poll = self.github.received(login, kinds, &self.position).await?;
            found.append(&mut poll.found);
            read = Some(poll);
        }

        let described = self.github.describe(&Happening::wanted(&found)).await?;
        let items = found
            .into_iter()
            .map(|happening| happening.item(&described));
        ctx.emit(items.collect::<anyhow::Result<_>>()?).await?;

        // Only now is it read: had storing it failed, it would be read again.
        let now = Instant::now();
        if people.is_some() {
            self.round += 1;
            self.people_due = now + PEOPLE_INTERVAL;
        }
        if let Some(poll) = read {
            self.events_due = now + poll.every;
            if let Some(position) = poll.position {
                let state = State {
                    seen: position.seen.clone(),
                };
                ctx.save_state(&state).await?;
                self.position = position;
            }
        }
        let due = [
            self.config.people().map(|_| self.people_due),
            self.config.events().map(|_| self.events_due),
        ];
        let next = due.into_iter().flatten().min().unwrap_or(now);
        Ok(next.saturating_duration_since(now))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::sources::SourceRegistry;

    fn happening(action: GitHubAction, subject: Option<Subject>) -> Happening {
        Happening {
            external_id: "event:1".into(),
            at: "2026-12-26T21:01:32Z".parse().unwrap(),
            author: FeedUser::new("").handle("ada"),
            unnamed: true,
            action,
            repository: "engines/loom".into(),
            forked_from: None,
            url: None,
            subject,
        }
    }

    fn payload(happening: Happening) -> Value {
        happening.item(&Described::default()).unwrap().payload
    }

    #[test]
    fn a_star_is_of_its_repository() {
        assert_eq!(
            payload(happening(GitHubAction::Starred, None)),
            json!({
                "author": {"name": "", "handle": "ada"},
                "action": "starred",
                "url": "https://github.com/engines/loom",
                "summary": "starred engines/loom",
                "repository": {
                    "name": "engines/loom",
                    "url": "https://github.com/engines/loom"
                }
            })
        );
    }

    #[test]
    fn a_fork_says_what_it_is_a_fork_of() {
        let fork = Happening {
            repository: "ada/loom".into(),
            forked_from: Some("engines/loom".into()),
            ..happening(GitHubAction::Forked, None)
        };
        let wanted = Happening::wanted(std::slice::from_ref(&fork));
        assert!(wanted.repositories.keys().eq(["ada/loom", "engines/loom"]));
        let shown = payload(fork);
        assert_eq!(shown["url"], "https://github.com/ada/loom");
        assert_eq!(shown["repository"]["name"], "ada/loom");
        assert_eq!(shown["forked_from"]["name"], "engines/loom");
        assert_eq!(shown["summary"], "forked engines/loom");
    }

    #[test]
    fn what_was_done_is_said_in_words() {
        let said = |action, subject| {
            payload(happening(action, Some(subject)))["summary"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        assert_eq!(
            said(GitHubAction::Released, Subject::Release("v2".into())),
            "released v2 in engines/loom"
        );
        assert_eq!(
            said(GitHubAction::IssueOpened, Subject::Issue(3, "Knots".into())),
            "opened issue engines/loom#3: Knots"
        );
        // A pull request whose title GitHub does not tell.
        assert_eq!(
            said(GitHubAction::PullRequestMerged, Subject::PullRequest(7)),
            "merged pull request engines/loom#7: Pull request #7"
        );
    }

    #[test]
    fn looks_up_each_repository_once() {
        let pull = |number| {
            happening(
                GitHubAction::PullRequestOpened,
                Some(Subject::PullRequest(number)),
            )
        };
        let wanted = Happening::wanted(&[pull(7), happening(GitHubAction::Starred, None), pull(9)]);
        assert_eq!(wanted.repositories.len(), 1);
        assert!(wanted.repositories["engines/loom"].iter().eq(&[7, 9]));
        assert!(wanted.logins.iter().eq(["ada"]));
        // One whose name is known is not looked up, whether they have one or not.
        let known = Happening {
            unnamed: false,
            ..pull(7)
        };
        assert!(Happening::wanted(&[known]).logins.is_empty());
    }

    #[test]
    fn at_least_one_kind_is_on() {
        let mut registry = SourceRegistry::empty();
        registry.register(GitHubActivitySource::new(Arc::new(GitHub::new(None))));
        let normalize = |config| registry.normalize_config("github_activity", &config);
        assert_eq!(
            normalize(json!({})).unwrap(),
            json!({
                "stars": true,
                "repositories": true,
                "releases": false,
                "repository_activity": false
            })
        );
        assert!(normalize(json!({"stars": false})).is_ok());
        assert_eq!(
            normalize(json!({"stars": false, "repositories": false})).unwrap_err(),
            "Turn on at least one kind of activity"
        );
    }
}
