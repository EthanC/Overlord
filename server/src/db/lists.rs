//! The current list of each list source's feed (`feed_lists`).

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::sources::list::{FeedList, ListItem};

/// The list of one of the user's feeds; empty, with no `updated_at`, before
/// its source's first push. A stored list that no longer reads as
/// [`ListItem`]s is empty too. `None` if the user has no such feed.
pub async fn get(db: &PgPool, user_id: Uuid, feed_id: Uuid) -> sqlx::Result<Option<FeedList>> {
    // Read from the feed's side: one query also tells whether it is the user's.
    let row: Option<(Option<Value>, Option<DateTime<Utc>>)> = sqlx::query_as(
        "SELECT l.items, l.updated_at FROM feeds f
         LEFT JOIN feed_lists l ON l.feed_id = f.id
         WHERE f.id = $1 AND f.user_id = $2",
    )
    .bind(feed_id)
    .bind(user_id)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|row| match row {
        (Some(items), Some(updated_at)) => FeedList {
            items: serde_json::from_value::<Vec<ListItem>>(items).unwrap_or_default(),
            updated_at: Some(updated_at),
        },
        _ => FeedList::default(),
    }))
}

/// Replaces the feed's list with `items`. Returns when it changed, or `None`
/// when the stored list was the same.
pub async fn set(db: &PgPool, feed_id: Uuid, items: &Value) -> sqlx::Result<Option<DateTime<Utc>>> {
    sqlx::query_scalar(
        "INSERT INTO feed_lists (feed_id, items) VALUES ($1, $2)
         ON CONFLICT (feed_id) DO UPDATE SET items = EXCLUDED.items, updated_at = now()
            WHERE feed_lists.items IS DISTINCT FROM EXCLUDED.items
         RETURNING updated_at",
    )
    .bind(feed_id)
    .bind(items)
    .fetch_optional(db)
    .await
}
