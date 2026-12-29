//! [`GitHub`]: the requests to GitHub's REST and GraphQL APIs.

use std::{collections::HashMap, future::Future, time::Duration};

use anyhow::{Context, anyhow};
use chrono::Utc;
use futures::{StreamExt, stream::FuturesUnordered};
use reqwest::{
    RequestBuilder, Response, StatusCode,
    header::{ACCEPT, HeaderMap, RETRY_AFTER},
};
use serde_json::{Value, json};
use tokio::sync::{Mutex, OnceCell};

use super::{details::Details, follows::Page, profile::PROFILE_KEPT};
use crate::{
    config::Secret,
    sources::{FeedProfile, context::http_client, kept::Kept},
};

const API: &str = "https://api.github.com";

/// The version of the REST API the events are read in.
const API_VERSION: &str = "2026-03-10";

/// The most requests made at once. GitHub limits the time it spends on an
/// account's GraphQL requests in a minute.
const AT_ONCE: usize = 3;

/// The most profiles kept.
const MAX_PROFILES: usize = 500;

/// Why GitHub gave no answer.
#[derive(Debug, thiserror::Error)]
pub(super) enum Refusal {
    /// Its rate limit holds, for about `retry_after` if known.
    #[error("rate limited by GitHub")]
    RateLimited { retry_after: Option<Duration> },
    /// It took too long over the request: asking for less may do.
    #[error("GitHub took too long to answer")]
    TooSlow,
    #[error(transparent)]
    Failed(#[from] anyhow::Error),
}

pub(super) type Answer<T> = Result<T, Refusal>;

/// GitHub, asked as the account of the token. Shared by every GitHub feed and
/// by the profile previews.
pub struct GitHub {
    token: Option<Secret>,
    api: String,
    /// Built with the first request.
    http: OnceCell<reqwest::Client>,
    /// What repositories and pull requests are, kept for a while. Locked while
    /// GitHub is asked, so that feeds that ask for the same share the answer.
    pub(super) details: Mutex<Details>,
    /// Who accounts are, by login in lowercase; `None` for one there is not.
    pub(super) profiles: Kept<Option<FeedProfile>>,
    /// Whom people follow as last read, a page each, by its path.
    pub(super) following: Mutex<HashMap<String, Page>>,
}

impl GitHub {
    pub fn new(token: Option<Secret>) -> Self {
        Self::at(API, token)
    }

    /// GitHub at another address than its own (a test's).
    pub fn at(api: &str, token: Option<Secret>) -> Self {
        Self {
            token,
            api: api.trim_end_matches('/').to_owned(),
            http: OnceCell::new(),
            details: Mutex::default(),
            profiles: Kept::new(PROFILE_KEPT, MAX_PROFILES),
            following: Mutex::default(),
        }
    }

    async fn http(&self) -> anyhow::Result<&reqwest::Client> {
        self.http.get_or_try_init(async || http_client()).await
    }

    /// `GET` of `path`, with the `etag` of the answer held already, if any:
    /// GitHub then answers 304 when nothing changed, at no cost.
    pub(super) async fn get(&self, path: &str, etag: Option<&str>) -> Answer<Response> {
        let mut request = self
            .http()
            .await?
            .get(format!("{}{path}", self.api))
            .header("X-GitHub-Api-Version", API_VERSION);
        if let Some(etag) = etag {
            request = request.header("If-None-Match", etag);
        }
        self.send(request).await
    }

    /// The answer of the GraphQL API to `query`: its `data`, and its errors,
    /// which name what of the data is missing.
    pub(super) async fn query(&self, query: &str, variables: Value) -> Answer<Reply> {
        let request = self
            .http()
            .await?
            .post(format!("{}/graphql", self.api))
            .json(&json!({ "query": query, "variables": variables }));
        let response = self.send(request).await?;
        let retry_after = reset_in(response.headers());
        let reply: Value = response
            .json()
            .await
            .context("reading GitHub's answer")
            .map_err(Refusal::Failed)?;
        read_reply(reply, retry_after)
    }

    async fn send(&self, request: RequestBuilder) -> Answer<Response> {
        let token = self.token.as_ref().ok_or_else(|| {
            anyhow!("GITHUB_TOKEN is not set: give Overlord a GitHub access token (see README.md)")
        })?;
        let sent = request
            .bearer_auth(token.expose())
            .header(ACCEPT, "application/vnd.github+json")
            .send()
            .await;
        let response = match sent {
            Err(err) if err.is_timeout() => return Err(Refusal::TooSlow),
            // Without the address, which names the account.
            sent => sent
                .map_err(reqwest::Error::without_url)
                .context("asking GitHub")?,
        };
        let status = response.status();
        if status.is_success() || status == StatusCode::NOT_MODIFIED {
            return Ok(response);
        }
        let headers = response.headers().clone();
        let body: Value = response.json().await.unwrap_or_default();
        Err(refusal(
            status,
            &headers,
            body["message"].as_str().unwrap_or(""),
        ))
    }

    /// Asks about `all`, `size` at a time, and returns the answers in no
    /// order. What GitHub takes too long over is asked in halves; one alone it
    /// takes too long over is left out.
    pub(super) async fn in_batches<K, T, F>(
        &self,
        all: Vec<K>,
        size: usize,
        ask: impl Fn(Vec<K>) -> F,
    ) -> Answer<Vec<T>>
    where
        K: Clone,
        F: Future<Output = Answer<T>>,
    {
        let mut waiting: Vec<Vec<K>> = all.chunks(size).rev().map(<[K]>::to_vec).collect();
        let mut asking = FuturesUnordered::new();
        let mut answers = Vec::new();
        loop {
            while asking.len() < AT_ONCE
                && let Some(batch) = waiting.pop()
            {
                let asked = ask(batch.clone());
                asking.push(async move { (batch, asked.await) });
            }
            let Some((batch, answer)) = asking.next().await else {
                return Ok(answers);
            };
            match answer {
                Ok(answer) => answers.push(answer),
                Err(Refusal::TooSlow) if batch.len() > 1 => {
                    let (first, second) = batch.split_at(batch.len() / 2);
                    waiting.push(second.to_vec());
                    waiting.push(first.to_vec());
                }
                Err(Refusal::TooSlow) => {
                    tracing::warn!("GitHub took too long over one lookup; left out");
                }
                Err(refusal) => return Err(refusal),
            }
        }
    }
}

/// An answer of the GraphQL API that has data.
#[derive(Debug)]
pub(super) struct Reply {
    pub data: Value,
    errors: Vec<Value>,
}

impl Reply {
    /// Whether GitHub says that there is nothing at `path` that the token can
    /// see, rather than that it failed to look.
    pub fn is_missing(&self, path: &[&str]) -> bool {
        self.errors.iter().any(|error| {
            let at = error["path"].as_array().map_or(&[][..], Vec::as_slice);
            matches!(error["type"].as_str(), Some("NOT_FOUND" | "FORBIDDEN"))
                && at
                    .iter()
                    .map(Value::as_str)
                    .eq(path.iter().copied().map(Some))
        })
    }
}

fn read_reply(mut reply: Value, retry_after: Option<Duration>) -> Answer<Reply> {
    let mut part = |name: &str| reply.get_mut(name).map(Value::take).unwrap_or_default();
    let errors = match part("errors") {
        Value::Array(errors) => errors,
        _ => Vec::new(),
    };
    for error in &errors {
        match error["type"].as_str() {
            Some("RATE_LIMITED") => return Err(Refusal::RateLimited { retry_after }),
            Some("RESOURCE_LIMITS_EXCEEDED") => return Err(Refusal::TooSlow),
            _ => {}
        }
    }
    let data = part("data");
    if data.is_null() {
        let message = errors.first().and_then(|error| error["message"].as_str());
        return Err(anyhow!("GitHub answered: {}", message.unwrap_or("nothing")).into());
    }
    Ok(Reply { data, errors })
}

/// Why a request that failed did.
fn refusal(status: StatusCode, headers: &HeaderMap, message: &str) -> Refusal {
    let spent = headers
        .get("x-ratelimit-remaining")
        .is_some_and(|v| v == "0");
    let limited = status == StatusCode::TOO_MANY_REQUESTS
        || status == StatusCode::FORBIDDEN
            && (spent
                || headers.contains_key(RETRY_AFTER)
                || message.to_ascii_lowercase().contains("rate limit"));
    if limited {
        return Refusal::RateLimited {
            retry_after: number(headers, RETRY_AFTER.as_str())
                .map(Duration::from_secs)
                .or_else(|| spent.then(|| reset_in(headers)).flatten()),
        };
    }
    match status {
        StatusCode::UNAUTHORIZED => {
            anyhow!("GitHub rejected GITHUB_TOKEN. Replace the token and restart Overlord").into()
        }
        StatusCode::BAD_GATEWAY | StatusCode::GATEWAY_TIMEOUT => Refusal::TooSlow,
        _ if message.is_empty() => anyhow!("GitHub answered {status}").into(),
        _ => anyhow!("GitHub answered {}: {message}", status.as_u16()).into(),
    }
}

/// How long until the rate limit a response tells of resets.
fn reset_in(headers: &HeaderMap) -> Option<Duration> {
    let at = i64::try_from(number(headers, "x-ratelimit-reset")?).ok()?;
    let seconds = at.saturating_sub(Utc::now().timestamp());
    Some(Duration::from_secs(seconds.max(1).unsigned_abs()))
}

/// The whole number in the header `name`.
pub(super) fn number(headers: &HeaderMap, name: &str) -> Option<u64> {
    headers.get(name)?.to_str().ok()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
        pairs
            .iter()
            .map(|(name, value)| (name.parse().unwrap(), value.parse().unwrap()))
            .collect()
    }

    #[test]
    fn a_rate_limit_is_told_from_other_refusals() {
        let soon = (Utc::now().timestamp() + 90).to_string();
        let spent = headers(&[
            ("x-ratelimit-remaining", "0"),
            ("x-ratelimit-reset", soon.as_str()),
        ]);
        let Refusal::RateLimited {
            retry_after: Some(wait),
        } = refusal(StatusCode::FORBIDDEN, &spent, "")
        else {
            panic!("the limit is spent");
        };
        assert!((80..=90).contains(&wait.as_secs()), "{wait:?}");

        // The secondary limit says how long in another header, or only that it is one.
        let secondary = headers(&[("retry-after", "30"), ("x-ratelimit-remaining", "4000")]);
        assert!(matches!(
            refusal(StatusCode::FORBIDDEN, &secondary, ""),
            Refusal::RateLimited { retry_after: Some(wait) } if wait.as_secs() == 30
        ));
        let words = "You have exceeded a secondary rate limit.";
        assert!(matches!(
            refusal(StatusCode::FORBIDDEN, &headers(&[]), words),
            Refusal::RateLimited { retry_after: None }
        ));
        // The primary limit's reset says nothing of when that one ends.
        let reset = headers(&[
            ("x-ratelimit-remaining", "4000"),
            ("x-ratelimit-reset", soon.as_str()),
        ]);
        assert!(matches!(
            refusal(StatusCode::TOO_MANY_REQUESTS, &reset, ""),
            Refusal::RateLimited { retry_after: None }
        ));

        let forbidden = refusal(StatusCode::FORBIDDEN, &headers(&[]), "Not yours");
        assert_eq!(forbidden.to_string(), "GitHub answered 403: Not yours");
        assert_eq!(
            refusal(StatusCode::UNAUTHORIZED, &headers(&[]), "Bad credentials").to_string(),
            "GitHub rejected GITHUB_TOKEN. Replace the token and restart Overlord"
        );
        assert!(matches!(
            refusal(StatusCode::BAD_GATEWAY, &headers(&[]), ""),
            Refusal::TooSlow
        ));
    }

    #[test]
    fn a_reply_says_what_is_missing() {
        let reply = json!({
            "data": {"r0": null, "r1": {"p7": null}, "r2": null},
            "errors": [
                {"type": "NOT_FOUND", "path": ["r0"], "message": "no"},
                {"type": "NOT_FOUND", "path": ["r1", "p7"], "message": "no"},
                {"path": ["r2"], "message": "Something went wrong"}
            ]
        });
        let reply = read_reply(reply, None).unwrap();
        assert!(reply.is_missing(&["r0"]));
        assert!(!reply.is_missing(&["r1"]));
        assert!(reply.is_missing(&["r1", "p7"]));
        assert!(!reply.is_missing(&["r2"]));

        let refused = |kind: &str| {
            read_reply(json!({"errors": [{"type": kind, "message": "no"}]}), None).unwrap_err()
        };
        assert!(matches!(
            refused("RATE_LIMITED"),
            Refusal::RateLimited { .. }
        ));
        assert!(matches!(
            refused("RESOURCE_LIMITS_EXCEEDED"),
            Refusal::TooSlow
        ));
        assert_eq!(refused("OTHER").to_string(), "GitHub answered: no");
        assert_eq!(
            read_reply(json!([]), None).unwrap_err().to_string(),
            "GitHub answered: nothing"
        );
    }

    #[tokio::test]
    async fn what_takes_too_long_is_asked_in_halves() {
        let github = GitHub::at("http://127.0.0.1:1", None);
        let asked = Mutex::new(Vec::new());
        let answers = github
            .in_batches((1..=6).collect(), 4, |batch: Vec<u32>| {
                asked.lock().unwrap().push(batch.clone());
                async move {
                    // 3 is slow however it is asked.
                    if batch.contains(&3) {
                        return Err(Refusal::TooSlow);
                    }
                    Ok(batch)
                }
            })
            .await
            .unwrap();
        let mut found = answers.concat();
        found.sort_unstable();
        assert_eq!(found, [1, 2, 4, 5, 6]);
        assert_eq!(asked.lock().unwrap().len(), 6, "{asked:?}");

        let failed: Answer<Vec<u32>> = github
            .in_batches(vec![1], 4, |_| async { Err(anyhow!("no").into()) })
            .await;
        assert_eq!(failed.unwrap_err().to_string(), "no");
    }

    #[tokio::test]
    async fn nothing_is_asked_without_a_token() {
        let github = GitHub::at("http://127.0.0.1:1", None);
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
        let refused = github.get("/user", None).await.unwrap_err();
        assert!(
            refused.to_string().starts_with("GITHUB_TOKEN is not set"),
            "{refused}"
        );
    }
}
