use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::models::{FeedItem, FeedItemsPage, RawJson};

macro_rules! columns {
    () => {
        "id, external_id, published_at, payload"
    };
}

/// An item produced by a source, before it is stored.
#[derive(Debug, Clone)]
pub struct NewItem {
    /// Stable upstream identity, unique within the feed. Emitting an item with
    /// an existing `external_id` updates it in place.
    pub external_id: String,
    pub published_at: DateTime<Utc>,
    pub payload: Value,
}

/// What an [`upsert`] stored.
#[derive(Debug, Default)]
pub struct Upserted {
    /// The rows that were inserted or actually changed, newest first.
    pub items: Vec<FeedItem>,
    /// Whether any of them is new. Only then can the feed have grown.
    pub inserted: bool,
}

#[derive(sqlx::FromRow)]
struct UpsertedRow {
    #[sqlx(flatten)]
    item: FeedItem,
    inserted: bool,
}

/// Inserts new items and updates changed ones. Returns only the rows that were
/// inserted or actually changed, newest first.
pub async fn upsert(db: &PgPool, feed_id: Uuid, items: Vec<NewItem>) -> sqlx::Result<Upserted> {
    // A single INSERT .. ON CONFLICT cannot touch the same row twice, so keep
    // only the last occurrence of each external id.
    let last: Vec<bool> = {
        let mut seen = HashSet::with_capacity(items.len());
        let mut last = vec![false; items.len()];
        for (index, item) in items.iter().enumerate().rev() {
            last[index] = seen.insert(item.external_id.as_str());
        }
        last
    };
    let mut ids = Vec::with_capacity(items.len());
    let mut published = Vec::with_capacity(items.len());
    let mut payloads = Vec::with_capacity(items.len());
    for (item, last) in items.into_iter().zip(last) {
        if last {
            ids.push(item.external_id);
            published.push(item.published_at);
            payloads.push(item.payload);
        }
    }
    if ids.is_empty() {
        return Ok(Upserted::default());
    }

    // `xmax` is 0 in a row this statement inserted, and the statement's
    // transaction in one it updated.
    let rows: Vec<UpsertedRow> = sqlx::query_as(concat!(
        "INSERT INTO feed_items (feed_id, external_id, published_at, payload)
         SELECT $1, t.external_id, t.published_at, t.payload
         FROM UNNEST($2::text[], $3::timestamptz[], $4::jsonb[]) AS t(external_id, published_at, payload)
         ON CONFLICT (feed_id, external_id) DO UPDATE
            SET payload = EXCLUDED.payload, published_at = EXCLUDED.published_at, updated_at = now()
            WHERE feed_items.payload IS DISTINCT FROM EXCLUDED.payload
               OR feed_items.published_at IS DISTINCT FROM EXCLUDED.published_at
         RETURNING ",
        columns!(),
        ", (xmax = 0) AS inserted"
    ))
    .bind(feed_id)
    .bind(ids)
    .bind(published)
    .bind(payloads)
    .fetch_all(db)
    .await?;

    let inserted = rows.iter().any(|row| row.inserted);
    let mut items: Vec<FeedItem> = rows.into_iter().map(|row| row.item).collect();
    items.sort_by(newest_first);
    Ok(Upserted { items, inserted })
}

/// The item of a feed stored under `external_id`, as it would be emitted
/// again.
pub async fn get(db: &PgPool, feed_id: Uuid, external_id: &str) -> sqlx::Result<Option<NewItem>> {
    let row: Option<(DateTime<Utc>, Value)> = sqlx::query_as(
        "SELECT published_at, payload FROM feed_items WHERE feed_id = $1 AND external_id = $2",
    )
    .bind(feed_id)
    .bind(external_id)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|(published_at, payload)| NewItem {
        external_id: external_id.to_owned(),
        published_at,
        payload,
    }))
}

/// Up to `limit` items of a feed, newest first, after its `skip` newest, as they
/// would be emitted again.
pub async fn newest(
    db: &PgPool,
    feed_id: Uuid,
    skip: i64,
    limit: i64,
) -> sqlx::Result<Vec<NewItem>> {
    let rows: Vec<(String, DateTime<Utc>, Value)> = sqlx::query_as(
        "SELECT external_id, published_at, payload FROM feed_items WHERE feed_id = $1
         ORDER BY published_at DESC, id DESC OFFSET $2 LIMIT $3",
    )
    .bind(feed_id)
    .bind(skip)
    .bind(limit)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(external_id, published_at, payload)| NewItem {
            external_id,
            published_at,
            payload,
        })
        .collect())
}

/// An item of any of the user's feeds stored under `external_id`, whose payload
/// says it is at `url`: the one read last, when several feeds hold it.
/// `None` without one.
pub async fn by_url(
    db: &PgPool,
    user_id: Uuid,
    external_id: &str,
    url: &str,
) -> sqlx::Result<Option<NewItem>> {
    let row: Option<(DateTime<Utc>, Value)> = sqlx::query_as(
        "SELECT i.published_at, i.payload
         FROM feeds f JOIN feed_items i ON i.feed_id = f.id
         WHERE f.user_id = $1 AND i.external_id = $2 AND i.payload->>'url' = $3
         ORDER BY i.updated_at DESC
         LIMIT 1",
    )
    .bind(user_id)
    .bind(external_id)
    .bind(url)
    .fetch_optional(db)
    .await?;
    Ok(row.map(|(published_at, payload)| NewItem {
        external_id: external_id.to_owned(),
        published_at,
        payload,
    }))
}

/// The order of a feed: by `published_at`, then `id`, both descending.
fn newest_first(a: &FeedItem, b: &FeedItem) -> std::cmp::Ordering {
    b.published_at.cmp(&a.published_at).then(b.id.cmp(&a.id))
}

/// Keeps only the newest `keep` items of a feed. Returns the deleted ids.
pub async fn prune(db: &PgPool, feed_id: Uuid, keep: i64) -> sqlx::Result<Vec<i64>> {
    sqlx::query_scalar(
        "DELETE FROM feed_items WHERE id IN (
            SELECT id FROM feed_items WHERE feed_id = $1
            ORDER BY published_at DESC, id DESC OFFSET $2)
         RETURNING id",
    )
    .bind(feed_id)
    .bind(keep)
    .fetch_all(db)
    .await
}

/// Keyset cursor: `<published_at as RFC 3339>_<id>` of the last item seen.
/// Clients may build it from any item they hold (see `cursorFor` in
/// `web/src/lib/api/client.ts`), so the format is part of the API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    pub published_at: DateTime<Utc>,
    pub id: i64,
}

impl Cursor {
    pub fn encode(&self) -> String {
        let at = self
            .published_at
            .to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true);
        format!("{at}_{}", self.id)
    }

    pub fn decode(raw: &str) -> Option<Self> {
        let (at, id) = raw.rsplit_once('_')?;
        Some(Self {
            published_at: DateTime::parse_from_rfc3339(at).ok()?.with_timezone(&Utc),
            id: id.parse().ok()?,
        })
    }
}

/// A page's rows, read from the feed's side so that one query also tells
/// whether the feed is the user's: no row means it is not (or does not exist),
/// and a feed without (older) items gives one row of nulls. The rows come in
/// the inner query's order, which nothing promises of a join: [`page`] sorts
/// them (sorting them here too would cost as much again as reading them).
macro_rules! page_query {
    ($older:literal, $limit:literal) => {
        concat!(
            "SELECT i.id, i.external_id, i.published_at, i.payload
             FROM feeds f
             LEFT JOIN LATERAL (
                SELECT ",
            columns!(),
            " FROM feed_items
                WHERE feed_id = f.id",
            $older,
            " ORDER BY published_at DESC, id DESC LIMIT ",
            $limit,
            ") i ON true
             WHERE f.id = $1 AND f.user_id = $2"
        )
    };
}

#[derive(sqlx::FromRow)]
struct PageRow {
    id: Option<i64>,
    external_id: Option<String>,
    published_at: Option<DateTime<Utc>>,
    payload: Option<RawJson>,
}

impl PageRow {
    fn item(self) -> Option<FeedItem> {
        Some(FeedItem {
            id: self.id?,
            external_id: self.external_id?,
            published_at: self.published_at?,
            payload: self.payload?,
        })
    }
}

/// Returns a page of one of the user's feeds: its items, newest first,
/// strictly older than `cursor`. `None` if the user has no such feed.
pub async fn page(
    db: &PgPool,
    user_id: Uuid,
    feed_id: Uuid,
    cursor: Option<Cursor>,
    limit: i64,
) -> sqlx::Result<Option<FeedItemsPage>> {
    let rows: Vec<PageRow> = match cursor {
        Some(c) => {
            sqlx::query_as(page_query!(" AND (published_at, id) < ($3, $4)", "$5"))
                .bind(feed_id)
                .bind(user_id)
                .bind(c.published_at)
                .bind(c.id)
                .bind(limit + 1)
                .fetch_all(db)
                .await?
        }
        None => {
            sqlx::query_as(page_query!("", "$3"))
                .bind(feed_id)
                .bind(user_id)
                .bind(limit + 1)
                .fetch_all(db)
                .await?
        }
    };
    if rows.is_empty() {
        return Ok(None);
    }

    let mut items: Vec<FeedItem> = rows.into_iter().filter_map(PageRow::item).collect();
    items.sort_by(newest_first);
    let has_more = items.len() as i64 > limit;
    items.truncate(limit as usize);
    let next_cursor = if has_more {
        items.last().map(|i| {
            Cursor {
                published_at: i.published_at,
                id: i.id,
            }
            .encode()
        })
    } else {
        None
    };
    Ok(Some(FeedItemsPage { items, next_cursor }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_round_trips() {
        let cursor = Cursor {
            published_at: DateTime::from_timestamp_micros(1_767_268_800_123_456).unwrap(),
            id: 42,
        };
        assert_eq!(cursor.encode(), "2026-01-01T12:00:00.123456Z_42");
        assert_eq!(Cursor::decode(&cursor.encode()), Some(cursor));
        // Clients echo `published_at` exactly as serialized.
        let item_json = serde_json::to_value(cursor.published_at).unwrap();
        let built = format!("{}_42", item_json.as_str().unwrap());
        assert_eq!(Cursor::decode(&built), Some(cursor));
        assert_eq!(Cursor::decode("garbage"), None);
        assert_eq!(Cursor::decode("2026-01-01T12:00:00Z_x"), None);
    }
}
