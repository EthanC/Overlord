use serde_json::Value;
use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use crate::models::Feed;

/// Returns a feed of the user's for `(source, config)`. A `shared` feed is
/// found or created: identical configurations share one feed (and one source
/// task). Otherwise a new feed is created every time.
pub async fn find_or_create(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    source: &str,
    config: &Value,
    shared: bool,
) -> sqlx::Result<Feed> {
    let sql = if shared {
        "INSERT INTO feeds (id, user_id, source, config) VALUES ($1, $2, $3, $4)
         ON CONFLICT (user_id, source, config_hash) WHERE shared
         DO UPDATE SET source = EXCLUDED.source
         RETURNING id, source, config"
    } else {
        "INSERT INTO feeds (id, user_id, source, config, shared) VALUES ($1, $2, $3, $4, false)
         RETURNING id, source, config"
    };
    sqlx::query_as(sql)
        .bind(Uuid::now_v7())
        .bind(user_id)
        .bind(source)
        .bind(config)
        .fetch_one(db)
        .await
}

pub async fn exists(db: &PgPool, id: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM feeds WHERE id = $1)")
        .bind(id)
        .fetch_one(db)
        .await
}

/// Filters `ids` down to the feeds owned by `user_id`.
pub async fn owned_ids(db: &PgPool, user_id: Uuid, ids: &[Uuid]) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("SELECT id FROM feeds WHERE user_id = $1 AND id = ANY($2)")
        .bind(user_id)
        .bind(ids)
        .fetch_all(db)
        .await
}

/// Feeds referenced by at least one widget: the feeds whose sources should run.
pub async fn list_active(db: &PgPool) -> sqlx::Result<Vec<Feed>> {
    sqlx::query_as(
        "SELECT f.id, f.source, f.config FROM feeds f
         WHERE EXISTS (SELECT 1 FROM widgets w WHERE w.feed_id = f.id)",
    )
    .fetch_all(db)
    .await
}

/// Deletes the feed (and its items) if no widget references it any more.
/// Returns whether it was deleted.
pub async fn delete_if_orphaned(db: &mut PgConnection, id: Uuid) -> sqlx::Result<bool> {
    // A feed that looks unused is locked first, in a statement of its own. A
    // transaction giving it a widget meanwhile holds that lock until it
    // commits (`find_or_create`), and only a statement begun after that sees
    // its widget: the delete alone would wait for the lock, still take the
    // feed for unused and delete it, which the widget's foreign key refuses.
    let unused: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM feeds f WHERE f.id = $1
         AND NOT EXISTS (SELECT 1 FROM widgets w WHERE w.feed_id = f.id)
         FOR UPDATE OF f",
    )
    .bind(id)
    .fetch_optional(&mut *db)
    .await?;
    if unused.is_none() {
        return Ok(false);
    }
    let result = sqlx::query(
        "DELETE FROM feeds f WHERE f.id = $1
         AND NOT EXISTS (SELECT 1 FROM widgets w WHERE w.feed_id = f.id)",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Deletes every feed no widget references (e.g. after a dashboard was deleted).
pub async fn delete_orphans(db: &PgPool) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "DELETE FROM feeds f WHERE NOT EXISTS (SELECT 1 FROM widgets w WHERE w.feed_id = f.id)
         RETURNING f.id",
    )
    .fetch_all(db)
    .await
}

/// Whether a dashboard with a widget on the feed translates posts.
pub async fn is_translated(db: &PgPool, id: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM widgets w JOIN dashboards d ON d.id = w.dashboard_id
                        WHERE w.feed_id = $1 AND d.translate_posts)",
    )
    .bind(id)
    .fetch_one(db)
    .await
}

pub async fn load_state(db: &PgPool, id: Uuid) -> sqlx::Result<Value> {
    sqlx::query_scalar("SELECT state FROM feeds WHERE id = $1")
        .bind(id)
        .fetch_one(db)
        .await
}

pub async fn save_state(db: &PgPool, id: Uuid, state: &Value) -> sqlx::Result<()> {
    sqlx::query("UPDATE feeds SET state = $2 WHERE id = $1")
        .bind(id)
        .bind(state)
        .execute(db)
        .await?;
    Ok(())
}
