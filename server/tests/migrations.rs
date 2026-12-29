//! Migrations that move data, run against rows as an older schema held them.

mod common;

use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// `0002_one_grid`: every widget keeps its area as the three grid sizes become one grid.
#[sqlx::test(migrations = false)]
async fn one_grid_keeps_each_widgets_area(pool: PgPool) {
    sqlx::raw_sql(include_str!("../migrations/0001_init.sql"))
        .execute(&pool)
        .await
        .unwrap();
    let user = Uuid::now_v7();
    sqlx::query("INSERT INTO users (id, username) VALUES ($1, 'someone')")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();

    // (grid size, layout before, layout after), as x, y, w, h.
    type Layout = (i32, i32, i32, i32);
    let cases: [(&str, Layout, Layout); 12] = [
        // Small: 24 columns become 48, the rows stay.
        ("small", (0, 0, 6, 16), (0, 0, 12, 16)),
        ("small", (6, 0, 4, 6), (12, 0, 8, 6)),
        ("small", (18, 8, 6, 16), (36, 8, 12, 16)),
        ("small", (23, 23, 1, 1), (46, 23, 2, 1)),
        // Medium: 36 columns become 60 and 36 rows 24; edges go to the nearest line.
        ("medium", (0, 0, 6, 36), (0, 0, 10, 24)),
        ("medium", (6, 0, 6, 18), (10, 0, 10, 12)),
        ("medium", (12, 18, 9, 9), (20, 12, 15, 6)),
        // 4 to 8 of 36 rows are 2.67 to 5.33 of 24: 3 to 5.
        ("medium", (27, 4, 9, 4), (45, 3, 15, 2)),
        // Large: 48 columns become 96 and 48 rows 24.
        ("large", (0, 0, 12, 48), (0, 0, 24, 24)),
        ("large", (36, 8, 12, 32), (72, 4, 24, 16)),
        // A span that would vanish (rows 5 to 6 of 48 are both line 3 of 24) keeps a cell,
        // inside the grid.
        ("large", (0, 5, 4, 1), (0, 3, 8, 1)),
        ("large", (47, 47, 1, 1), (94, 23, 2, 1)),
    ];
    let mut dashboards = std::collections::HashMap::new();
    let mut ids = Vec::new();
    for (size, before, _) in cases {
        let dashboard = *dashboards.entry(size).or_insert_with(Uuid::now_v7);
        sqlx::query(
            "INSERT INTO dashboards (id, user_id, name, grid_size) VALUES ($1, $2, $3, $3)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(dashboard)
        .bind(user)
        .bind(size)
        .execute(&pool)
        .await
        .unwrap();
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO widgets (id, dashboard_id, kind, x, y, w, h)
             VALUES ($1, $2, 'clock', $3, $4, $5, $6)",
        )
        .bind(id)
        .bind(dashboard)
        .bind(before.0)
        .bind(before.1)
        .bind(before.2)
        .bind(before.3)
        .execute(&pool)
        .await
        .unwrap();
        ids.push(id);
    }

    sqlx::raw_sql(include_str!("../migrations/0002_one_grid.sql"))
        .execute(&pool)
        .await
        .unwrap();

    for (id, (size, before, after)) in ids.into_iter().zip(cases) {
        let layout: Layout = sqlx::query_as("SELECT x, y, w, h FROM widgets WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(layout, after, "{size} {before:?}");
    }
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns
         WHERE table_name = 'dashboards' AND column_name = 'grid_size'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(columns.is_empty());
}

/// `0005_obsidian_default`: a new dashboard starts on Obsidian, and one there already keeps
/// its theme.
#[sqlx::test(migrations = false)]
async fn obsidian_default_leaves_existing_dashboards(pool: PgPool) {
    for migration in [
        include_str!("../migrations/0001_init.sql"),
        include_str!("../migrations/0002_one_grid.sql"),
        include_str!("../migrations/0003_blur_explicit.sql"),
        include_str!("../migrations/0004_translate_posts.sql"),
    ] {
        sqlx::raw_sql(migration).execute(&pool).await.unwrap();
    }
    let user = Uuid::now_v7();
    sqlx::query("INSERT INTO users (id, username) VALUES ($1, 'someone')")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    let insert = "INSERT INTO dashboards (id, user_id, name) VALUES ($1, $2, 'Main')";
    let theme = "SELECT theme FROM dashboards WHERE id = $1";

    let before = Uuid::now_v7();
    sqlx::query(insert)
        .bind(before)
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();

    sqlx::raw_sql(include_str!("../migrations/0005_obsidian_default.sql"))
        .execute(&pool)
        .await
        .unwrap();

    let after = Uuid::now_v7();
    sqlx::query(insert)
        .bind(after)
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    for (id, expected) in [(before, "system"), (after, "obsidian")] {
        let found: String = sqlx::query_scalar(theme)
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(found, expected);
    }
}

/// `0006_x_original_pictures`: the pictures of stored X posts become the originals, as the
/// X sources now store them; nothing else in a payload changes, nor another source's.
#[sqlx::test(migrations = false)]
async fn stored_x_pictures_become_originals(pool: PgPool) {
    for migration in [
        include_str!("../migrations/0001_init.sql"),
        include_str!("../migrations/0002_one_grid.sql"),
        include_str!("../migrations/0003_blur_explicit.sql"),
        include_str!("../migrations/0004_translate_posts.sql"),
        include_str!("../migrations/0005_obsidian_default.sql"),
    ] {
        sqlx::raw_sql(migration).execute(&pool).await.unwrap();
    }
    let user = Uuid::now_v7();
    sqlx::query("INSERT INTO users (id, username) VALUES ($1, 'someone')")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();

    // A post as the X sources stored it before, and as they store it now.
    let before = json!({
        "author": {
            "name": "Ada Byte", "handle": "adabyte", "url": "https://x.com/adabyte",
            "avatar": "https://pbs.twimg.com/profile_images/42/ada_400x400.jpg"
        },
        "url": "https://x.com/adabyte/status/1",
        "reply": {"to": [
            {"name": "Grace", "avatar": "https://pbs.twimg.com/profile_images/7/grace_400x400.png"},
            {"name": "New", "avatar": "https://abs.twimg.com/sticky/default_profile_images/default_profile_400x400.png"},
            {"name": "Odd", "avatar": "https://pbs.twimg.com/profile_images/9/odd_400x400"}
        ]},
        // An address in the text is the post's own words.
        "body": [
            {"text": "see https://pbs.twimg.com/media/told.jpg"},
            {"text": "this", "link": "https://pbs.twimg.com/media/linked.jpg"},
            {"text": "\"url\": \"https://pbs.twimg.com/media/quoted.jpg\""}
        ],
        "media": [
            {"type": "image", "url": "https://pbs.twimg.com/media/a.jpg", "width": 4096, "height": 2730},
            {"type": "image", "url": "https://pbs.twimg.com/media/b.png"},
            {"type": "image", "url": "https://pbs.twimg.com/media/c?format=jpg&name=small"},
            {"type": "image", "url": "https://pbs.twimg.com/media/d.jpg?name=orig"},
            {"type": "video", "url": "https://video.twimg.com/ext_tw_video/1/pu/vid/1280x720/e.mp4?tag=12",
                "poster": "https://pbs.twimg.com/ext_tw_video_thumb/1/pu/img/e.jpg"},
            {"type": "video", "url": "https://video.twimg.com/amplify_video/2/vid/avc1/720x720/f.mp4",
                "poster": "https://pbs.twimg.com/amplify_video_thumb/2/img/f.jpg"},
            {"type": "video", "url": "https://video.twimg.com/tweet_video/g.mp4", "loop": true,
                "poster": "https://pbs.twimg.com/tweet_video_thumb/g.jpg"},
            {"type": "video", "url": "/api/v1/media/x/28_1", "stream": true,
                "poster": "https://pbs.twimg.com/media/h.jpg?name=orig"}
        ],
        "link_preview": {
            "url": "https://blog.example.com/release",
            "image": {"url": "https://pbs.twimg.com/card_img/1/cover?format=jpg&name=800x419"}
        },
        "quote": {
            "author": {"name": "Lin", "avatar": "https://pbs.twimg.com/profile_images/11/lin_400x400.jpeg"},
            "media": [{"type": "image", "url": "https://pbs.twimg.com/media/i.jpg"}],
            "quote": {
                "author": {"name": "Kay", "avatar": "https://example.com/kay_400x400.jpg"},
                "media": [{"type": "image", "url": "https://example.com/media/j.jpg"}]
            }
        }
    });
    let after = json!({
        "author": {
            "name": "Ada Byte", "handle": "adabyte", "url": "https://x.com/adabyte",
            "avatar": "https://pbs.twimg.com/profile_images/42/ada.jpg"
        },
        "url": "https://x.com/adabyte/status/1",
        "reply": {"to": [
            {"name": "Grace", "avatar": "https://pbs.twimg.com/profile_images/7/grace.png"},
            {"name": "New", "avatar": "https://abs.twimg.com/sticky/default_profile_images/default_profile.png"},
            {"name": "Odd", "avatar": "https://pbs.twimg.com/profile_images/9/odd"}
        ]},
        "body": [
            {"text": "see https://pbs.twimg.com/media/told.jpg"},
            {"text": "this", "link": "https://pbs.twimg.com/media/linked.jpg"},
            {"text": "\"url\": \"https://pbs.twimg.com/media/quoted.jpg\""}
        ],
        "media": [
            {"type": "image", "url": "https://pbs.twimg.com/media/a.jpg?name=orig", "width": 4096, "height": 2730},
            {"type": "image", "url": "https://pbs.twimg.com/media/b.png?name=orig"},
            {"type": "image", "url": "https://pbs.twimg.com/media/c?format=jpg&name=orig"},
            {"type": "image", "url": "https://pbs.twimg.com/media/d.jpg?name=orig"},
            {"type": "video", "url": "https://video.twimg.com/ext_tw_video/1/pu/vid/1280x720/e.mp4?tag=12",
                "poster": "https://pbs.twimg.com/ext_tw_video_thumb/1/pu/img/e.jpg?name=orig"},
            {"type": "video", "url": "https://video.twimg.com/amplify_video/2/vid/avc1/720x720/f.mp4",
                "poster": "https://pbs.twimg.com/amplify_video_thumb/2/img/f.jpg?name=orig"},
            {"type": "video", "url": "https://video.twimg.com/tweet_video/g.mp4", "loop": true,
                "poster": "https://pbs.twimg.com/tweet_video_thumb/g.jpg?name=orig"},
            {"type": "video", "url": "/api/v1/media/x/28_1", "stream": true,
                "poster": "https://pbs.twimg.com/media/h.jpg?name=orig"}
        ],
        "link_preview": {
            "url": "https://blog.example.com/release",
            "image": {"url": "https://pbs.twimg.com/card_img/1/cover?format=jpg&name=orig"}
        },
        "quote": {
            "author": {"name": "Lin", "avatar": "https://pbs.twimg.com/profile_images/11/lin.jpeg"},
            "media": [{"type": "image", "url": "https://pbs.twimg.com/media/i.jpg?name=orig"}],
            "quote": {
                "author": {"name": "Kay", "avatar": "https://example.com/kay_400x400.jpg"},
                "media": [{"type": "image", "url": "https://example.com/media/j.jpg"}]
            }
        }
    });

    let mut stored = Vec::new();
    for (source, payload) in [
        ("x_search", &before),
        ("x_home", &before),
        // Not X's: whatever it holds stays.
        ("demo", &before),
        // Nothing of X's pictures in it.
        (
            "x_search",
            &json!({"author": {"name": "Plain"}, "body": "No pictures."}),
        ),
    ] {
        let feed = Uuid::now_v7();
        sqlx::query("INSERT INTO feeds (id, user_id, source, shared) VALUES ($1, $2, $3, false)")
            .bind(feed)
            .bind(user)
            .bind(source)
            .execute(&pool)
            .await
            .unwrap();
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO feed_items (feed_id, external_id, published_at, payload)
             VALUES ($1, '1', now(), $2) RETURNING id",
        )
        .bind(feed)
        .bind(payload)
        .fetch_one(&pool)
        .await
        .unwrap();
        stored.push(id);
    }

    let migration = include_str!("../migrations/0006_x_original_pictures.sql");
    // Applying it to what it has rewritten changes nothing.
    for _ in 0..2 {
        sqlx::raw_sql(migration).execute(&pool).await.unwrap();
        let plain = json!({"author": {"name": "Plain"}, "body": "No pictures."});
        for (id, expected) in stored.iter().zip([&after, &after, &before, &plain]) {
            let found: Value = sqlx::query_scalar("SELECT payload FROM feed_items WHERE id = $1")
                .bind(id)
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(&found, expected);
        }
    }
}

async fn insert_feed(
    pool: &PgPool,
    user: Uuid,
    source: &'static str,
    config: &Value,
    shared: bool,
    days_old: i32,
) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO feeds (id, user_id, source, config, shared, created_at)
         VALUES ($1, $2, $3, $4, $5, now() - make_interval(days => $6))",
    )
    .bind(id)
    .bind(user)
    .bind(source)
    .bind(config)
    .bind(shared)
    .bind(days_old)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn insert_widget(pool: &PgPool, dashboard: Uuid, feed: Uuid) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO widgets (id, dashboard_id, kind, x, y, w, h, feed_id)
         VALUES ($1, $2, 'feed', 0, 0, 12, 12, $3)",
    )
    .bind(id)
    .bind(dashboard)
    .bind(feed)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn insert_item(pool: &PgPool, feed: Uuid, external_id: &'static str) {
    sqlx::query(
        "INSERT INTO feed_items (feed_id, external_id, published_at, payload)
         VALUES ($1, $2, now(), '{}')",
    )
    .bind(feed)
    .bind(external_id)
    .execute(pool)
    .await
    .unwrap();
}

/// `0007_unique_terms`: a stored search holds each term of its lists once, as normalization
/// now makes it; feeds that become the same search become one feed, with every widget of
/// theirs; nothing else changes, nor another source's config.
#[sqlx::test(migrations = false)]
async fn stored_searches_hold_each_term_once(pool: PgPool) {
    for migration in [
        include_str!("../migrations/0001_init.sql"),
        include_str!("../migrations/0002_one_grid.sql"),
        include_str!("../migrations/0003_blur_explicit.sql"),
        include_str!("../migrations/0004_translate_posts.sql"),
        include_str!("../migrations/0005_obsidian_default.sql"),
        include_str!("../migrations/0006_x_original_pictures.sql"),
    ] {
        sqlx::raw_sql(migration).execute(&pool).await.unwrap();
    }
    let user = Uuid::now_v7();
    sqlx::query("INSERT INTO users (id, username) VALUES ($1, 'someone')")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    let dashboard = Uuid::now_v7();
    sqlx::query("INSERT INTO dashboards (id, user_id, name) VALUES ($1, $2, 'Main')")
        .bind(dashboard)
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();

    // A search as it was stored when a list could hold a term twice: normalized, with
    // `fields` as they were typed.
    let registry = common::registry();
    let stored = |fields: Value| {
        let mut config = registry
            .normalize_config("x_search", &json!({ "exact_phrase": "x" }))
            .unwrap();
        let object = config.as_object_mut().unwrap();
        object.remove("exact_phrase");
        object.extend(fields.as_object().unwrap().clone());
        config
    };

    // The fields of a stored search, and what they are to be (`None`: as they are).
    let searches: [(Value, Option<Value>); 5] = [
        // In any case; a phrase and a group are one term each, and not their words.
        (
            json!({ "all_words": "rust Rust \"big dog\" dog (a OR b) (A OR b) lang:en dog" }),
            Some(json!({ "all_words": "rust \"big dog\" dog (a OR b) lang:en" })),
        ),
        // Alternatives: no `-` or `+`, a prefix or none, commas, curly quotes.
        (
            json!({
                "any_words": "tokio, smol -tokio “async std” \"async std\" +SMOL",
                "hashtags": "#rustlang rustlang #WebDev",
                "from_accounts": "@NASA nasa esa",
                "to_accounts": "nasa @Nasa",
                "mentioning": "@cern @CERN @esa",
            }),
            Some(json!({
                "any_words": "tokio smol \"async std\"",
                "hashtags": "#rustlang #WebDev",
                "from_accounts": "@NASA esa",
                "to_accounts": "nasa",
                "mentioning": "@cern @esa",
            })),
        ),
        // Any white space parts terms, in any script.
        (
            json!({ "all_words": "日本 日本 café\u{a0}café\tx" }),
            Some(json!({ "all_words": "日本 café x" })),
        ),
        // `OR` binds its neighbours, what is no term repeats nothing, and a field that is
        // no list of terms is its own.
        (
            json!({
                "all_words": "a OR b a",
                "any_words": "x OR y OR z",
                "none_words": "spam spam",
                "exact_phrase": "so so",
            }),
            None,
        ),
        // Nothing repeats: as it was written, commas and all.
        (
            json!({ "all_words": "cat AND dog AND bird", "any_words": "one,  two" }),
            None,
        ),
    ];
    let mut feeds = Vec::new();
    for (before, after) in &searches {
        let before = stored(before.clone());
        let after = after.clone().map_or_else(|| before.clone(), stored);
        // What the migration makes of it is what the server does.
        assert_eq!(
            registry.normalize_config("x_search", &before).unwrap(),
            after
        );
        feeds.push((
            insert_feed(&pool, user, "x_search", &before, true, 0).await,
            after,
        ));
    }
    // Another source's config is its own, whatever its keys.
    let other = json!({ "all_words": "a a", "hashtags": "b b" });
    feeds.push((
        insert_feed(&pool, user, "other", &other, true, 0).await,
        other,
    ));
    // A feed of its own stays one, with its search made unique.
    let alone = insert_feed(
        &pool,
        user,
        "x_search",
        &stored(json!({ "all_words": "merge Merge" })),
        false,
        9,
    )
    .await;
    feeds.push((alone, stored(json!({ "all_words": "merge" }))));

    // Three feeds that become one search: the oldest is kept.
    let merged = stored(json!({ "all_words": "merge" }));
    let oldest = insert_feed(
        &pool,
        user,
        "x_search",
        &stored(json!({ "all_words": "merge merge" })),
        true,
        3,
    )
    .await;
    let clean = insert_feed(&pool, user, "x_search", &merged, true, 2).await;
    let newest = insert_feed(
        &pool,
        user,
        "x_search",
        &stored(json!({ "all_words": "merge MERGE merge" })),
        true,
        1,
    )
    .await;
    feeds.push((oldest, merged.clone()));
    let mut widgets = Vec::new();
    for feed in [oldest, clean, newest, alone] {
        widgets.push(insert_widget(&pool, dashboard, feed).await);
    }
    insert_item(&pool, oldest, "a").await;
    insert_item(&pool, clean, "a").await;
    insert_item(&pool, clean, "b").await;
    insert_item(&pool, newest, "c").await;
    sqlx::query("UPDATE feeds SET state = '{\"since_id\": \"1\"}' WHERE id = $1")
        .bind(oldest)
        .execute(&pool)
        .await
        .unwrap();

    let migration = include_str!("../migrations/0007_unique_terms.sql");
    // Applying it to what it has rewritten changes nothing.
    for _ in 0..2 {
        sqlx::raw_sql(migration).execute(&pool).await.unwrap();

        for (id, expected) in &feeds {
            let found: Value = sqlx::query_scalar("SELECT config FROM feeds WHERE id = $1")
                .bind(id)
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(&found, expected);
        }
        let left: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM feeds WHERE id = ANY ($1)")
            .bind(vec![clean, newest])
            .fetch_all(&pool)
            .await
            .unwrap();
        assert!(left.is_empty());
        let shown: Vec<Uuid> =
            sqlx::query_scalar("SELECT feed_id FROM widgets WHERE id = ANY ($1) ORDER BY id")
                .bind(&widgets)
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(shown, [oldest, oldest, oldest, alone]);
        // The feed kept has its own posts and state, and the others' are gone.
        let items: Vec<(Uuid, String)> =
            sqlx::query_as("SELECT feed_id, external_id FROM feed_items ORDER BY id")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(items, [(oldest, "a".to_owned())]);
        let state: Value = sqlx::query_scalar("SELECT state FROM feeds WHERE id = $1")
            .bind(oldest)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(state, json!({ "since_id": "1" }));
    }
}

/// `0008_x_false_stocks`: a stored X post loses the card of a word X took for a cashtag, and
/// keeps that of an asset.
#[sqlx::test(migrations = false)]
async fn false_stock_cards_are_taken_off(pool: PgPool) {
    for migration in [
        include_str!("../migrations/0001_init.sql"),
        include_str!("../migrations/0002_one_grid.sql"),
        include_str!("../migrations/0003_blur_explicit.sql"),
        include_str!("../migrations/0004_translate_posts.sql"),
        include_str!("../migrations/0005_obsidian_default.sql"),
        include_str!("../migrations/0006_x_original_pictures.sql"),
        include_str!("../migrations/0007_unique_terms.sql"),
    ] {
        sqlx::raw_sql(migration).execute(&pool).await.unwrap();
    }
    let user = Uuid::now_v7();
    sqlx::query("INSERT INTO users (id, username) VALUES ($1, 'someone')")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();

    // (source, stock, whether it stays)
    let cases = [
        (
            "x_search",
            json!({"symbol": "UICIDEBOY", "quotes": "x"}),
            false,
        ),
        (
            "x_home",
            json!({"symbol": "UICIDEBOY", "quotes": "x"}),
            false,
        ),
        ("demo", json!({"symbol": "UICIDEBOY"}), true),
        (
            "x_search",
            json!({"symbol": "BITCOIN", "name": "Bitcoin"}),
            true,
        ),
        ("x_search", json!({"symbol": "SPX", "quotes": "x"}), true),
        (
            "x_search",
            json!({"symbol": "BANANA_F", "quotes": "x"}),
            true,
        ),
    ];
    let mut feeds = std::collections::HashMap::new();
    for (index, (source, stock, _)) in cases.iter().enumerate() {
        let feed = *feeds.entry(*source).or_insert_with(Uuid::now_v7);
        sqlx::query(
            "INSERT INTO feeds (id, user_id, source, shared) VALUES ($1, $2, $3, false)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(feed)
        .bind(user)
        .bind(source)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO feed_items (feed_id, external_id, published_at, payload)
             VALUES ($1, $2, now(), $3)",
        )
        .bind(feed)
        .bind(index.to_string())
        .bind(json!({"body": "hello", "stock": stock}))
        .execute(&pool)
        .await
        .unwrap();
    }

    sqlx::raw_sql(include_str!("../migrations/0008_x_false_stocks.sql"))
        .execute(&pool)
        .await
        .unwrap();

    for (index, (_, stock, stays)) in cases.iter().enumerate() {
        let payload: Value =
            sqlx::query_scalar("SELECT payload FROM feed_items WHERE external_id = $1")
                .bind(index.to_string())
                .fetch_one(&pool)
                .await
                .unwrap();
        let expected = match stays {
            true => json!({"body": "hello", "stock": stock}),
            false => json!({"body": "hello"}),
        };
        assert_eq!(payload, expected);
    }
}

/// `0009_x_article_links`: the dead links of stored X Articles lead somewhere.
#[sqlx::test(migrations = false)]
async fn stored_articles_get_links_that_work(pool: PgPool) {
    for migration in [
        include_str!("../migrations/0001_init.sql"),
        include_str!("../migrations/0002_one_grid.sql"),
        include_str!("../migrations/0003_blur_explicit.sql"),
        include_str!("../migrations/0004_translate_posts.sql"),
        include_str!("../migrations/0005_obsidian_default.sql"),
        include_str!("../migrations/0006_x_original_pictures.sql"),
        include_str!("../migrations/0007_unique_terms.sql"),
        include_str!("../migrations/0008_x_false_stocks.sql"),
    ] {
        sqlx::raw_sql(migration).execute(&pool).await.unwrap();
    }
    let user = Uuid::now_v7();
    sqlx::query("INSERT INTO users (id, username) VALUES ($1, 'someone')")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();

    // The id of a post written on 1 December 2026 at 13:00:20 UTC.
    let written = 1_796_130_020_000_i64;
    let id = (written - 1_288_834_974_657) << 22;
    let post = format!("https://x.com/AdaByte/status/{id}");
    let dead = "https://x.com/adabyte/article/21";
    let by_id = "https://x.com/i/article/21";
    let payload = |quote: Value| json!({"url": post, "body": "hello", "quote": quote});
    let article = |url: &str, at: &str| json!({"title": "T", "url": url, "published_at": at});
    let (then, before) = ("2026-12-01T13:00:00Z", "2026-11-20T08:00:00Z");
    let status = "https://x.com/grace/status/5";

    // (source, quote before, quote after)
    let cases = [
        // Published by the post itself.
        ("x_search", article(dead, then), article(&post, then)),
        ("x_home", article(dead, then), article(&post, then)),
        // The author's own article, quoted later.
        ("x_home", article(dead, before), article(by_id, before)),
        // Somebody else's.
        (
            "x_home",
            article("https://x.com/grace/article/21", then),
            article(by_id, then),
        ),
        // Without a date.
        (
            "x_home",
            json!({"title": "T", "url": dead}),
            json!({"title": "T", "url": by_id}),
        ),
        // Quoted by a quoted post, whose own link stays.
        (
            "x_home",
            json!({"url": status, "quote": article(dead, then)}),
            json!({"url": status, "quote": article(by_id, then)}),
        ),
        ("x_home", json!({"url": status}), json!({"url": status})),
        ("demo", article(dead, then), article(dead, then)),
    ];
    let mut feeds = std::collections::HashMap::new();
    for (index, (source, quote, _)) in cases.iter().enumerate() {
        let feed = *feeds.entry(*source).or_insert_with(Uuid::now_v7);
        sqlx::query(
            "INSERT INTO feeds (id, user_id, source, shared) VALUES ($1, $2, $3, false)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(feed)
        .bind(user)
        .bind(source)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO feed_items (feed_id, external_id, published_at, payload)
             VALUES ($1, $2, now(), $3)",
        )
        .bind(feed)
        .bind(index.to_string())
        .bind(payload(quote.clone()))
        .execute(&pool)
        .await
        .unwrap();
    }

    sqlx::raw_sql(include_str!("../migrations/0009_x_article_links.sql"))
        .execute(&pool)
        .await
        .unwrap();

    for (index, (_, _, quote)) in cases.iter().enumerate() {
        let found: Value =
            sqlx::query_scalar("SELECT payload FROM feed_items WHERE external_id = $1")
                .bind(index.to_string())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(found, payload(quote.clone()), "case {index}");
    }
}

/// `0010_github_follows`: a stored GitHub feed gains the switch for follows, as normalizing
/// its config gives it, and keeps its own switches; no other source's config changes.
#[sqlx::test(migrations = false)]
async fn stored_github_feeds_show_follows(pool: PgPool) {
    for migration in [
        include_str!("../migrations/0001_init.sql"),
        include_str!("../migrations/0002_one_grid.sql"),
        include_str!("../migrations/0003_blur_explicit.sql"),
        include_str!("../migrations/0004_translate_posts.sql"),
        include_str!("../migrations/0005_obsidian_default.sql"),
        include_str!("../migrations/0006_x_original_pictures.sql"),
        include_str!("../migrations/0007_unique_terms.sql"),
        include_str!("../migrations/0008_x_false_stocks.sql"),
        include_str!("../migrations/0009_x_article_links.sql"),
    ] {
        sqlx::raw_sql(migration).execute(&pool).await.unwrap();
    }
    let user = Uuid::now_v7();
    sqlx::query("INSERT INTO users (id, username) VALUES ($1, 'someone')")
        .bind(user)
        .execute(&pool)
        .await
        .unwrap();
    let registry = common::registry();
    let before = json!({
        "stars": false, "repositories": true, "releases": true, "repository_activity": false
    });
    let github = insert_feed(&pool, user, "github_activity", &before, true, 1).await;
    let other = insert_feed(&pool, user, "demo", &json!({}), false, 1).await;

    sqlx::raw_sql(include_str!("../migrations/0010_github_follows.sql"))
        .execute(&pool)
        .await
        .unwrap();

    let normalized = registry
        .normalize_config("github_activity", &before)
        .unwrap();
    assert_eq!(normalized["follows"], true);
    for (id, expected) in [(github, normalized), (other, json!({}))] {
        let found: Value = sqlx::query_scalar("SELECT config FROM feeds WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(found, expected);
    }
}
