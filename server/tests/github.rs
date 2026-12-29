//! The GitHub source under the supervisor, with a fake GitHub in its place.

mod common;

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Json, Router,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use common::{call, dashboard_id, eventually, setup, watch_feeds};
use overlord::{
    config::Secret,
    models::FeedState,
    sources::{
        SourceRegistry,
        github::{GitHub, GitHubActivitySource, GitHubProfiles, RESOLVER},
    },
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// What the fake was asked: `user`, `events`, or a GraphQL query's variables.
type Asked = Arc<Mutex<Vec<Value>>>;

const LOOM: &str = "engines/loom";

/// A repository as GraphQL tells of it.
fn repository(name: &str) -> Value {
    json!({
        "nameWithOwner": name,
        "url": format!("https://github.com/{name}"),
        "description": "Weaves.",
        "stargazerCount": 1200,
        "primaryLanguage": {"name": "Rust", "color": "#dea584"},
        "owner": {"__typename": "Organization", "avatarUrl": "https://avatars.githubusercontent.com/u/9?v=4"},
        "p7": {"title": "Untangle the threads"}
    })
}

/// The answer to a GraphQL query, told apart by what it asks for.
fn answer(asked: &Value) -> Value {
    let query = asked["query"].as_str().unwrap();
    let variables = &asked["variables"];
    if query.contains("viewer") {
        return json!({"data": {"viewer": {"following": {
            "pageInfo": {"hasNextPage": false, "endCursor": null},
            "nodes": [{"id": "U_grace", "login": "grace"}]
        }}}});
    }
    if query.contains("nodes(ids:$ids)") {
        assert_eq!(variables["ids"], json!(["U_grace"]));
        return json!({"data": {"nodes": [{
            "databaseId": 8,
            "login": "grace",
            "name": "Grace Loop",
            "avatarUrl": "https://avatars.githubusercontent.com/u/8?v=4",
            "starredRepositories": {"edges": [{
                "starredAt": "2026-12-26T12:00:00Z",
                "node": {"databaseId": 11, "nameWithOwner": LOOM}
            }]},
            "repositories": {"nodes": [
                {
                    "databaseId": 12, "nameWithOwner": "grace/secret",
                    "createdAt": "2026-12-25T12:00:00Z", "isFork": false, "parent": null
                },
                {
                    "databaseId": 13, "nameWithOwner": "grace/loom",
                    "createdAt": "2026-12-24T12:00:00Z", "isFork": true,
                    "parent": {"nameWithOwner": LOOM}
                }
            ]},
            "following": {"totalCount": 2, "nodes": [
                {"databaseId": 21, "login": "lin", "avatarUrl": null},
                {"databaseId": 20, "login": "ada", "avatarUrl": null}
            ]}
        }]}});
    }
    if query.contains("user(login:$login)") {
        return match variables["login"].as_str() {
            Some("grace") => json!({"data": {"user": {"login": "grace", "name": "Grace Loop"}}}),
            _ => {
                json!({"data": {"user": null}, "errors": [{"type": "NOT_FOUND", "path": ["user"]}]})
            }
        };
    }
    if query.contains("repositoryOwner") {
        assert_eq!(*variables, json!({"l0": "engines", "l1": "lin"}));
        return json!({"data": {
            "a0": {
                "__typename": "Organization", "login": "engines", "name": "Engines",
                "bio": "Looms.", "avatarUrl": null, "repositories": {"totalCount": 10}
            },
            "a1": {
                "__typename": "User", "login": "lin", "name": "Lin Ker", "bio": null,
                "avatarUrl": null, "followers": {"totalCount": 2}, "repositories": {"totalCount": 6}
            }
        }});
    }
    if query.contains("$l0") {
        assert_eq!(*variables, json!({"l0": "lin"}), "an app is not looked up");
        return json!({"data": {"u0": {"name": "Lin Ker"}}});
    }
    // What repositories are: only the looms can be seen.
    let mut data = json!({});
    let mut errors = Vec::new();
    for index in 0.. {
        let Some(owner) = variables[format!("o{index}")].as_str() else {
            break;
        };
        let name = format!(
            "{owner}/{}",
            variables[format!("n{index}")].as_str().unwrap()
        );
        let alias = format!("r{index}");
        data[&alias] = if name.ends_with("/loom") {
            repository(&name)
        } else {
            errors.push(json!({"type": "NOT_FOUND", "path": [alias]}));
            Value::Null
        };
    }
    json!({"data": data, "errors": errors})
}

fn events() -> Value {
    json!([
        {
            "id": "2", "type": "PullRequestEvent",
            "actor": {"login": "dependabot[bot]", "avatar_url": "https://avatars.githubusercontent.com/in/1?"},
            "repo": {"name": LOOM},
            "payload": {"action": "merged", "pull_request": {"number": 7}},
            "created_at": "2026-12-26T14:00:00Z"
        },
        {
            "id": "3", "type": "IssuesEvent",
            "actor": {"login": "lin", "avatar_url": null},
            "repo": {"name": LOOM},
            "payload": {"action": "opened", "issue": {
                "html_url": "https://github.com/engines/loom/issues/6", "number": 6, "title": "Knots"
            }},
            "created_at": "2026-12-26T13:30:00Z"
        },
        {
            "id": "1", "type": "WatchEvent",
            "actor": {"login": "stranger", "avatar_url": null},
            "repo": {"name": LOOM},
            "payload": {"action": "started"},
            "created_at": "2026-12-26T13:00:00Z"
        }
    ])
}

/// A GitHub that answers as above to the token `good`, that its limit holds
/// to `spent`, and that it knows no such token to any other.
async fn fake_github() -> (String, Asked) {
    fn refused(headers: &HeaderMap) -> Option<Response> {
        match headers["authorization"].to_str().unwrap() {
            "Bearer good" => None,
            "Bearer spent" => {
                let limit = [("retry-after", "600"), ("x-ratelimit-remaining", "0")];
                let body = Json(json!({"message": "API rate limit exceeded"}));
                Some((StatusCode::FORBIDDEN, limit, body).into_response())
            }
            _ => {
                let body = Json(json!({"message": "Bad credentials"}));
                Some((StatusCode::UNAUTHORIZED, body).into_response())
            }
        }
    }
    let asked = Asked::default();
    let (user, received, graphql) = (asked.clone(), asked.clone(), asked.clone());
    let following = asked.clone();
    let app = Router::new()
        .route(
            "/user",
            get(async move |headers: HeaderMap| {
                user.lock().unwrap().push("user".into());
                refused(&headers).unwrap_or_else(|| Json(json!({"login": "ada"})).into_response())
            }),
        )
        .route(
            "/users/ada/received_events",
            get(async move |headers: HeaderMap| {
                received.lock().unwrap().push("events".into());
                refused(&headers).unwrap_or_else(|| Json(events()).into_response())
            }),
        )
        .route(
            "/users/grace/following",
            get(async move |headers: HeaderMap| {
                following.lock().unwrap().push("following".into());
                let account = |id, login, kind| json!({"id": id, "login": login, "avatar_url": null, "type": kind});
                refused(&headers).unwrap_or_else(|| {
                    Json(json!([
                        account(5, "engines", "Organization"),
                        account(20, "ada", "User"),
                        account(21, "lin", "User")
                    ]))
                    .into_response()
                })
            }),
        )
        .route(
            "/graphql",
            post(async move |headers: HeaderMap, Json(asked): Json<Value>| {
                graphql.lock().unwrap().push(asked["variables"].clone());
                refused(&headers).unwrap_or_else(|| Json(answer(&asked)).into_response())
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (address, asked)
}

/// Overlord reading the fake with `token`, and what the fake is asked.
async fn overlord(pool: PgPool, token: Option<&str>) -> (AppState, Router, Asked) {
    let (address, asked) = fake_github().await;
    let github = Arc::new(GitHub::at(&address, token.map(Secret::new)));
    let mut registry = SourceRegistry::empty();
    registry.register(GitHubActivitySource::new(github.clone()));
    registry.register_profiles(RESOLVER, GitHubProfiles::new(github));
    let (state, app) = setup(pool, registry).await;
    (state, app, asked)
}

async fn create_feed(app: &Router, config: Value) -> Uuid {
    let dash = dashboard_id(app).await;
    let (status, widget) = call(
        app,
        "POST",
        &format!("/api/v1/dashboards/{dash}/widgets"),
        Some(json!({
            "kind": "feed",
            "layout": {"x": 0, "y": 0, "w": 12, "h": 12},
            "feed": {"source": "github_activity", "config": config}
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{widget}");
    widget["feed"]["id"].as_str().unwrap().parse().unwrap()
}

/// The payloads of a feed's items, once it works.
async fn payloads(state: &AppState, app: &Router, feed_id: Uuid) -> Vec<Value> {
    let ok = async || state.hub.status(feed_id).state == FeedState::Ok;
    assert!(eventually(Duration::from_secs(10), ok).await);
    let uri = format!("/api/v1/feeds/{feed_id}/items");
    let (_, page) = call(app, "GET", &uri, None).await;
    let items = page["items"].as_array().unwrap();
    items.iter().map(|item| item["payload"].clone()).collect()
}

#[sqlx::test]
async fn shows_what_the_followed_people_do(pool: PgPool) {
    let (state, app, asked) = overlord(pool, Some("good")).await;
    let feed_id = create_feed(&app, json!({})).await;
    let _watching = watch_feeds(&state).await;
    let shown = payloads(&state, &app, feed_id).await;
    assert_eq!(shown.len(), 3, "{shown:?}");
    assert_eq!(
        shown[0],
        json!({
            "author": {
                "name": "Grace Loop",
                "handle": "grace",
                "avatar": "https://avatars.githubusercontent.com/u/8?v=4",
                "url": "https://github.com/grace"
            },
            "action": "starred",
            "url": "https://github.com/engines/loom",
            "summary": "starred engines/loom",
            "repository": {
                "name": "engines/loom",
                "url": "https://github.com/engines/loom",
                "description": "Weaves.",
                "language": {"name": "Rust", "color": "#dea584"},
                "stars": 1200,
                "avatar": "https://avatars.githubusercontent.com/u/9?v=4",
                "organization": true
            }
        })
    );
    // One the token cannot see shows by its name.
    assert_eq!(shown[1]["action"], "created");
    assert_eq!(
        shown[1]["repository"],
        json!({"name": "grace/secret", "url": "https://github.com/grace/secret"})
    );
    // A fork shows itself, and says what it is a fork of.
    assert_eq!(shown[2]["action"], "forked");
    assert_eq!(shown[2]["url"], "https://github.com/grace/loom");
    assert_eq!(shown[2]["summary"], "forked engines/loom");
    assert_eq!(shown[2]["repository"]["name"], "grace/loom");
    assert_eq!(shown[2]["repository"]["stars"], 1200);
    assert_eq!(shown[2]["forked_from"], shown[0]["repository"]);
    // Whom it follows, what they did, whom they follow, what the repositories
    // are: no events, and no account, since no follow is known to be new.
    let asked = asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 4, "{asked:?}");
    assert!(!asked.contains(&json!("events")));
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn shows_whom_the_followed_people_followed_since(pool: PgPool) {
    let (state, app, _) = overlord(pool.clone(), Some("good")).await;
    let feed_id = create_feed(&app, json!({})).await;
    // As the last poll left it.
    let known = json!({"follows": {"8": {"people": [20], "total": 1, "organizations": []}}});
    sqlx::query("UPDATE feeds SET state = $1 WHERE id = $2")
        .bind(known)
        .bind(feed_id)
        .execute(&pool)
        .await
        .unwrap();
    let _watching = watch_feeds(&state).await;
    let shown = payloads(&state, &app, feed_id).await;
    // Above the star, the repository and the fork, which are older.
    assert_eq!(shown.len(), 5, "{shown:?}");
    assert_eq!(shown[0]["author"]["handle"], "grace");
    assert_eq!(shown[0]["action"], "followed");
    assert_eq!(shown[0]["url"], "https://github.com/lin");
    assert_eq!(shown[0]["summary"], "followed lin");
    assert!(shown[0].get("repository").is_none());
    assert_eq!(
        shown[0]["followed"],
        json!({
            "user": {"name": "Lin Ker", "handle": "lin", "url": "https://github.com/lin"},
            "repositories": 6,
            "followers": 2
        })
    );
    assert_eq!(shown[1]["followed"]["user"]["handle"], "engines");
    assert_eq!(shown[1]["followed"]["organization"], true);
    // They are known from then on.
    let saved = async || {
        let state: Value = sqlx::query_scalar("SELECT state FROM feeds WHERE id = $1")
            .bind(feed_id)
            .fetch_one(&pool)
            .await
            .unwrap();
        state["follows"]["8"] == json!({"people": [21, 20], "total": 2, "organizations": [5]})
    };
    assert!(eventually(Duration::from_secs(10), saved).await);
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn shows_the_events_the_account_receives(pool: PgPool) {
    let (state, app, asked) = overlord(pool, Some("good")).await;
    let config = json!({"stars": false, "repositories": false, "follows": false, "repository_activity": true});
    let feed_id = create_feed(&app, config).await;
    let _watching = watch_feeds(&state).await;
    let shown = payloads(&state, &app, feed_id).await;
    // Not the stranger's star.
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert_eq!(shown[0]["action"], "pull_request_merged");
    assert_eq!(shown[0]["author"]["name"], "dependabot");
    assert_eq!(shown[0]["url"], "https://github.com/engines/loom/pull/7");
    assert_eq!(
        shown[0]["subject"],
        json!({"title": "Untangle the threads", "number": 7})
    );
    // An event tells a login, and the name is looked up.
    assert_eq!(shown[1]["author"]["name"], "Lin Ker");
    assert_eq!(shown[1]["author"]["handle"], "lin");
    let asked = asked.lock().unwrap().clone();
    // Whose token it is, the events, the repository and the name.
    assert_eq!(asked[..2], [json!("user"), json!("events")]);
    assert_eq!(asked.len(), 4, "{asked:?}");
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn a_rate_limit_stalls_the_feed(pool: PgPool) {
    let (state, app, _) = overlord(pool, Some("spent")).await;
    let feed_id = create_feed(&app, json!({})).await;
    let _watching = watch_feeds(&state).await;
    let stalled = async || state.hub.status(feed_id).state == FeedState::Warning;
    assert!(eventually(Duration::from_secs(10), stalled).await);
    let status = state.hub.status(feed_id);
    assert_eq!(
        status.message.as_deref(),
        Some("Encountered a rate-limit from GitHub.")
    );
    let wait = status.due_at.unwrap() - chrono::Utc::now();
    assert!((580..=600).contains(&wait.num_seconds()), "{wait}");
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn a_token_that_is_missing_or_refused_is_an_error(pool: PgPool) {
    for (token, says) in [
        (None, "GITHUB_TOKEN is not set"),
        (Some("bad"), "GitHub rejected GITHUB_TOKEN."),
    ] {
        let (state, app, _) = overlord(pool.clone(), token).await;
        let feed_id = create_feed(&app, json!({})).await;
        let _watching = watch_feeds(&state).await;
        let failed = async || state.hub.status(feed_id).state == FeedState::Error;
        assert!(eventually(Duration::from_secs(10), failed).await);
        let message = state.hub.status(feed_id).message.unwrap();
        assert!(message.starts_with(says), "{message}");
        assert!(!message.contains("bad"), "{message}");
        state.supervisor.shutdown().await;
    }
}

#[sqlx::test]
async fn tells_who_people_are(pool: PgPool) {
    let (state, app, asked) = overlord(pool, Some("good")).await;
    for handle in ["grace", "Grace"] {
        let uri = format!("/api/v1/profiles/github/{handle}");
        let (status, profile) = call(&app, "GET", &uri, None).await;
        assert_eq!(status, StatusCode::OK, "{profile}");
        assert_eq!(profile["user"]["name"], "Grace Loop");
    }
    for handle in ["nobody", "nobody"] {
        let uri = format!("/api/v1/profiles/github/{handle}");
        let (status, _) = call(&app, "GET", &uri, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }
    // Each asked about once, and a login that can be none not at all.
    let (status, _) = call(&app, "GET", "/api/v1/profiles/github/a.b", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(asked.lock().unwrap().len(), 2);
    state.supervisor.shutdown().await;
}
