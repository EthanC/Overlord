//! Releases, issues and pull requests from the people and organizations the
//! account follows, from `GET /users/{username}/received_events`.
//!
//! GitHub tells at most 300 events of the last 30 days, 100 a page, up to six
//! hours late. Neither their order nor their ids follow time, so a poll reads
//! until it meets an event it read before.

use std::{collections::HashSet, time::Duration};

use anyhow::Context;
use chrono::{DateTime, Utc};
use reqwest::{
    StatusCode,
    header::{ETAG, LINK},
};
use serde::Deserialize;
use serde_json::Value;

use super::{
    GitHubAction, account,
    activity::{Happening, Subject, Target},
    client::{Answer, GitHub, number},
    valid_login,
};

/// The pages GitHub has.
const PAGES: u32 = 3;

/// How often the events are read when GitHub does not say, and at most.
const POLL_INTERVAL: Duration = Duration::from_secs(60);

/// Which events to show.
#[derive(Debug, Clone, Copy)]
pub(super) struct Kinds {
    pub releases: bool,
    /// Issues and pull requests.
    pub repository_activity: bool,
}

/// Where the last poll left off.
#[derive(Debug, Default)]
pub(super) struct Position {
    /// What GitHub called its last answer: asked with it, it says when there
    /// is nothing new, at no cost.
    pub etag: Option<String>,
    /// The events of the first page last read.
    pub seen: Vec<String>,
}

/// What a poll found.
#[derive(Debug)]
pub(super) struct Poll {
    pub found: Vec<Happening>,
    /// Where it left off; `None` when nothing changed.
    pub position: Option<Position>,
    /// How long GitHub asks to wait before the next.
    pub every: Duration,
}

impl GitHub {
    /// The login of the account the token is of.
    pub(super) async fn login(&self) -> Answer<String> {
        #[derive(Deserialize)]
        struct Account {
            login: String,
        }
        let response = self.get("/user", None).await?;
        let account: Account = response
            .json()
            .await
            .context("reading the token's account")?;
        let login = valid_login(&account.login).context("the token's account has an odd login")?;
        Ok(login.to_owned())
    }

    /// The events of `kinds` that `login` received since `position`.
    pub(super) async fn received(
        &self,
        login: &str,
        kinds: Kinds,
        position: &Position,
    ) -> Answer<Poll> {
        let seen: HashSet<&str> = position.seen.iter().map(String::as_str).collect();
        let mut poll = Poll {
            found: Vec::new(),
            position: None,
            every: POLL_INTERVAL,
        };
        for page in 1..=PAGES {
            let path = format!("/users/{login}/received_events?per_page=100&page={page}");
            // An answer is of one page: the later ones are asked for afresh.
            let etag = position.etag.as_deref().filter(|_| page == 1);
            let response = self.get(&path, etag).await?;
            let headers = response.headers().clone();
            if page == 1 {
                let asked = number(&headers, "x-poll-interval").map(Duration::from_secs);
                poll.every = asked.unwrap_or_default().max(POLL_INTERVAL);
            }
            if response.status() == StatusCode::NOT_MODIFIED {
                break;
            }
            let text = |value: &reqwest::header::HeaderValue| value.to_str().map(str::to_owned);
            let events: Vec<Value> = response.json().await.context("reading GitHub's events")?;
            let ids: Vec<String> = events
                .iter()
                .filter_map(|event| event["id"].as_str().map(str::to_owned))
                .collect();
            let caught_up = ids.iter().any(|id| seen.contains(id.as_str()));
            let events = events.into_iter().filter_map(|event| read(event, kinds));
            poll.found.extend(events);
            if page == 1 {
                poll.position = Some(Position {
                    etag: headers.get(ETAG).and_then(|value| text(value).ok()),
                    seen: ids,
                });
            }
            // A page may hold fewer than it is asked for without being the last.
            let more = headers
                .get(LINK)
                .and_then(|value| text(value).ok())
                .is_some_and(|links| links.contains("rel=\"next\""));
            if caught_up || !more {
                break;
            }
        }
        Ok(poll)
    }
}

#[derive(Deserialize)]
struct Event {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    actor: Actor,
    repo: Repo,
    payload: Payload,
    created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
struct Actor {
    login: String,
    avatar_url: Option<String>,
}

#[derive(Deserialize)]
struct Repo {
    /// Its owner and name.
    name: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Payload {
    action: Option<String>,
    release: Option<Release>,
    issue: Option<Issue>,
    pull_request: Option<PullRequest>,
}

#[derive(Deserialize)]
struct Release {
    html_url: String,
    tag_name: String,
    name: Option<String>,
}

#[derive(Deserialize)]
struct Issue {
    html_url: String,
    number: u64,
    title: String,
}

/// GitHub tells an event's pull request by its number, not its title.
#[derive(Deserialize)]
struct PullRequest {
    number: u64,
}

/// What `event` tells, when it is one of `kinds` that shows.
fn read(event: Value, kinds: Kinds) -> Option<Happening> {
    let wanted = match event["type"].as_str()? {
        "ReleaseEvent" => kinds.releases,
        "IssuesEvent" | "PullRequestEvent" => kinds.repository_activity,
        _ => false,
    };
    if !wanted {
        return None;
    }
    let event: Event = match serde_json::from_value(event) {
        Ok(event) => event,
        Err(err) => {
            tracing::warn!("skipping an event of GitHub's that cannot be read: {err}");
            return None;
        }
    };
    let action = event.payload.action.as_deref()?;
    let (action, url, subject) = match event.kind.as_str() {
        "ReleaseEvent" if action == "published" => {
            let release = event.payload.release?;
            let name = release.name.unwrap_or_default();
            let title = match name.trim() {
                "" => release.tag_name,
                name => name.to_owned(),
            };
            (
                GitHubAction::Released,
                release.html_url,
                Subject::Release(title),
            )
        }
        "IssuesEvent" => {
            let action = match action {
                "opened" => GitHubAction::IssueOpened,
                "closed" => GitHubAction::IssueClosed,
                "reopened" => GitHubAction::IssueReopened,
                _ => return None,
            };
            let issue = event.payload.issue?;
            (
                action,
                issue.html_url,
                Subject::Issue(issue.number, issue.title),
            )
        }
        "PullRequestEvent" => {
            let action = match action {
                "opened" => GitHubAction::PullRequestOpened,
                "closed" => GitHubAction::PullRequestClosed,
                "merged" => GitHubAction::PullRequestMerged,
                "reopened" => GitHubAction::PullRequestReopened,
                _ => return None,
            };
            let number = event.payload.pull_request?.number;
            let url = format!("https://github.com/{}/pull/{number}", event.repo.name);
            (action, url, Subject::PullRequest(number))
        }
        _ => return None,
    };
    Some(Happening {
        external_id: format!("event:{}", event.id),
        at: event.created_at,
        author: account(&event.actor.login, None, event.actor.avatar_url.as_deref()),
        unnamed: true,
        action,
        target: Target::Repository(event.repo.name),
        forked_from: None,
        url: Some(url),
        subject: Some(subject),
    })
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        sync::{Arc, Mutex},
    };

    use serde_json::json;

    use super::*;
    use crate::config::Secret;

    const ALL: Kinds = Kinds {
        releases: true,
        repository_activity: true,
    };

    /// An event as GitHub gives it: what is read of one, and some of the rest.
    fn event(kind: &str, payload: Value) -> Value {
        json!({
            "id": "25021375613",
            "type": kind,
            "actor": {
                "id": 7,
                "login": "ada",
                "display_login": "ada",
                "avatar_url": "https://avatars.githubusercontent.com/u/7?"
            },
            "repo": {"id": 9, "name": "engines/loom", "url": "https://api.github.com/repos/engines/loom"},
            "payload": payload,
            "public": true,
            "created_at": "2026-12-26T21:01:32Z"
        })
    }

    #[test]
    fn reads_issues() {
        let issue = json!({
            "html_url": "https://github.com/engines/loom/issues/12",
            "number": 12,
            "title": "Threads tangle"
        });
        let read = |action: &str| {
            read(
                event("IssuesEvent", json!({"action": action, "issue": issue})),
                ALL,
            )
        };
        let opened = read("opened").unwrap();
        assert_eq!(opened.external_id, "event:25021375613");
        assert_eq!(opened.at.to_rfc3339(), "2026-12-26T21:01:32+00:00");
        assert_eq!(opened.author.handle.as_deref(), Some("ada"));
        assert_eq!(opened.action, GitHubAction::IssueOpened);
        assert_eq!(opened.target, Target::Repository("engines/loom".into()));
        assert_eq!(
            opened.url.as_deref(),
            Some("https://github.com/engines/loom/issues/12")
        );
        assert_eq!(
            opened.subject,
            Some(Subject::Issue(12, "Threads tangle".into()))
        );
        assert_eq!(read("closed").unwrap().action, GitHubAction::IssueClosed);
        assert_eq!(
            read("reopened").unwrap().action,
            GitHubAction::IssueReopened
        );
        assert!(read("labeled").is_none());
    }

    #[test]
    fn reads_pull_requests_by_their_number() {
        let read = |action: &str| {
            let payload = json!({
                "action": action,
                "number": 700,
                "pull_request": {"id": 1, "number": 700, "url": "https://api.github.com/x"}
            });
            read(event("PullRequestEvent", payload), ALL)
        };
        let merged = read("merged").unwrap();
        assert_eq!(merged.action, GitHubAction::PullRequestMerged);
        assert_eq!(merged.subject, Some(Subject::PullRequest(700)));
        assert_eq!(
            merged.url.as_deref(),
            Some("https://github.com/engines/loom/pull/700")
        );
        for (word, action) in [
            ("opened", GitHubAction::PullRequestOpened),
            ("closed", GitHubAction::PullRequestClosed),
            ("reopened", GitHubAction::PullRequestReopened),
        ] {
            assert_eq!(read(word).unwrap().action, action);
        }
        assert!(read("synchronize").is_none());
    }

    #[test]
    fn a_release_is_named_by_its_tag_without_a_name() {
        let read = |name: Value| {
            let payload = json!({
                "action": "published",
                "release": {
                    "html_url": "https://github.com/engines/loom/releases/tag/v2",
                    "tag_name": "v2",
                    "name": name
                }
            });
            read(event("ReleaseEvent", payload), ALL).unwrap().subject
        };
        assert_eq!(read(json!("Two")), Some(Subject::Release("Two".into())));
        for none in [json!(null), json!(" ")] {
            assert_eq!(read(none), Some(Subject::Release("v2".into())));
        }
    }

    #[test]
    fn shows_only_the_kinds_asked_for() {
        let issue = json!({"action": "opened", "issue": {"html_url": "https://github.com/a/b/issues/1", "number": 1, "title": "T"}});
        let only_releases = Kinds {
            releases: true,
            repository_activity: false,
        };
        assert!(read(event("IssuesEvent", issue), only_releases).is_none());
        // Strangers' stars and forks of an organization's repositories, and the rest.
        for kind in [
            "WatchEvent",
            "ForkEvent",
            "PushEvent",
            "IssueCommentEvent",
            "NewEvent",
        ] {
            assert!(
                read(event(kind, json!({"action": "started"})), ALL).is_none(),
                "{kind}"
            );
        }
        // One that is not as it should be is skipped.
        assert!(read(event("IssuesEvent", json!({"action": "opened"})), ALL).is_none());
        assert!(read(json!({"type": "IssuesEvent"}), ALL).is_none());
        assert!(read(json!(null), ALL).is_none());
    }

    /// GitHub with `pages` of issue events, by their ids. The first page is
    /// called `"one"`.
    async fn serve(pages: &'static [&'static [&'static str]]) -> (GitHub, Asked) {
        use axum::{
            Router,
            extract::Query,
            http::{HeaderMap, StatusCode, Uri},
            response::IntoResponse,
            routing::get,
        };

        let asked = Asked::default();
        let log = asked.clone();
        let answer = move |uri: Uri,
                           Query(query): Query<HashMap<String, String>>,
                           headers: HeaderMap| {
            let page: usize = query["page"].parse().unwrap();
            let held = headers
                .get("if-none-match")
                .map(|v| v.to_str().unwrap().to_owned());
            assert_eq!(headers["authorization"], "Bearer secret");
            assert_eq!(uri.path(), "/users/ada/received_events");
            log.lock().unwrap().push((page, held.clone()));
            async move {
                let every = [("x-poll-interval", "90")];
                if held.as_deref() == Some("\"one\"") {
                    return (StatusCode::NOT_MODIFIED, every).into_response();
                }
                let events: Vec<Value> = pages[page - 1]
                    .iter()
                    .map(|id| {
                        let issue = json!({"html_url": "https://github.com/a/b/issues/1", "number": 1, "title": "T"});
                        let mut event = event("IssuesEvent", json!({"action": "opened", "issue": issue}));
                        event["id"] = json!(id);
                        event
                    })
                    .collect();
                let link = if page < pages.len() {
                    "<https://api.github.com/x>; rel=\"next\""
                } else {
                    "<https://api.github.com/x>; rel=\"first\""
                };
                let headers = [("etag", "\"one\""), ("link", link)];
                (every, headers, axum::Json(events)).into_response()
            }
        };
        let app = Router::new().route("/users/ada/received_events", get(answer));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        (GitHub::at(&address, Some(Secret::new("secret"))), asked)
    }

    /// The pages asked for, each with the answer it was held against.
    type Asked = Arc<Mutex<Vec<(usize, Option<String>)>>>;

    fn ids(poll: &Poll) -> Vec<&str> {
        let ids = poll.found.iter().map(|found| found.external_id.as_str());
        ids.map(|id| id.strip_prefix("event:").unwrap()).collect()
    }

    #[tokio::test]
    async fn reads_back_to_what_it_read_before() {
        let (github, asked) = serve(&[&["9", "7"], &["8", "3"], &["2"]]).await;
        let first = github
            .received("ada", ALL, &Position::default())
            .await
            .unwrap();
        assert_eq!(ids(&first), ["9", "7", "8", "3", "2"]);
        assert_eq!(first.every, Duration::from_secs(90));
        let position = first.position.unwrap();
        assert_eq!(position.seen, ["9", "7"]);
        assert_eq!(position.etag.as_deref(), Some("\"one\""));

        // Nothing changed.
        let again = github.received("ada", ALL, &position).await.unwrap();
        assert!(again.found.is_empty() && again.position.is_none());
        assert_eq!(again.every, Duration::from_secs(90));

        // As when started again: it knows what it read, not what it was called.
        let restarted = |seen: &str| Position {
            etag: None,
            seen: vec![seen.to_owned()],
        };
        let caught_up = github.received("ada", ALL, &restarted("7")).await.unwrap();
        assert_eq!(ids(&caught_up), ["9", "7"]);
        let behind = github.received("ada", ALL, &restarted("3")).await.unwrap();
        assert_eq!(ids(&behind), ["9", "7", "8", "3"]);

        let pages: Vec<usize> = asked
            .lock()
            .unwrap()
            .iter()
            .map(|(page, _)| *page)
            .collect();
        assert_eq!(pages, [1, 2, 3, 1, 1, 1, 2]);
    }
}
