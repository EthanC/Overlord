//! Migrations that move data, run against rows as an older schema held them.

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
