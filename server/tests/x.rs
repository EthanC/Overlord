//! The X sources under the supervisor, with a fake in place of twscrape (no
//! Python, no network), plus a live search and trends that are run by hand.

mod common;

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use chrono::{TimeDelta, TimeZone, Utc};
use common::{call, dashboard_id, eventually, setup, watch_feeds};
use overlord::{
    models::FeedState,
    sources::{
        FeedImage, FeedPost, FeedProfile, FeedTranslation, FeedUser, MAX_CHECK_TEXT,
        SourceRegistry, StockQuote,
        x::{
            Budget, HomeRequest, HomeTimeline, Pacer, PostOutcome, Product, ProfileOutcome, Queue,
            SearchOutcome, SearchRequest, States, StatesRequest, StockOutcome, StreamOutcome,
            TranslateRequest, Translations, Trend, TrendCategory, TrendsOutcome, TrendsRequest,
            TwscrapeApi, XApi, XHomeSource, XPosts, XProfiles, XSearchSource, XStocks, XStreams,
            XTrendsSource, parent, post, profile, stock, stream,
            trends::{TrendMetadata, TrendUrl},
            tweet::{Stock, TextLink, Translation, Tweet, User, UserRef},
        },
    },
    state::AppState,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

/// Answers searches, home timelines and trends from a script and records
/// them. Out of script, it finds nothing.
#[derive(Default)]
struct FakeX {
    replies: Mutex<VecDeque<anyhow::Result<SearchOutcome>>>,
    requests: Mutex<Vec<SearchRequest>>,
    home_replies: Mutex<VecDeque<anyhow::Result<SearchOutcome>>>,
    home_requests: Mutex<Vec<HomeRequest>>,
    trend_replies: Mutex<VecDeque<anyhow::Result<TrendsOutcome>>>,
    trend_requests: Mutex<Vec<TrendsRequest>>,
    /// How broadcasts and Spaces stand, whoever asks.
    states: Mutex<States>,
    state_requests: Mutex<Vec<StatesRequest>>,
    /// The translations X makes when asked, by post id; the posts past
    /// `translations_left` have no turn.
    translations: Mutex<HashMap<String, Translation>>,
    translations_left: Mutex<usize>,
    translate_requests: Mutex<Vec<Vec<String>>>,
    /// Where media keys play from; nothing plays by any other.
    streams: Mutex<HashMap<String, StreamOutcome>>,
    stream_requests: Mutex<Vec<String>>,
    /// What assets trade at, by symbol; X knows no other.
    stocks: Mutex<HashMap<String, StockOutcome>>,
    stock_requests: Mutex<Vec<String>>,
    /// Who accounts are, by handle; X shows no other.
    profiles: Mutex<HashMap<String, ProfileOutcome>>,
    profile_requests: Mutex<Vec<String>>,
    /// Posts by their id; X shows no other.
    posts: Mutex<HashMap<String, PostOutcome>>,
    post_requests: Mutex<Vec<String>>,
    /// The posts that were deleted, by id; X has every other.
    deleted: Mutex<HashSet<String>>,
    standing_requests: Mutex<Vec<Vec<String>>>,
    /// Paces the feeds on auto, without jitter. X's rate limits are told to
    /// it by the test, not by the replies.
    pacer: Pacer,
}

impl FakeX {
    fn new(replies: impl IntoIterator<Item = anyhow::Result<SearchOutcome>>) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(replies.into_iter().collect()),
            ..Self::default()
        })
    }

    fn with_trends(replies: impl IntoIterator<Item = anyhow::Result<TrendsOutcome>>) -> Arc<Self> {
        Arc::new(Self {
            trend_replies: Mutex::new(replies.into_iter().collect()),
            ..Self::default()
        })
    }

    fn with_home(replies: impl IntoIterator<Item = anyhow::Result<SearchOutcome>>) -> Arc<Self> {
        Arc::new(Self {
            home_replies: Mutex::new(replies.into_iter().collect()),
            ..Self::default()
        })
    }

    fn home_requests(&self) -> Vec<HomeRequest> {
        self.home_requests.lock().unwrap().clone()
    }

    fn requests(&self) -> Vec<SearchRequest> {
        self.requests.lock().unwrap().clone()
    }

    fn trend_requests(&self) -> Vec<TrendsRequest> {
        self.trend_requests.lock().unwrap().clone()
    }
}

#[async_trait]
impl XApi for FakeX {
    async fn search(&self, request: &SearchRequest) -> anyhow::Result<SearchOutcome> {
        self.requests.lock().unwrap().push(request.clone());
        self.replies
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Ok(SearchOutcome::Tweets(Vec::new())))
    }

    async fn home(&self, request: &HomeRequest) -> anyhow::Result<SearchOutcome> {
        self.home_requests.lock().unwrap().push(request.clone());
        self.home_replies
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Ok(SearchOutcome::Tweets(Vec::new())))
    }

    async fn trends(&self, request: &TrendsRequest) -> anyhow::Result<TrendsOutcome> {
        self.trend_requests.lock().unwrap().push(request.clone());
        self.trend_replies
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Ok(TrendsOutcome::Trends(Vec::new())))
    }

    async fn states(&self, request: &StatesRequest) -> anyhow::Result<States> {
        self.state_requests.lock().unwrap().push(request.clone());
        Ok(self.states.lock().unwrap().clone())
    }

    async fn translate(&self, request: &TranslateRequest) -> anyhow::Result<Translations> {
        let ids: Vec<String> = request.posts.iter().map(|post| post.id.clone()).collect();
        self.translate_requests.lock().unwrap().push(ids.clone());
        let mut left = self.translations_left.lock().unwrap();
        let asked: Vec<String> = ids.into_iter().take(*left).collect();
        *left -= asked.len();
        let known = self.translations.lock().unwrap();
        let made = asked
            .iter()
            .filter_map(|id| Some((id.clone(), known.get(id)?.clone())))
            .collect();
        Ok(Translations { asked, made })
    }

    async fn stream(&self, media_key: &str) -> anyhow::Result<StreamOutcome> {
        self.stream_requests.lock().unwrap().push(media_key.into());
        let streams = self.streams.lock().unwrap();
        Ok(streams
            .get(media_key)
            .cloned()
            .unwrap_or(StreamOutcome::Missing))
    }

    async fn stock(&self, symbol: &str) -> anyhow::Result<StockOutcome> {
        self.stock_requests.lock().unwrap().push(symbol.into());
        let stocks = self.stocks.lock().unwrap();
        Ok(stocks.get(symbol).cloned().unwrap_or(StockOutcome::Missing))
    }

    async fn profile(&self, handle: &str) -> anyhow::Result<ProfileOutcome> {
        self.profile_requests.lock().unwrap().push(handle.into());
        let profiles = self.profiles.lock().unwrap();
        Ok(profiles
            .get(handle)
            .cloned()
            .unwrap_or(ProfileOutcome::Missing))
    }

    async fn post(&self, id: &str, _translate: bool) -> anyhow::Result<PostOutcome> {
        self.post_requests.lock().unwrap().push(id.into());
        let posts = self.posts.lock().unwrap();
        Ok(posts.get(id).cloned().unwrap_or(PostOutcome::Missing))
    }

    async fn standing(&self, ids: &[String]) -> anyhow::Result<HashMap<String, bool>> {
        self.standing_requests.lock().unwrap().push(ids.to_vec());
        let deleted = self.deleted.lock().unwrap();
        Ok(ids
            .iter()
            .map(|id| (id.clone(), !deleted.contains(id)))
            .collect())
    }

    fn pacer(&self) -> &Pacer {
        &self.pacer
    }
}

fn registry(x: &Arc<FakeX>) -> SourceRegistry {
    let mut registry = SourceRegistry::empty();
    registry.register(XSearchSource::new(x.clone()));
    registry.register(XHomeSource::new(x.clone()));
    registry.register(XTrendsSource::new(x.clone()));
    registry.register_media(stream::RESOLVER, XStreams::new(x.clone()));
    registry.register_stocks(stock::RESOLVER, XStocks::new(x.clone()));
    registry.register_profiles(profile::RESOLVER, XProfiles::new(x.clone()));
    registry.register_posts(parent::RESOLVER, XPosts::new(x.clone()));
    registry
}

fn tweet(id: u64, minute: u32, likes: u64) -> Tweet {
    Tweet {
        id: id.to_string(),
        url: format!("https://x.com/ada/status/{id}"),
        date: Some(Utc.with_ymd_and_hms(2026, 12, 1, 12, minute, 0).unwrap()),
        user: User {
            username: "ada".into(),
            displayname: "Ada".into(),
            ..User::default()
        },
        raw_content: format!("post {id}"),
        like_count: likes,
        ..Tweet::default()
    }
}

async fn create_widget(app: &Router, config: Value) -> Uuid {
    let dash = dashboard_id(app).await;
    let (status, widget) = call(
        app,
        "POST",
        &format!("/api/v1/dashboards/{dash}/widgets"),
        Some(json!({
            "kind": "feed",
            "layout": { "x": 0, "y": 0, "w": 4, "h": 4 },
            "feed": { "source": "x_search", "config": config }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{widget}");
    widget["feed"]["id"].as_str().unwrap().parse().unwrap()
}

async fn items(app: &Router, feed_id: Uuid) -> Vec<Value> {
    let (status, page) = call(app, "GET", &format!("/api/v1/feeds/{feed_id}/items"), None).await;
    assert_eq!(status, StatusCode::OK);
    page["items"].as_array().unwrap().clone()
}

/// Whether the feed reaches the status `Ok`. A poll sets it once its posts (or
/// list) are stored, so they can be read a moment before it shows.
async fn is_ok(state: &AppState, feed_id: Uuid) -> bool {
    eventually(Duration::from_secs(5), || async {
        state.hub.status(feed_id).state == FeedState::Ok
    })
    .await
}

/// Waits for the feed to be stalled by X's rate limit, resetting in `seconds`.
async fn assert_rate_limited(state: &AppState, feed_id: Uuid, seconds: i64) {
    assert!(
        eventually(Duration::from_secs(5), || async {
            state.hub.status(feed_id).state == FeedState::Warning
        })
        .await
    );
    let status = state.hub.status(feed_id);
    assert_eq!(
        status.message.as_deref(),
        Some("Encountered a rate-limit from X.")
    );
    let wait = (status.due_at.unwrap() - status.updated_at).num_seconds();
    assert!((seconds - 1..=seconds).contains(&wait), "{wait}");
}

/// Whether the feed's source saves `id` as the newest post it has seen, the
/// last thing a poll does: a feed stopped before that starts over.
async fn saved_newest(pool: &PgPool, feed_id: Uuid, id: u64) -> bool {
    eventually(Duration::from_secs(5), || async {
        let state: Value = sqlx::query_scalar("SELECT state FROM feeds WHERE id = $1")
            .bind(feed_id)
            .fetch_one(pool)
            .await
            .unwrap();
        state["since_id"] == id
    })
    .await
}

async fn polled(x: &FakeX, times: usize) -> bool {
    eventually(Duration::from_secs(5), || async {
        x.requests().len() >= times
    })
    .await
}

#[sqlx::test]
async fn polls_store_posts_and_resume_from_the_newest(pool: PgPool) {
    let x = FakeX::new([
        Ok(SearchOutcome::Tweets(vec![
            tweet(102, 2, 0),
            tweet(103, 3, 5),
            tweet(101, 1, 0),
        ])),
        Ok(SearchOutcome::Tweets(vec![
            tweet(104, 4, 0),
            tweet(103, 3, 50),
        ])),
        Ok(SearchOutcome::RateLimited {
            retry_after: Some(Duration::from_secs(600)),
        }),
    ]);

    // The first poll reads a backlog.
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let feed_id = create_widget(&app, json!({ "all_words": "  rust lang:en " })).await;
    let _watching = watch_feeds(&state).await;
    assert!(polled(&x, 1).await);
    assert_eq!(
        x.requests()[0],
        SearchRequest {
            query: "rust lang:en".into(),
            product: Product::Latest,
            max_pages: 3,
            since_id: None,
        }
    );
    assert!(is_ok(&state, feed_id).await);
    let stored = items(&app, feed_id).await;
    let ids: Vec<&str> = stored
        .iter()
        .map(|item| item["external_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["103", "102", "101"], "newest first");
    assert_eq!(stored[0]["payload"]["author"]["handle"], "ada");
    assert_eq!(stored[0]["payload"]["body"], "post 103");
    assert_eq!(stored[0]["payload"]["metrics"]["likes"], 5);
    assert!(saved_newest(&pool, feed_id, 103).await);
    state.supervisor.shutdown().await;

    // After a restart the next poll reads back to the newest post it has, and
    // a post it had comes back with new counts.
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    state.supervisor.start_all().await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert!(polled(&x, 2).await);
    assert_eq!(
        x.requests()[1],
        SearchRequest {
            query: "rust lang:en".into(),
            product: Product::Latest,
            max_pages: 5,
            since_id: Some(103),
        }
    );
    assert!(
        eventually(Duration::from_secs(5), || async {
            items(&app, feed_id).await.len() == 4
        })
        .await
    );
    let stored = items(&app, feed_id).await;
    assert_eq!(stored[0]["external_id"], "104");
    assert_eq!(stored[1]["external_id"], "103");
    assert_eq!(stored[1]["payload"]["metrics"]["likes"], 50);
    assert!(saved_newest(&pool, feed_id, 104).await);
    state.supervisor.shutdown().await;

    // A rate limit is reported while the task keeps running.
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    state.supervisor.start_all().await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert!(polled(&x, 3).await);
    assert_eq!(x.requests()[2].since_id, Some(104));
    assert_rate_limited(&state, feed_id, 600).await;
    assert!(state.supervisor.is_running(feed_id));
    assert_eq!(items(&app, feed_id).await.len(), 4);
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn a_post_deleted_on_x_stays_and_says_so(pool: PgPool) {
    // More posts than one request asks about, the newest a repost.
    let mut posts: Vec<Tweet> = (1001..=1120).map(|id| tweet(id, 1, 0)).collect();
    posts.push(Tweet {
        retweeted_tweet: Some(Box::new(tweet(900, 0, 0))),
        ..tweet(1121, 2, 0)
    });
    let x = FakeX::new([Ok(SearchOutcome::Tweets(posts))]);
    // The oldest, and the post that was reposted.
    *x.deleted.lock().unwrap() = HashSet::from(["1001".to_owned(), "900".to_owned()]);
    let deleted = async || -> Vec<String> {
        sqlx::query_scalar(
            "SELECT external_id FROM feed_items WHERE payload->'deleted' = 'true'
             ORDER BY external_id",
        )
        .fetch_all(&pool)
        .await
        .unwrap()
    };

    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let feed_id = create_widget(&app, json!({ "all_words": "rust" })).await;
    let _watching = watch_feeds(&state).await;
    assert!(
        eventually(Duration::from_secs(5), || async {
            deleted().await == ["1001", "1121"]
        })
        .await
    );
    let asked = x.standing_requests.lock().unwrap().clone();
    assert_eq!(asked.iter().map(Vec::len).collect::<Vec<_>>(), [100, 21]);
    assert_eq!(asked[0][0], "900", "a repost goes by the original");
    // The rest of the post is as it was.
    let newest = &items(&app, feed_id).await[0]["payload"];
    assert_eq!(newest["body"], "post 900");
    assert!(newest["repost"].is_object());
    state.supervisor.shutdown().await;

    // One X has after all is marked no longer.
    x.deleted.lock().unwrap().remove("900");
    let (state, _app) = setup(pool.clone(), registry(&x)).await;
    state.supervisor.start_all().await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert!(
        eventually(Duration::from_secs(5), || async {
            deleted().await == ["1001"]
        })
        .await
    );
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn a_post_takes_xs_translation_when_a_later_poll_reads_it_with_one(pool: PgPool) {
    let written = |translation: Option<&str>| {
        let mut tweet = tweet(101, 1, 0);
        tweet.raw_content = "こんにちは".into();
        tweet.translation = translation.map(|text| Translation {
            translation: text.into(),
            source_language: Some("ja".into()),
            destination_language: Some("en".into()),
            ..Translation::default()
        });
        tweet
    };
    let x = FakeX::new([
        Ok(SearchOutcome::Tweets(vec![written(None)])),
        Ok(SearchOutcome::Tweets(vec![written(Some("Hello"))])),
    ]);

    // X has not translated a post seconds old: it is stored as written.
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let feed_id = create_widget(&app, json!({ "all_words": "lang:ja" })).await;
    let _watching = watch_feeds(&state).await;
    assert!(polled(&x, 1).await);
    assert!(is_ok(&state, feed_id).await);
    let stored = items(&app, feed_id).await;
    assert_eq!(stored[0]["payload"]["body"], "こんにちは");
    assert_eq!(stored[0]["payload"].get("translation"), None);
    assert!(saved_newest(&pool, feed_id, 101).await);
    state.supervisor.shutdown().await;

    // A later poll reads it again, with the translation X has made since: the
    // stored post takes it, beside its text.
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    state.supervisor.start_all().await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert!(polled(&x, 2).await);
    assert!(
        eventually(Duration::from_secs(5), || async {
            items(&app, feed_id).await[0]["payload"]
                .get("translation")
                .is_some()
        })
        .await
    );
    let stored = items(&app, feed_id).await;
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0]["payload"]["body"], "こんにちは");
    assert_eq!(
        stored[0]["payload"]["translation"],
        json!({"text": "Hello", "source_language": "ja"})
    );
    assert_eq!(x.requests().len(), 2);
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn translations_x_did_not_send_are_asked_for_once_posts_are_stored(pool: PgPool) {
    let foreign = |id: u64, minute: u32| Tweet {
        raw_content: format!("nomor {id}"),
        untranslated: Some("in".into()),
        ..tweet(id, minute, 0)
    };
    let made = |text: &str| Translation {
        translation: text.into(),
        source_language: Some("in".into()),
        destination_language: Some("en".into()),
        ..Translation::default()
    };
    // Twelve posts to translate and one in English, and X's limit after 11.
    let mut posts: Vec<Tweet> = (101..=112).map(|id| foreign(id, id as u32 - 100)).collect();
    posts.push(tweet(113, 13, 0));
    let x = FakeX::new([Ok(SearchOutcome::Tweets(posts))]);
    *x.translations.lock().unwrap() = (102..=112)
        .map(|id: u64| (id.to_string(), made(&format!("number {id}"))))
        .collect();
    *x.translations_left.lock().unwrap() = 11;
    let link = |id: u64| format!("https://x.com/ada/status/{id}");
    let preview = FeedPost {
        author: FeedUser::new("Ada").handle("ada"),
        published_at: None,
        body: Some("nomor 101".into()),
        translation: Some(FeedTranslation::new("number 101").source_language("in")),
        media: Vec::new(),
        poll: None,
        url: Some(link(101)),
    };

    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let feed_id = create_widget(&app, json!({ "all_words": "lang:in" })).await;
    let _watching = watch_feeds(&state).await;
    assert!(
        eventually(Duration::from_secs(5), || async {
            x.translate_requests.lock().unwrap().len() == 3
        })
        .await
    );
    // Ten at a time from the top of the feed down, until none has its turn.
    let requests = x.translate_requests.lock().unwrap().clone();
    assert_eq!(requests[0].len(), 10);
    assert_eq!((&*requests[0][0], &*requests[0][9]), ("112", "103"));
    assert_eq!(requests[1], ["102", "101"]);
    assert_eq!(requests[2], ["101"]);
    let stored = items(&app, feed_id).await;
    assert_eq!(stored.len(), 13);
    assert_eq!(stored[0]["payload"].get("translation"), None);
    for item in &stored[1..12] {
        let id = item["external_id"].as_str().unwrap();
        assert_eq!(
            item["payload"]["translation"],
            json!({"text": format!("number {id}"), "source_language": "in"})
        );
        assert_eq!(item["payload"].get("untranslated"), None);
    }
    assert_eq!(stored[12]["payload"]["untranslated"], "in");

    // The preview of a stored post is of what is stored, unless its
    // translation is still to be asked for: X is asked then, and what is
    // stored stands in for an answer.
    let plain = |id: u64| format!("/api/v1/posts/x?url={}", link(id).replace(':', "%3A"));
    let path = |id: u64| format!("{}&translate=true", plain(id));
    // Nor is X asked where no translation is wanted.
    let (_, body) = call(&app, "GET", &plain(101), None).await;
    assert_eq!(body["body"], "nomor 101");
    let (_, body) = call(&app, "GET", &path(102), None).await;
    assert_eq!(body["translation"]["text"], "number 102");
    let (_, body) = call(&app, "GET", &path(113), None).await;
    assert_eq!(body["body"], "post 113");
    assert!(x.post_requests.lock().unwrap().is_empty());
    let (status, body) = call(&app, "GET", &path(101), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["body"], "nomor 101");
    assert_eq!(body.get("translation"), None);
    let answer = PostOutcome::Post(Box::new(preview));
    x.posts.lock().unwrap().insert("101".into(), answer);
    let (_, body) = call(&app, "GET", &path(101), None).await;
    assert_eq!(body["translation"]["text"], "number 101");
    assert_eq!(*x.post_requests.lock().unwrap(), ["101", "101"]);
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn no_translation_is_asked_for_where_no_dashboard_shows_any(pool: PgPool) {
    let foreign = Tweet {
        untranslated: Some("in".into()),
        ..tweet(101, 1, 0)
    };
    let x = FakeX::new([Ok(SearchOutcome::Tweets(vec![foreign]))]);
    *x.translations_left.lock().unwrap() = 10;
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let feed_id = create_widget(&app, json!({ "all_words": "a", "interval_seconds": 30 })).await;
    let dashboard = format!("/api/v1/dashboards/{}", dashboard_id(&app).await);
    let set = async |on: bool| {
        let body = json!({ "translate_posts": on });
        let (status, _) = call(&app, "PATCH", &dashboard, Some(body)).await;
        assert_eq!(status, StatusCode::OK);
        overlord::db::feeds::is_translated(&pool, feed_id)
            .await
            .unwrap()
    };
    assert!(set(true).await);
    assert!(!set(false).await);
    let _watching = watch_feeds(&state).await;
    assert!(saved_newest(&pool, feed_id, 101).await);
    // Were any asked for, it would be right after that.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(x.translate_requests.lock().unwrap().is_empty());
    assert_eq!(
        items(&app, feed_id).await[0]["payload"]["untranslated"],
        "in"
    );
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn top_results_are_one_page_each_time(pool: PgPool) {
    let x = FakeX::new([Ok(SearchOutcome::Tweets(vec![tweet(7, 1, 0)]))]);
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    create_widget(
        &app,
        json!({ "all_words": "rust", "sort": "top", "interval_seconds": 30 }),
    )
    .await;
    let _watching = watch_feeds(&state).await;
    assert!(polled(&x, 1).await);
    state.supervisor.shutdown().await;

    let (state, _) = setup(pool.clone(), registry(&x)).await;
    state.supervisor.start_all().await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert!(polled(&x, 2).await);
    let request = SearchRequest {
        query: "rust".into(),
        product: Product::Top,
        max_pages: 1,
        since_id: None,
    };
    assert_eq!(x.requests(), [request.clone(), request]);
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn a_search_that_fails_is_reported_and_retried(pool: PgPool) {
    let x = FakeX::new([Err(anyhow::anyhow!("X_COOKIES is not set"))]);
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let feed_id = create_widget(&app, json!({ "all_words": "rust" })).await;
    let _watching = watch_feeds(&state).await;
    assert!(
        eventually(Duration::from_secs(5), || async {
            state.hub.status(feed_id).state == FeedState::Error
        })
        .await
    );
    assert_eq!(
        state.hub.status(feed_id).message.as_deref(),
        Some("X_COOKIES is not set")
    );
    // The supervisor starts the task again (after about 2 s).
    assert!(polled(&x, 2).await);
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn the_config_is_validated(pool: PgPool) {
    let x = FakeX::new([]);
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let dash = dashboard_id(&app).await;
    for config in [
        json!({}),
        json!({ "all_words": "   " }),
        json!({ "all_words": "rust", "sort": "oldest" }),
        json!({ "all_words": "rust", "interval_seconds": 5 }),
    ] {
        let (status, body) = call(
            &app,
            "POST",
            &format!("/api/v1/dashboards/{dash}/widgets"),
            Some(json!({
                "kind": "feed",
                "layout": { "x": 0, "y": 0, "w": 4, "h": 4 },
                "feed": { "source": "x_search", "config": config }
            })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{config}: {body}");
    }
    assert!(x.requests().is_empty());
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn the_builder_makes_the_search_and_reports_its_length(pool: PgPool) {
    let x = FakeX::new([Ok(SearchOutcome::Tweets(vec![]))]);
    let (state, app) = setup(pool.clone(), registry(&x)).await;

    let check = |config: Value| {
        let app = app.clone();
        async move {
            let (status, body) = call(
                &app,
                "POST",
                "/api/v1/sources/x_search/check",
                Some(json!({ "config": config })),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "{body}");
            body
        }
    };
    let body =
        check(json!({ "all_words": "rust", "from_accounts": "@ada", "media": "images" })).await;
    assert_eq!(body["error"], Value::Null);
    assert_eq!(
        body["budget"],
        json!({ "label": "Query", "text": "rust from:ada filter:images", "used": 27, "limit": 500, "editable": true })
    );
    // Over the limit: refused, and it says by how much.
    let body = check(json!({ "all_words": "x".repeat(480), "none_words": "y".repeat(30) })).await;
    assert!(body["error"].as_str().unwrap().contains("512"), "{body}");
    assert_eq!(body["budget"]["used"], 512);
    // Nothing filled in, and a field that cannot be read.
    let body = check(json!({})).await;
    assert!(body["error"].is_string());
    assert_eq!(body["budget"]["used"], 0);
    let body = check(json!({ "from_accounts": "not/a/handle" })).await;
    assert!(body["error"].is_string());
    assert_eq!(body["budget"], Value::Null);
    assert_eq!(body["config"], Value::Null);

    // Edited as text: the fields are set from it, and the rest of the config kept.
    let (status, body) = call(
        &app,
        "POST",
        "/api/v1/sources/x_search/check",
        Some(json!({
            "config": { "all_words": "old", "interval_seconds": 60 },
            "text": "lang:en rust OR go since_time:1561720321",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["config"]["any_words"], "rust go");
    assert_eq!(body["config"]["language"], "en");
    assert_eq!(body["config"]["all_words"], "since_time:1561720321");
    assert_eq!(body["config"]["interval_seconds"], 60);
    assert_eq!(
        body["budget"]["text"],
        "since_time:1561720321 (rust OR go) lang:en"
    );
    // A term typed again is read once: in the words, and among a field's own terms.
    let (status, body) = call(
        &app,
        "POST",
        "/api/v1/sources/x_search/check",
        Some(json!({
            "config": {},
            "text": "rust Rust #a #a (tokio OR smol OR Tokio) from:ada OR from:Ada OR from:bob",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["config"]["all_words"], "rust");
    assert_eq!(body["config"]["hashtags"], "#a");
    assert_eq!(body["config"]["any_words"], "tokio smol");
    assert_eq!(body["config"]["from_accounts"], "@ada @bob");
    assert_eq!(
        body["budget"]["text"],
        "rust (tokio OR smol) #a (from:ada OR from:bob)"
    );
    // So is one a field holds twice, however the config came.
    let body =
        check(json!({ "any_words": "tokio, Tokio smol", "from_accounts": "@ada ada" })).await;
    assert_eq!(body["budget"]["text"], "(tokio OR smol) from:ada");
    // Text far past any search is refused unread, however it is nested.
    let (status, body) = call(
        &app,
        "POST",
        "/api/v1/sources/x_search/check",
        Some(json!({ "config": {}, "text": "(".repeat(MAX_CHECK_TEXT + 1) })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(
        body["error"].as_str().unwrap().contains("too long"),
        "{body}"
    );
    assert_eq!(body["budget"], Value::Null);
    assert_eq!(body["config"], Value::Null);
    // At the limit it is read: brackets nested too deep to be groups are words.
    let (status, body) = call(
        &app,
        "POST",
        "/api/v1/sources/x_search/check",
        Some(json!({ "config": {}, "text": "(".repeat(MAX_CHECK_TEXT) })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert!(body["error"].is_string(), "{body}");
    assert_eq!(body["config"]["all_words"], "(".repeat(MAX_CHECK_TEXT));

    let (status, _) = call(&app, "POST", "/api/v1/sources/nope/check", Some(json!({}))).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(x.requests().is_empty());

    // Saved, the fields reach X as one search.
    create_widget(
        &app,
        json!({ "all_words": "rust", "from_accounts": "@ada", "media": "images" }),
    )
    .await;
    let _watching = watch_feeds(&state).await;
    assert!(polled(&x, 1).await);
    assert_eq!(x.requests()[0].query, "rust from:ada filter:images");
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn a_search_widgets_feed_says_what_it_finds_posts_by(pool: PgPool) {
    let x = FakeX::new([]);
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let dash = dashboard_id(&app).await;
    let terms = json!(["rust", "state of the art", "#rustlang"]);

    let (status, widget) = call(
        &app,
        "POST",
        &format!("/api/v1/dashboards/{dash}/widgets"),
        Some(json!({
            "kind": "feed",
            "layout": { "x": 0, "y": 0, "w": 4, "h": 4 },
            "feed": { "source": "x_search", "config": {
                "all_words": "rust -spam from:nasa",
                "exact_phrase": "state of the art",
                "hashtags": "rustlang",
            } }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{widget}");
    assert_eq!(widget["feed"]["match_terms"], terms);

    // The dashboard's widgets carry them too: the page is rendered from it.
    let (status, detail) = call(&app, "GET", &format!("/api/v1/dashboards/{dash}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(detail["widgets"][0]["feed"]["match_terms"], terms);

    // They follow the widget's source: a timeline is no search.
    let url = format!("/api/v1/widgets/{}", widget["id"].as_str().unwrap());
    let settings = json!({ "settings": { "highlight_matches": true } });
    let (status, updated) = call(&app, "PATCH", &url, Some(settings)).await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["feed"]["match_terms"], terms);
    let home = json!({ "feed": { "source": "x_home", "config": {} } });
    let (status, updated) = call(&app, "PATCH", &url, Some(home)).await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(updated["feed"]["match_terms"], json!([]));

    assert!(x.requests().is_empty());
    state.supervisor.shutdown().await;
}

async fn create_home_widget(app: &Router, config: Value) -> Result<Uuid, (StatusCode, Value)> {
    let dash = dashboard_id(app).await;
    let (status, widget) = call(
        app,
        "POST",
        &format!("/api/v1/dashboards/{dash}/widgets"),
        Some(json!({
            "kind": "feed",
            "layout": { "x": 0, "y": 0, "w": 4, "h": 4 },
            "feed": { "source": "x_home", "config": config }
        })),
    )
    .await;
    if status != StatusCode::CREATED {
        return Err((status, widget));
    }
    Ok(widget["feed"]["id"].as_str().unwrap().parse().unwrap())
}

async fn home_polled(x: &FakeX, times: usize) -> bool {
    eventually(Duration::from_secs(5), || async {
        x.home_requests().len() >= times
    })
    .await
}

#[sqlx::test]
async fn the_home_timeline_defaults_to_following_and_resumes_from_the_newest(pool: PgPool) {
    let x = FakeX::with_home([
        Ok(SearchOutcome::Tweets(vec![
            tweet(202, 2, 0),
            tweet(201, 1, 0),
        ])),
        Ok(SearchOutcome::Tweets(vec![
            tweet(203, 3, 0),
            tweet(202, 2, 9),
        ])),
        Ok(SearchOutcome::RateLimited {
            retry_after: Some(Duration::from_secs(60)),
        }),
    ]);

    // The first poll reads a backlog of Following, newest first.
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let feed_id = create_home_widget(&app, json!({})).await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert!(home_polled(&x, 1).await);
    assert_eq!(
        x.home_requests()[0],
        HomeRequest {
            timeline: HomeTimeline::Following,
            max_pages: 3,
            since_id: None,
        }
    );
    assert!(
        eventually(Duration::from_secs(5), || async {
            items(&app, feed_id).await.len() == 2
        })
        .await
    );
    assert!(is_ok(&state, feed_id).await);
    // The default is the same feed as Following asked for by name.
    assert_eq!(
        create_home_widget(
            &app,
            json!({ "timeline": "following", "interval_seconds": 0 })
        )
        .await
        .unwrap(),
        feed_id
    );
    assert!(saved_newest(&pool, feed_id, 202).await);
    state.supervisor.shutdown().await;

    // After a restart the next poll reads back to the newest post it has.
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    state.supervisor.start_all().await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert!(home_polled(&x, 2).await);
    assert_eq!(
        x.home_requests()[1],
        HomeRequest {
            timeline: HomeTimeline::Following,
            max_pages: 5,
            since_id: Some(202),
        }
    );
    assert!(
        eventually(Duration::from_secs(5), || async {
            items(&app, feed_id).await.len() == 3
        })
        .await
    );
    let stored = items(&app, feed_id).await;
    assert_eq!(stored[0]["external_id"], "203");
    assert_eq!(stored[1]["payload"]["metrics"]["likes"], 9);
    state.supervisor.shutdown().await;

    // A rate limit is reported while the task keeps running.
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    state.supervisor.start_all().await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert_rate_limited(&state, feed_id, 60).await;
    assert!(state.supervisor.is_running(feed_id));
    assert_eq!(items(&app, feed_id).await.len(), 3);
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn ranked_home_timelines_are_one_page_each_time(pool: PgPool) {
    let x = FakeX::with_home([
        Ok(SearchOutcome::Tweets(vec![tweet(7, 1, 0)])),
        Ok(SearchOutcome::Tweets(vec![tweet(8, 2, 0)])),
    ]);
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let popular = create_home_widget(&app, json!({ "timeline": "popular" }))
        .await
        .unwrap();
    let for_you = create_home_widget(&app, json!({ "timeline": "for_you" }))
        .await
        .unwrap();
    assert_ne!(popular, for_you);
    let _watching = watch_feeds(&state).await;
    assert!(home_polled(&x, 2).await);
    state.supervisor.shutdown().await;

    // Restarted, they read one page again: there is no reading back.
    let (state, _) = setup(pool.clone(), registry(&x)).await;
    state.supervisor.start_all().await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert!(home_polled(&x, 4).await);
    state.supervisor.shutdown().await;
    let mut requests = x.home_requests();
    requests.sort_by_key(|request| format!("{:?}", request.timeline));
    let one_page = |timeline| HomeRequest {
        timeline,
        max_pages: 1,
        since_id: None,
    };
    assert_eq!(
        requests,
        [
            one_page(HomeTimeline::ForYou),
            one_page(HomeTimeline::ForYou),
            one_page(HomeTimeline::Popular),
            one_page(HomeTimeline::Popular),
        ]
    );

    for config in [
        json!({ "timeline": "latest" }),
        json!({ "interval_seconds": 5 }),
    ] {
        let (status, body) = create_home_widget(&app, config.clone()).await.unwrap_err();
        assert_eq!(status, StatusCode::BAD_REQUEST, "{config}: {body}");
    }
}

/// How many seconds from now the feed refreshes next, once it has polled and
/// says so.
async fn next_refresh(state: &AppState, feed_id: Uuid) -> f64 {
    assert!(
        eventually(Duration::from_secs(5), || async {
            let status = state.hub.status(feed_id);
            status.state == FeedState::Ok && status.due_at.is_some_and(|due| due > Utc::now())
        })
        .await
    );
    let due = state.hub.status(feed_id).due_at.unwrap();
    (due - Utc::now()).num_milliseconds() as f64 / 1000.0
}

#[sqlx::test]
async fn feeds_on_auto_are_paced_by_xs_rate_limit(pool: PgPool) {
    let x = FakeX::new([]);
    // X allows 50 searches in 15 minutes, of which a fifth is kept back.
    x.pacer.report(
        Queue::Search,
        Budget {
            limit: 50,
            remaining: 50,
            reset_at: Utc::now() + TimeDelta::seconds(900),
        },
    );
    let (state, app) = setup(pool.clone(), registry(&x)).await;

    // A feed on an interval keeps to it, and takes no share of the budget.
    let fixed = create_widget(&app, json!({ "all_words": "go", "interval_seconds": 60 })).await;
    let _watching = watch_feeds(&state).await;
    let wait = next_refresh(&state, fixed).await;
    assert!((58.0..=60.0).contains(&wait), "{wait}");

    // Auto is the default. One feed spends the 40 requests over the window.
    let first = create_widget(&app, json!({ "all_words": "rust" })).await;
    let _watching_first = watch_feeds(&state).await;
    let wait = next_refresh(&state, first).await;
    assert!((20.5..=22.5).contains(&wait), "{wait}");

    // A second one on the queue halves each one's share.
    let second = create_widget(&app, json!({ "all_words": "zig" })).await;
    let _watching_second = watch_feeds(&state).await;
    let wait = next_refresh(&state, second).await;
    assert!((43.0..=45.0).contains(&wait), "{wait}");

    // Another queue has a budget of its own: X has told none for the home
    // timeline, which is read every 2 minutes until it does.
    let home = create_home_widget(&app, json!({})).await.unwrap();
    let _watching_home = watch_feeds(&state).await;
    let wait = next_refresh(&state, home).await;
    assert!((118.0..=120.0).contains(&wait), "{wait}");
    // Nor for the trends, which are read every 5 minutes until then.
    let trends = create_trends_widget(&app, json!({})).await.unwrap();
    let _watching_trends = watch_feeds(&state).await;
    let wait = next_refresh(&state, trends).await;
    assert!((298.0..=300.0).contains(&wait), "{wait}");

    assert_eq!(x.requests().len(), 3);
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn a_home_timeline_that_fails_is_reported_and_retried(pool: PgPool) {
    let x = FakeX::with_home([Err(anyhow::anyhow!("X_COOKIES is not set"))]);
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let feed_id = create_home_widget(&app, json!({})).await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert!(
        eventually(Duration::from_secs(5), || async {
            state.hub.status(feed_id).state == FeedState::Error
        })
        .await
    );
    assert_eq!(
        state.hub.status(feed_id).message.as_deref(),
        Some("X_COOKIES is not set")
    );
    assert!(home_polled(&x, 2).await);
    state.supervisor.shutdown().await;
}

/// The post `id` with a card for the broadcast `1bRoAdCaSt`, in `state`.
fn broadcasting(id: u64, minute: u32, state: &str) -> Tweet {
    let playing = json!({
        "kind": "broadcast",
        "id": "1bRoAdCaSt",
        "card": {
            "broadcast_title": "Launch",
            "broadcast_state": state,
            "broadcast_media_key": "28_1",
            "broadcaster_username": "ada",
            "broadcaster_display_name": "Ada"
        },
        "info": {"state": state, "start_ms": 1797863400000i64, "total_watching": "7"}
    });
    Tweet {
        playing: Some(serde_json::from_value(playing).unwrap()),
        ..tweet(id, minute, 0)
    }
}

/// The posts and broadcasts the feed's saved state says it still asks about.
async fn watched(pool: &PgPool, feed_id: Uuid) -> Vec<(String, String)> {
    let state: Value = sqlx::query_scalar("SELECT state FROM feeds WHERE id = $1")
        .bind(feed_id)
        .fetch_one(pool)
        .await
        .unwrap();
    let watching = state["watching"].as_array().cloned().unwrap_or_default();
    let named = |watched: &Value| {
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        (text(&watched["post"]), text(&watched["playing"]["id"]))
    };
    watching.iter().map(named).collect()
}

#[sqlx::test]
async fn a_post_stored_with_a_live_broadcast_is_told_when_it_ends(pool: PgPool) {
    let x = FakeX::new([
        Ok(SearchOutcome::Tweets(vec![
            broadcasting(301, 1, "RUNNING"),
            tweet(300, 0, 0),
        ])),
        // Later polls do not read the post again.
        Ok(SearchOutcome::Tweets(vec![tweet(302, 2, 0)])),
        Ok(SearchOutcome::Tweets(vec![tweet(303, 3, 0)])),
    ]);
    let video = |stored: &[Value], id: &str| -> Value {
        let item = stored.iter().find(|item| item["external_id"] == id);
        item.unwrap()["payload"]["quote"]["media"][0].clone()
    };

    // Stored as live, and from then on asked about.
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let feed_id = create_widget(&app, json!({ "all_words": "rust" })).await;
    let _watching = watch_feeds(&state).await;
    assert!(saved_newest(&pool, feed_id, 301).await);
    let stored = items(&app, feed_id).await;
    assert_eq!(
        video(&stored, "301"),
        json!({
            "type": "video", "url": "/api/v1/media/x/28_1", "stream": true, "live": true,
            "views": 7
        })
    );
    assert_eq!(
        watched(&pool, feed_id).await,
        [("301".to_owned(), "1bRoAdCaSt".to_owned())]
    );
    // The poll that read it had X's word already.
    assert!(x.state_requests.lock().unwrap().is_empty());
    state.supervisor.shutdown().await;

    // Still running: asked about, and left as it is.
    *x.states.lock().unwrap() = States {
        broadcasts: HashMap::from([(
            "1bRoAdCaSt".to_owned(),
            serde_json::from_value(json!({"state": "RUNNING", "total_watching": "9"})).unwrap(),
        )]),
        ..States::default()
    };
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    state.supervisor.start_all().await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert!(saved_newest(&pool, feed_id, 302).await);
    assert_eq!(
        *x.state_requests.lock().unwrap(),
        [StatesRequest {
            broadcasts: vec!["1bRoAdCaSt".into()],
            spaces: Vec::new(),
        }]
    );
    assert_eq!(video(&items(&app, feed_id).await, "301")["views"], 7);
    assert_eq!(watched(&pool, feed_id).await.len(), 1);
    state.supervisor.shutdown().await;

    // Ended: the stored post says so, with its length, and is let go.
    *x.states.lock().unwrap() = States {
        broadcasts: HashMap::from([(
            "1bRoAdCaSt".to_owned(),
            serde_json::from_value(json!({
                "state": "ENDED", "available_for_replay": true, "start_ms": 1797863400000i64,
                "end_ms": 1797863460000i64, "total_watched": "12"
            }))
            .unwrap(),
        )]),
        ..States::default()
    };
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    state.supervisor.start_all().await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert!(saved_newest(&pool, feed_id, 303).await);
    assert!(
        eventually(Duration::from_secs(5), || async {
            watched(&pool, feed_id).await.is_empty()
        })
        .await
    );
    let stored = items(&app, feed_id).await;
    assert_eq!(
        video(&stored, "301"),
        json!({
            "type": "video", "url": "/api/v1/media/x/28_1", "duration": 60.0, "stream": true,
            "views": 12
        })
    );
    // Its post is otherwise as it was.
    let post = stored.iter().find(|item| item["external_id"] == "301");
    assert_eq!(post.unwrap()["payload"]["body"], "post 301");
    assert_eq!(stored.len(), 4);
    state.supervisor.shutdown().await;
}

/// The post `id` with a card for the Space `space` and a link to it in its
/// text, read before X had told of the Space: nothing shows for it yet.
fn space_untold(id: u64, minute: u32, space: &str) -> Tweet {
    let playing = json!({ "kind": "space", "id": space, "card": { "id": space } });
    Tweet {
        raw_content: format!("Join us https://t.co/{space}"),
        links: vec![TextLink {
            url: format!("https://x.com/i/spaces/{space}"),
            text: None,
            tcourl: Some(format!("https://t.co/{space}")),
        }],
        playing: Some(serde_json::from_value(playing).unwrap()),
        ..tweet(id, minute, 0)
    }
}

#[sqlx::test]
async fn spaces_x_had_not_told_of_fill_in_from_the_newest_post_down(pool: PgPool) {
    // Twelve posts with a Space each, newest first, none of them told of.
    let space = |n: u64| format!("1sPaCe{n}");
    let posts: Vec<Tweet> = (0..12)
        .rev()
        .map(|n| space_untold(500 + n, n as u32, &space(n)))
        .collect();
    let x = FakeX::new([Ok(SearchOutcome::Tweets(posts))]);
    // Asked later, X tells of all but one.
    let told = |n: u64| {
        let info = json!({
            "state": "Running", "title": format!("Room {n}"), "media_key": format!("28_{n}"),
            "total_live_listeners": n
        });
        (space(n), serde_json::from_value(info).unwrap())
    };
    let host = |n: u64| {
        let host = User {
            username: "host".into(),
            displayname: "Host".into(),
            ..User::default()
        };
        (space(n), host)
    };
    *x.states.lock().unwrap() = States {
        spaces: (0..12).filter(|n| *n != 7).map(told).collect(),
        hosts: (0..12).map(host).collect(),
        ..States::default()
    };

    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let feed_id = create_widget(&app, json!({ "all_words": "rust" })).await;
    let _watching = watch_feeds(&state).await;
    assert!(saved_newest(&pool, feed_id, 511).await);
    let shown = |stored: &[Value]| -> Vec<String> {
        let showing = stored
            .iter()
            .filter(|item| item["payload"]["quote"]["kind"] == "space");
        showing
            .map(|item| item["external_id"].as_str().unwrap().to_owned())
            .collect()
    };
    assert!(
        eventually(Duration::from_secs(5), || async {
            shown(&items(&app, feed_id).await).len() == 11
        })
        .await
    );
    // The last asking comes after the posts of the one before are stored.
    assert!(
        eventually(Duration::from_secs(5), || async {
            x.state_requests.lock().unwrap().len() >= 3
        })
        .await
    );

    // Asked about ten at a time, the newest post's first; the one X did not
    // tell of waits behind those not asked yet, and ends the asking once it
    // is all that is left.
    let asked: Vec<Vec<String>> = x
        .state_requests
        .lock()
        .unwrap()
        .iter()
        .map(|request| {
            assert!(request.broadcasts.is_empty());
            request.spaces.clone()
        })
        .collect();
    let newest_ten: Vec<String> = (2..12).rev().map(space).collect();
    assert_eq!(
        asked,
        [
            newest_ten,
            vec![space(1), space(0), space(7)],
            vec![space(7)]
        ]
    );

    // Each shows as a post read with its Space would: the link has left its text.
    let stored = items(&app, feed_id).await;
    let post = |id: &str| -> &Value {
        let item = stored.iter().find(|item| item["external_id"] == id);
        &item.unwrap()["payload"]
    };
    assert_eq!(post("511")["body"], "Join us");
    assert_eq!(
        post("511")["quote"],
        json!({
            "author": {"name": "Host", "handle": "host"},
            "kind": "space",
            "title": "Room 11",
            "media": [{
                "type": "video", "url": "/api/v1/media/x/28_11", "stream": true, "live": true,
                "views": 11, "audio": true
            }],
            "url": "https://x.com/i/spaces/1sPaCe11"
        })
    );
    // The one X does not tell of keeps its link, and is asked about again.
    assert_eq!(post("507")["quote"], json!(null));
    assert_eq!(
        post("507")["body"][1]["link"],
        "https://x.com/i/spaces/1sPaCe7"
    );
    assert_eq!(watched(&pool, feed_id).await.len(), 12);
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn a_broadcast_plays_from_where_x_says_it_does_now(pool: PgPool) {
    let x = FakeX::new([]);
    *x.streams.lock().unwrap() = HashMap::from([
        (
            "28_1".to_owned(),
            StreamOutcome::Stream("https://prod.video.pscp.tv/a/master.m3u8?type=live".into()),
        ),
        (
            "28_2".to_owned(),
            StreamOutcome::RateLimited {
                retry_after: Some(Duration::from_secs(120)),
            },
        ),
        // Only ever to an `https` address.
        (
            "28_3".to_owned(),
            StreamOutcome::Stream("http://prod.video.pscp.tv/a.m3u8".into()),
        ),
    ]);
    let (state, app) = setup(pool, registry(&x)).await;
    let get = async |path: &str| {
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let header = |name: &str| -> Option<String> {
            Some(response.headers().get(name)?.to_str().unwrap().to_owned())
        };
        (
            response.status(),
            header("location"),
            header("cache-control"),
            header("retry-after"),
        )
    };

    let (status, location, cache, _) = get("/api/v1/media/x/28_1").await;
    assert_eq!(status, StatusCode::FOUND);
    assert_eq!(
        location.as_deref(),
        Some("https://prod.video.pscp.tv/a/master.m3u8?type=live")
    );
    assert_eq!(cache.as_deref(), Some("no-store"));

    // Nothing plays by the key, X's rate limit, an address that is not `https`.
    let (status, location, ..) = get("/api/v1/media/x/28_404").await;
    assert_eq!((status, location), (StatusCode::NOT_FOUND, None));
    let (status, _, _, retry_after) = get("/api/v1/media/x/28_2").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(retry_after.as_deref(), Some("120"));
    let (status, body) = call(&app, "GET", "/api/v1/media/x/28_2", None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["code"], "unavailable");
    let (status, location, ..) = get("/api/v1/media/x/28_3").await;
    assert_eq!((status, location), (StatusCode::NOT_FOUND, None));
    assert_eq!(
        *x.stream_requests.lock().unwrap(),
        ["28_1", "28_404", "28_2", "28_2", "28_3"]
    );

    // A key that is none of X's is not asked about, nor is another resolver's.
    for path in [
        "/api/v1/media/x/abc",
        "/api/v1/media/x/28_1%2F..%2Fsecrets",
        "/api/v1/media/nope/28_1",
        "/api/v1/media/x",
    ] {
        let (status, location, ..) = get(path).await;
        assert_eq!((status, location), (StatusCode::NOT_FOUND, None), "{path}");
    }
    assert_eq!(x.stream_requests.lock().unwrap().len(), 5);
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn a_profile_preview_asks_x_who_an_account_is(pool: PgPool) {
    let x = FakeX::new([]);
    let told = FeedProfile::new(FeedUser::new("Ada Byte").handle("ada_byte"))
        .bio("Counts things.")
        .followers(1_200);
    *x.profiles.lock().unwrap() = HashMap::from([
        (
            "ada_byte".to_owned(),
            ProfileOutcome::Profile(Box::new(told)),
        ),
        (
            "grace".to_owned(),
            ProfileOutcome::RateLimited {
                retry_after: Some(Duration::from_secs(90)),
            },
        ),
    ]);
    let (state, app) = setup(pool, registry(&x)).await;

    let request = Request::get("/api/v1/profiles/x/ada_byte")
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let (_, body) = call(&app, "GET", "/api/v1/profiles/x/ada_byte", None).await;
    assert_eq!(
        body,
        json!({
            "user": {"name": "Ada Byte", "handle": "ada_byte"},
            "bio": "Counts things.",
            "followers": 1_200
        })
    );

    // X's rate limit, and an account X does not show.
    let request = Request::get("/api/v1/profiles/x/grace")
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response.headers()["retry-after"], "90");
    let (_, body) = call(&app, "GET", "/api/v1/profiles/x/grace", None).await;
    assert_eq!(body["error"]["code"], "unavailable");
    let (status, body) = call(&app, "GET", "/api/v1/profiles/x/nobody", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "not_found");
    assert_eq!(
        *x.profile_requests.lock().unwrap(),
        ["ada_byte", "ada_byte", "grace", "grace", "nobody"]
    );

    // X is asked nothing about what can be no handle, or no handle of X's.
    for path in [
        "/api/v1/profiles/x/ada%2F..%2Fsecrets",
        "/api/v1/profiles/x/%40ada",
        "/api/v1/profiles/x/ada%20byte",
        "/api/v1/profiles/x/ada.byte",
        "/api/v1/profiles/x/abcdefghijklmnop",
        "/api/v1/profiles/nope/ada_byte",
        "/api/v1/profiles/x",
    ] {
        let (status, _) = call(&app, "GET", path, None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(x.profile_requests.lock().unwrap().len(), 5);
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn a_parent_post_is_read_from_the_users_feeds_before_x_is_asked(pool: PgPool) {
    // A feed that holds a reply and the post it replies to.
    let mut reply = tweet(101, 1, 0);
    reply.in_reply_to_tweet_id_str = Some("100".into());
    reply.in_reply_to_user = Some(UserRef {
        username: "ada".into(),
        displayname: "Ada".into(),
        ..UserRef::default()
    });
    let x = FakeX::new([Ok(SearchOutcome::Tweets(vec![reply, tweet(100, 0, 7)]))]);
    let asked = FeedPost {
        author: FeedUser::new("Grace").handle("grace"),
        published_at: Some(Utc.with_ymd_and_hms(2026, 12, 1, 9, 0, 0).unwrap()),
        body: Some("Asked for.".into()),
        translation: None,
        media: Vec::new(),
        poll: None,
        url: Some("https://x.com/grace/status/90".into()),
    };
    *x.posts.lock().unwrap() = HashMap::from([
        ("90".to_owned(), PostOutcome::Post(Box::new(asked))),
        (
            "91".to_owned(),
            PostOutcome::RateLimited {
                retry_after: Some(Duration::from_secs(90)),
            },
        ),
    ]);
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let feed_id = create_widget(&app, json!({ "all_words": "rust" })).await;
    let _watching = watch_feeds(&state).await;
    assert!(polled(&x, 1).await);
    assert!(is_ok(&state, feed_id).await);
    let path = |url: &str| format!("/api/v1/posts/x?url={}", url.replace(':', "%3A"));
    let get = async |url: &str| {
        let request = Request::get(path(url)).body(Body::empty()).unwrap();
        app.clone().oneshot(request).await.unwrap()
    };

    // The reply's own link finds it, as it was last read, without its counts.
    let stored = items(&app, feed_id).await;
    let link = stored[0]["payload"]["reply"]["url"].as_str().unwrap();
    assert_eq!(link, "https://x.com/ada/status/100");
    let response = get(link).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let (_, body) = call(&app, "GET", &path(link), None).await;
    assert_eq!(body["author"]["handle"], "ada");
    assert_eq!(body["published_at"], "2026-12-01T12:00:00Z");
    assert_eq!(body["body"], "post 100");
    assert_eq!(body["url"], link);
    assert_eq!(body.get("metrics"), None);
    assert!(x.post_requests.lock().unwrap().is_empty());

    // X is asked for one that no feed holds.
    let (status, body) = call(&app, "GET", &path("https://x.com/grace/status/90"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({
            "author": {"name": "Grace", "handle": "grace"},
            "published_at": "2026-12-01T09:00:00Z",
            "body": "Asked for.",
            "url": "https://x.com/grace/status/90"
        })
    );

    // X's rate limit, and a post X does not show.
    let response = get("https://x.com/grace/status/91").await;
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response.headers()["retry-after"], "90");
    let (status, body) = call(&app, "GET", &path("https://x.com/grace/status/92"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "not_found");
    assert_eq!(*x.post_requests.lock().unwrap(), ["90", "91", "92"]);

    // What another user's feeds hold is theirs: X is asked instead.
    let stranger = Uuid::now_v7();
    sqlx::query("INSERT INTO users (id, username) VALUES ($1, 'someone-else')")
        .bind(stranger)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE feeds SET user_id = $1 WHERE id = $2")
        .bind(stranger)
        .bind(feed_id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(get(link).await.status(), StatusCode::NOT_FOUND);
    assert_eq!(x.post_requests.lock().unwrap().last().unwrap(), "100");

    // X is asked nothing about what is no link of a post of X's.
    let long = format!("https://x.com/{}/status/1", "a".repeat(600));
    for url in [
        "https://example.com/ada/status/100",
        "https://x.com/ada",
        "http://127.0.0.1:8080/api/v1/health",
        "",
        &long,
    ] {
        let (status, _) = call(&app, "GET", &path(url), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{url}");
    }
    let (status, _) = call(&app, "GET", "/api/v1/posts/nope?url=a", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, body) = call(&app, "GET", "/api/v1/posts/x", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "bad_request");
    assert_eq!(x.post_requests.lock().unwrap().len(), 4);
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn a_stock_card_asks_x_what_its_asset_trades_at(pool: PgPool) {
    // A post whose cashtags X knows assets by is stored with the first's card,
    // and with nothing of what it trades at.
    let mut named = tweet(101, 1, 0);
    named.raw_content = "Watching $SPCX and $TSLA".into();
    named.stocks = vec![
        Stock {
            symbol: "SPCX".into(),
            name: Some("SpaceX".into()),
        },
        Stock {
            symbol: "TSLA".into(),
            name: Some("Tesla Inc".into()),
        },
    ];
    let x = FakeX::new([Ok(SearchOutcome::Tweets(vec![named, tweet(100, 0, 0)]))]);
    let quote = StockQuote {
        price: Some(150.35),
        currency: Some("USD".into()),
        change_percent: Some(-0.94),
        points: vec![151.0, 150.5, 150.35],
        logo: Some(FeedImage::new(
            "https://abs.twimg.com/finance/v1/stock/SPCX.png",
        )),
    };
    *x.stocks.lock().unwrap() = HashMap::from([
        ("SPCX".to_owned(), StockOutcome::Quote(quote)),
        (
            "TSLA".to_owned(),
            StockOutcome::RateLimited {
                retry_after: Some(Duration::from_secs(90)),
            },
        ),
        // X told nothing that can be shown.
        (
            "NVDA".to_owned(),
            StockOutcome::Quote(StockQuote::default()),
        ),
    ]);
    let (state, app) = setup(pool, registry(&x)).await;
    let feed_id = create_widget(&app, json!({ "all_words": "$SPCX" })).await;
    let _watching = watch_feeds(&state).await;
    assert!(polled(&x, 1).await);
    assert!(is_ok(&state, feed_id).await);
    let stored = items(&app, feed_id).await;
    assert_eq!(
        stored[0]["payload"]["stock"],
        json!({
            "symbol": "SPCX",
            "name": "SpaceX",
            "url": "https://x.com/search?q=%24SPCX&src=cashtag_click",
            "quotes": "x"
        })
    );
    assert_eq!(stored[1]["payload"].get("stock"), None);
    // Nothing was asked for it.
    assert!(x.stock_requests.lock().unwrap().is_empty());

    // The card asks when it is shown.
    let get = async |path: &str| {
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let header = |name: &str| -> Option<String> {
            Some(response.headers().get(name)?.to_str().unwrap().to_owned())
        };
        (
            response.status(),
            header("cache-control"),
            header("retry-after"),
        )
    };
    let (status, body) = call(&app, "GET", "/api/v1/stocks/x/SPCX", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body,
        json!({
            "price": 150.35,
            "currency": "USD",
            "change_percent": -0.94,
            "points": [151.0, 150.5, 150.35],
            "logo": {"url": "https://abs.twimg.com/finance/v1/stock/SPCX.png"}
        })
    );
    // In any case, and never kept by the browser.
    let (status, cache, _) = get("/api/v1/stocks/x/spcx").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cache.as_deref(), Some("no-store"));

    // X's rate limit, an asset X does not know, nothing to show.
    let (status, _, retry_after) = get("/api/v1/stocks/x/TSLA").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(retry_after.as_deref(), Some("90"));
    let (status, body) = call(&app, "GET", "/api/v1/stocks/x/TSLA", None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["code"], "unavailable");
    let (status, body) = call(&app, "GET", "/api/v1/stocks/x/ZZZZQ", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "not_found");
    let (status, ..) = get("/api/v1/stocks/x/NVDA").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        *x.stock_requests.lock().unwrap(),
        ["SPCX", "SPCX", "TSLA", "TSLA", "ZZZZQ", "NVDA"]
    );

    // What is no symbol is not asked about, nor is another resolver's.
    for path in [
        "/api/v1/stocks/x/SPCX%2F..%2Fsecrets",
        "/api/v1/stocks/x/%24SPCX",
        "/api/v1/stocks/x/ABCDEFGHIJKLM",
        "/api/v1/stocks/x/SP%20CX",
        "/api/v1/stocks/nope/SPCX",
        "/api/v1/stocks/x",
    ] {
        let (status, ..) = get(path).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(x.stock_requests.lock().unwrap().len(), 6);
    state.supervisor.shutdown().await;
}

fn trend(name: &str, rank: u32, posts: &str) -> Trend {
    Trend {
        name: name.into(),
        rank: Some(rank),
        trend_url: Some(TrendUrl {
            url: format!("twitter://search/?query={name}&src=trend_click&vertical=trends"),
        }),
        trend_metadata: Some(TrendMetadata {
            domain_context: Some("Technology · Trending".into()),
            meta_description: Some(posts.into()),
        }),
        ..Trend::default()
    }
}

async fn create_trends_widget(app: &Router, config: Value) -> Result<Uuid, (StatusCode, Value)> {
    let dash = dashboard_id(app).await;
    let (status, widget) = call(
        app,
        "POST",
        &format!("/api/v1/dashboards/{dash}/widgets"),
        Some(json!({
            "kind": "list",
            "layout": { "x": 0, "y": 0, "w": 4, "h": 4 },
            "feed": { "source": "x_trends", "config": config }
        })),
    )
    .await;
    if status != StatusCode::CREATED {
        return Err((status, widget));
    }
    Ok(widget["feed"]["id"].as_str().unwrap().parse().unwrap())
}

async fn list(app: &Router, feed_id: Uuid) -> Value {
    let (status, list) = call(app, "GET", &format!("/api/v1/feeds/{feed_id}/list"), None).await;
    assert_eq!(status, StatusCode::OK);
    list
}

async fn titles(app: &Router, feed_id: Uuid) -> Vec<String> {
    list(app, feed_id).await["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["title"].as_str().unwrap().to_owned())
        .collect()
}

#[sqlx::test]
async fn trends_replace_the_list_and_survive_a_rate_limit(pool: PgPool) {
    let x = FakeX::with_trends([
        Ok(TrendsOutcome::Trends(vec![
            trend("#RustLang", 1, "12K posts"),
            trend("Svelte", 2, "3,100 posts"),
        ])),
        Ok(TrendsOutcome::Trends(vec![
            trend("Svelte", 1, "9K posts"),
            trend("#RustLang", 2, "12K posts"),
        ])),
        Ok(TrendsOutcome::RateLimited {
            retry_after: Some(Duration::from_secs(300)),
        }),
    ]);

    let (state, app) = setup(pool.clone(), registry(&x)).await;
    // Defaults: X's Trending tab.
    let feed_id = create_trends_widget(&app, json!({})).await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert!(
        eventually(Duration::from_secs(5), || async {
            !titles(&app, feed_id).await.is_empty()
        })
        .await
    );
    assert_eq!(
        x.trend_requests(),
        [TrendsRequest {
            category: TrendCategory::Trending,
            place: None,
        }]
    );
    assert!(is_ok(&state, feed_id).await);
    let first = list(&app, feed_id).await;
    assert_eq!(
        first["items"][0],
        json!({
            "id": "trend:#RustLang",
            "title": "1. #RustLang",
            "description": "Technology · Trending · 12K posts",
            "url": "https://x.com/search?q=%23RustLang"
        })
    );
    state.supervisor.shutdown().await;

    // The next poll replaces the list whole, in its new order.
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    state.supervisor.start_all().await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert!(
        eventually(Duration::from_secs(5), || async {
            titles(&app, feed_id).await == ["1. Svelte", "2. #RustLang"]
        })
        .await
    );
    state.supervisor.shutdown().await;

    // A rate limit is reported; the list stays and the task keeps running.
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    state.supervisor.start_all().await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert_rate_limited(&state, feed_id, 300).await;
    assert!(state.supervisor.is_running(feed_id));
    assert_eq!(titles(&app, feed_id).await, ["1. Svelte", "2. #RustLang"]);
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn trends_widgets_share_a_feed_per_category(pool: PgPool) {
    let x = FakeX::with_trends([]);
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let a = create_trends_widget(&app, json!({})).await.unwrap();
    let b = create_trends_widget(
        &app,
        json!({ "category": "trending", "interval_seconds": 0 }),
    )
    .await
    .unwrap();
    let c = create_trends_widget(&app, json!({ "category": "sport" }))
        .await
        .unwrap();
    assert_eq!(a, b);
    assert_ne!(a, c);
    let _watching = watch_feeds(&state).await;
    assert!(
        eventually(Duration::from_secs(5), || async {
            x.trend_requests().len() >= 2
        })
        .await
    );
    let mut categories: Vec<TrendCategory> =
        x.trend_requests().iter().map(|r| r.category).collect();
    categories.sort_by_key(|c| format!("{c:?}"));
    assert_eq!(categories, [TrendCategory::Sport, TrendCategory::Trending]);

    // A place's trends are a feed of their own, ranked in X's order.
    *x.trend_replies.lock().unwrap() = [Ok(TrendsOutcome::Trends(vec![
        Trend {
            name: "#CRYMUN".into(),
            tweet_volume: Some(11_040),
            ..Trend::default()
        },
        Trend {
            name: "Palace".into(),
            ..Trend::default()
        },
    ]))]
    .into();
    let london = create_trends_widget(&app, json!({ "location": "44418" }))
        .await
        .unwrap();
    assert_ne!(london, a);
    let _watching_london = watch_feeds(&state).await;
    assert!(
        eventually(Duration::from_secs(5), || async {
            titles(&app, london).await == ["1. #CRYMUN", "2. Palace"]
        })
        .await
    );
    assert!(x.trend_requests().contains(&TrendsRequest {
        category: TrendCategory::Trending,
        place: Some(44418),
    }));
    assert_eq!(
        list(&app, london).await["items"][0]["description"],
        "11K posts"
    );

    for config in [
        json!({ "category": "weather" }),
        json!({ "interval_seconds": 30 }),
        json!({ "location": "12345" }),
        json!({ "category": "news", "location": "44418" }),
    ] {
        let (status, body) = create_trends_widget(&app, config.clone())
            .await
            .unwrap_err();
        assert_eq!(status, StatusCode::BAD_REQUEST, "{config}: {body}");
    }
    state.supervisor.shutdown().await;
}

#[sqlx::test]
async fn trends_that_fail_are_reported_and_retried(pool: PgPool) {
    let x = FakeX::with_trends([Err(anyhow::anyhow!("X_COOKIES is not set"))]);
    let (state, app) = setup(pool.clone(), registry(&x)).await;
    let feed_id = create_trends_widget(&app, json!({})).await.unwrap();
    let _watching = watch_feeds(&state).await;
    assert!(
        eventually(Duration::from_secs(5), || async {
            state.hub.status(feed_id).state == FeedState::Error
        })
        .await
    );
    assert_eq!(
        state.hub.status(feed_id).message.as_deref(),
        Some("X_COOKIES is not set")
    );
    assert!(
        eventually(Duration::from_secs(5), || async {
            x.trend_requests().len() >= 2
        })
        .await
    );
    state.supervisor.shutdown().await;
}

/// X's trends through twscrape, every category, with the account in
/// `X_COOKIES` (see [`x_live_search`]). Run it by hand:
/// `cargo test --test x x_live_trends -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "asks X: needs X_COOKIES and twscrape"]
async fn x_live_trends() {
    let _ = dotenvy::dotenv();
    let config = overlord::config::Config::from_env().unwrap();
    assert!(config.x_cookies.is_some(), "X_COOKIES is not set");
    let dir = std::env::temp_dir().join("overlord-x-test");
    let api = TwscrapeApi::new(config.x_cookies, config.python_path).with_dir(dir);
    for category in [
        TrendCategory::ForYou,
        TrendCategory::Trending,
        TrendCategory::News,
        TrendCategory::Sport,
        TrendCategory::Entertainment,
    ] {
        let outcome = api
            .trends(&TrendsRequest {
                category,
                place: None,
            })
            .await
            .unwrap();
        let TrendsOutcome::Trends(trends) = outcome else {
            panic!("X is rate limiting the account: {outcome:?}");
        };
        assert!(!trends.is_empty(), "no trends for {category:?}");
        println!("{category:?}: {trends:#?}");
    }
    // London's top trends.
    let outcome = api
        .trends(&TrendsRequest {
            category: TrendCategory::Trending,
            place: Some(44418),
        })
        .await
        .unwrap();
    let TrendsOutcome::Trends(trends) = outcome else {
        panic!("X is rate limiting the account: {outcome:?}");
    };
    assert!(!trends.is_empty(), "no trends for London");
    println!("London: {trends:#?}");
}

/// A real search through twscrape, with the account in `X_COOKIES` and the
/// packages in `OVERLORD_PYTHON_PATH` (both from `.env`). Run it by hand:
/// `cargo test --test x -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "asks X: needs X_COOKIES and twscrape"]
async fn x_live_search() {
    let _ = dotenvy::dotenv();
    let config = overlord::config::Config::from_env().unwrap();
    assert!(config.x_cookies.is_some(), "X_COOKIES is not set");
    let dir = std::env::temp_dir().join("overlord-x-test");
    let api = TwscrapeApi::new(config.x_cookies, config.python_path).with_dir(dir);
    let query = std::env::var("X_LIVE_QUERY").unwrap_or_else(|_| "rustlang".to_owned());

    let request = SearchRequest {
        query,
        product: Product::Latest,
        max_pages: 1,
        since_id: None,
    };
    let outcome = api.search(&request).await.unwrap();
    let SearchOutcome::Tweets(tweets) = outcome else {
        panic!("X is rate limiting the account: {outcome:?}");
    };
    assert!(!tweets.is_empty(), "the search found nothing");
    for tweet in &tweets {
        let item = post::item(tweet).expect("every post has an id and a date");
        println!("{}", serde_json::to_string(&item.payload).unwrap());
    }

    // The newest post is known now, so one page is all a second search reads.
    let newest = tweets
        .iter()
        .filter_map(|tweet| tweet.id.parse::<u64>().ok())
        .max();
    let request = SearchRequest {
        max_pages: 5,
        since_id: newest,
        ..request
    };
    let SearchOutcome::Tweets(again) = api.search(&request).await.unwrap() else {
        panic!("X is rate limiting the account");
    };
    assert!(again.len() <= 40, "read {} posts", again.len());
}

/// The account's home timelines through twscrape, with the account in
/// `X_COOKIES` (see [`x_live_search`]). Run it by hand:
/// `cargo test --test x x_live_home -- --ignored --nocapture`.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "asks X: needs X_COOKIES and twscrape"]
async fn x_live_home() {
    let _ = dotenvy::dotenv();
    let config = overlord::config::Config::from_env().unwrap();
    assert!(config.x_cookies.is_some(), "X_COOKIES is not set");
    let dir = std::env::temp_dir().join("overlord-x-test");
    let api = TwscrapeApi::new(config.x_cookies, config.python_path).with_dir(dir);
    for timeline in [
        HomeTimeline::Following,
        HomeTimeline::Popular,
        HomeTimeline::ForYou,
    ] {
        let request = HomeRequest {
            timeline,
            max_pages: 1,
            since_id: None,
        };
        let outcome = api.home(&request).await.unwrap();
        let SearchOutcome::Tweets(tweets) = outcome else {
            panic!("X is rate limiting the account: {outcome:?}");
        };
        assert!(!tweets.is_empty(), "nothing on {timeline:?}");
        println!("{timeline:?}: {} posts", tweets.len());
        for tweet in &tweets {
            let item = post::item(tweet).expect("every post has an id and a date");
            println!("  {} {}", item.published_at, tweet.url);
        }
    }
}

/// The assets X names in posts' cashtags and what it says one trades at, read
/// through the real twscrape with the account in `X_COOKIES` (see
/// [`x_live_search`]): one search and two requests for prices. Run it by hand:
/// `cargo test --test x x_live_stock -- --ignored --nocapture` (`X_LIVE_QUERY`
/// sets the search, a cashtag X knows an asset by).
#[tokio::test(flavor = "multi_thread")]
#[ignore = "asks X: needs X_COOKIES and twscrape"]
async fn x_live_stock() {
    let _ = dotenvy::dotenv();
    let config = overlord::config::Config::from_env().unwrap();
    assert!(config.x_cookies.is_some(), "X_COOKIES is not set");
    let dir = std::env::temp_dir().join("overlord-x-test");
    let api = TwscrapeApi::new(config.x_cookies, config.python_path).with_dir(dir);
    let query = std::env::var("X_LIVE_QUERY").unwrap_or_else(|_| "$NVDA".to_owned());

    let request = SearchRequest {
        query,
        product: Product::Latest,
        max_pages: 1,
        since_id: None,
    };
    let outcome = api.search(&request).await.unwrap();
    let SearchOutcome::Tweets(tweets) = outcome else {
        panic!("X is rate limiting the account: {outcome:?}");
    };
    // The assets come with the posts: reading them cost no request more.
    let cards: Vec<Value> = tweets
        .iter()
        .filter_map(post::item)
        .filter_map(|item| item.payload.get("stock").cloned())
        .collect();
    println!("{} of {} posts name an asset", cards.len(), tweets.len());
    let card = cards.first().expect("no post of the search names an asset");
    println!("{card}");
    assert_eq!(card["quotes"], stock::RESOLVER);
    let symbol = card["symbol"].as_str().unwrap();

    let outcome = api.stock(symbol).await.unwrap();
    let StockOutcome::Quote(quote) = outcome else {
        panic!("X told no price of {symbol}: {outcome:?}");
    };
    let quote = quote.shown();
    println!(
        "{symbol}: {:?} {:?}, {:?}% over the day, {} prices, logo {:?}",
        quote.price,
        quote.currency,
        quote.change_percent,
        quote.points.len(),
        quote.logo.as_ref().map(|logo| &logo.url),
    );
    assert!(quote.price.is_some_and(|price| price > 0.0));
    assert!(quote.points.len() > 1, "no chart of {symbol}");

    // A symbol X knows no asset by is no error, and locks nothing.
    let outcome = api.stock("ZZZZQ").await.unwrap();
    assert!(matches!(outcome, StockOutcome::Missing), "{outcome:?}");
}

/// Who accounts are, read through the real twscrape with the account in
/// `X_COOKIES` (see [`x_live_search`]): one search and three requests for an
/// account. Run it by hand:
/// `cargo test --test x x_live_profile -- --ignored --nocapture`
/// (`X_LIVE_HANDLE` sets the account).
#[tokio::test(flavor = "multi_thread")]
#[ignore = "asks X: needs X_COOKIES and twscrape"]
async fn x_live_profile() {
    let _ = dotenvy::dotenv();
    let config = overlord::config::Config::from_env().unwrap();
    assert!(config.x_cookies.is_some(), "X_COOKIES is not set");
    let dir = std::env::temp_dir().join("overlord-x-test");
    let api = TwscrapeApi::new(config.x_cookies, config.python_path).with_dir(dir);
    let handle = std::env::var("X_LIVE_HANDLE").unwrap_or_else(|_| "nasa".to_owned());

    let asked = std::time::Instant::now();
    let outcome = api.profile(&handle).await.unwrap();
    let ProfileOutcome::Profile(profile) = outcome else {
        panic!("X told of no {handle}: {outcome:?}");
    };
    println!("asked X, {} ms", asked.elapsed().as_millis());
    println!("{}", serde_json::to_string_pretty(&profile).unwrap());
    assert!(profile.user.handle.is_some() && profile.user.avatar.is_some());
    assert!(profile.joined_at.is_some() && profile.followers.is_some());

    // An account a post read told of costs no request.
    let request = SearchRequest {
        query: "from:github".to_owned(),
        product: Product::Latest,
        max_pages: 1,
        since_id: None,
    };
    let outcome = api.search(&request).await.unwrap();
    assert!(matches!(outcome, SearchOutcome::Tweets(_)), "{outcome:?}");
    let asked = std::time::Instant::now();
    let outcome = api.profile("GitHub").await.unwrap();
    println!("from a post read, {} ms", asked.elapsed().as_millis());
    assert!(matches!(outcome, ProfileOutcome::Profile(_)), "{outcome:?}");

    // A handle nobody has is no error, and locks nothing.
    let outcome = api.profile("zq_nobody_0x9f").await.unwrap();
    assert_eq!(outcome, ProfileOutcome::Missing);
    let outcome = api.profile("rustlang").await.unwrap();
    assert!(matches!(outcome, ProfileOutcome::Profile(_)), "{outcome:?}");
}

/// A post by its id, read through the real twscrape with the account in
/// `X_COOKIES` (see [`x_live_search`]): one request. Run it by hand:
/// `cargo test --test x x_live_post -- --ignored --nocapture`
/// (`X_LIVE_POST` sets the post's id).
#[tokio::test(flavor = "multi_thread")]
#[ignore = "asks X: needs X_COOKIES and twscrape"]
async fn x_live_post() {
    let _ = dotenvy::dotenv();
    let config = overlord::config::Config::from_env().unwrap();
    assert!(config.x_cookies.is_some(), "X_COOKIES is not set");
    let dir = std::env::temp_dir().join("overlord-x-test");
    let api = TwscrapeApi::new(config.x_cookies, config.python_path).with_dir(dir);
    // The first post there is.
    let id = std::env::var("X_LIVE_POST").unwrap_or_else(|_| "20".to_owned());

    let asked = std::time::Instant::now();
    let outcome = api.post(&id, true).await.unwrap();
    println!("asked X, {} ms", asked.elapsed().as_millis());
    let PostOutcome::Post(post) = outcome else {
        panic!("X told of no post {id}: {outcome:?}");
    };
    println!("{}", serde_json::to_string_pretty(&post).unwrap());
    assert!(post.author.handle.is_some() && post.published_at.is_some());

    let asked = std::time::Instant::now();
    assert_eq!(api.post(&id, true).await.unwrap(), PostOutcome::Post(post));
    println!("kept, {} ms", asked.elapsed().as_millis());
}

/// Asks which posts X still has, `X_LIVE_GONE` (the id of a deleted one)
/// among as many as one request takes.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "asks X: needs X_COOKIES and twscrape"]
async fn x_live_standing() {
    let _ = dotenvy::dotenv();
    let config = overlord::config::Config::from_env().unwrap();
    assert!(config.x_cookies.is_some(), "X_COOKIES is not set");
    let dir = std::env::temp_dir().join("overlord-x-test");
    let api = TwscrapeApi::new(config.x_cookies, config.python_path).with_dir(dir);
    let gone = std::env::var("X_LIVE_GONE").unwrap_or_else(|_| "2137536464372310268".to_owned());

    // The first post there is, the deleted one, and ids of no post.
    let mut ids = vec!["20".to_owned(), gone.clone()];
    ids.extend((0..98).map(|n| (1234567890123456789u64 + n).to_string()));
    let asked = std::time::Instant::now();
    let standing = api.standing(&ids).await.unwrap();
    println!("asked X, {} ms", asked.elapsed().as_millis());
    assert_eq!(standing.len(), ids.len());
    assert!(standing["20"]);
    assert!(!standing[&gone]);
}
