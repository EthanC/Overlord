use chrono::{DateTime, Utc};
use serde_json::Value;
use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use crate::models::{Feed, GridLayout, Widget};

/// Widget joined with its (optional) feed and scoped to its owner.
macro_rules! select {
    () => {
        "SELECT w.id, w.dashboard_id, w.kind, w.title, w.icon, w.x, w.y, w.w, w.h, w.settings,
        w.created_at, w.updated_at, f.id AS feed_id, f.source AS feed_source, f.config AS feed_config
    FROM widgets w
    JOIN dashboards d ON d.id = w.dashboard_id
    LEFT JOIN feeds f ON f.id = w.feed_id "
    };
}

#[derive(sqlx::FromRow)]
struct WidgetRow {
    id: Uuid,
    dashboard_id: Uuid,
    kind: String,
    title: String,
    icon: String,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    settings: Value,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    feed_id: Option<Uuid>,
    feed_source: Option<String>,
    feed_config: Option<Value>,
}

impl From<WidgetRow> for Widget {
    fn from(r: WidgetRow) -> Self {
        let feed = match (r.feed_id, r.feed_source, r.feed_config) {
            (Some(id), Some(source), Some(config)) => Some(Feed {
                id,
                source,
                config,
                match_terms: Vec::new(),
            }),
            _ => None,
        };
        Widget {
            id: r.id,
            dashboard_id: r.dashboard_id,
            kind: r.kind,
            title: r.title,
            icon: r.icon,
            layout: GridLayout {
                x: r.x,
                y: r.y,
                w: r.w,
                h: r.h,
            },
            settings: r.settings,
            feed,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

pub async fn list_for_dashboard(
    db: &PgPool,
    user_id: Uuid,
    dashboard_id: Uuid,
) -> sqlx::Result<Vec<Widget>> {
    let rows: Vec<WidgetRow> = sqlx::query_as(concat!(
        select!(),
        "WHERE w.dashboard_id = $1 AND d.user_id = $2 ORDER BY w.y, w.x, w.created_at"
    ))
    .bind(dashboard_id)
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn get(db: impl PgExecutor<'_>, user_id: Uuid, id: Uuid) -> sqlx::Result<Option<Widget>> {
    let row: Option<WidgetRow> =
        sqlx::query_as(concat!(select!(), "WHERE w.id = $1 AND d.user_id = $2"))
            .bind(id)
            .bind(user_id)
            .fetch_optional(db)
            .await?;
    Ok(row.map(Into::into))
}

pub struct NewWidget<'a> {
    pub dashboard_id: Uuid,
    pub kind: &'a str,
    pub title: &'a str,
    pub icon: &'a str,
    pub layout: GridLayout,
    pub settings: &'a Value,
    pub feed_id: Option<Uuid>,
}

pub async fn insert(db: impl PgExecutor<'_>, w: NewWidget<'_>) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO widgets (id, dashboard_id, kind, title, icon, x, y, w, h, settings, feed_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(w.dashboard_id)
    .bind(w.kind)
    .bind(w.title)
    .bind(w.icon)
    .bind(w.layout.x)
    .bind(w.layout.y)
    .bind(w.layout.w)
    .bind(w.layout.h)
    .bind(w.settings)
    .bind(w.feed_id)
    .fetch_one(db)
    .await
}

/// Fields of a widget that can change. `None` leaves a field untouched.
#[derive(Default)]
pub struct WidgetChanges<'a> {
    pub title: Option<&'a str>,
    pub icon: Option<&'a str>,
    pub settings: Option<&'a Value>,
    pub layout: Option<GridLayout>,
    /// `Some(None)` detaches the feed.
    pub feed_id: Option<Option<Uuid>>,
}

/// Locks one of the user's widgets for the rest of the transaction. Returns
/// `None` if there is no such widget, else its feed's id if that feed already
/// has `source` and `config`.
pub async fn lock_matching_feed(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    id: Uuid,
    source: &str,
    config: &Value,
) -> sqlx::Result<Option<Option<Uuid>>> {
    sqlx::query_scalar(
        "SELECT CASE WHEN f.source = $3 AND f.config = $4 THEN f.id END
         FROM widgets w
         JOIN dashboards d ON d.id = w.dashboard_id
         LEFT JOIN feeds f ON f.id = w.feed_id
         WHERE w.id = $1 AND d.user_id = $2
         FOR UPDATE OF w",
    )
    .bind(id)
    .bind(user_id)
    .bind(source)
    .bind(config)
    .fetch_optional(db)
    .await
}

/// Updates one of the user's widgets. Returns its dashboard and the feed the
/// widget referenced *before* the update (`None` if the widget does not exist
/// or is not the user's). The row is locked first, so concurrent updates of
/// the same widget each see the feed the previous one left behind.
pub async fn update(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    id: Uuid,
    c: WidgetChanges<'_>,
) -> sqlx::Result<Option<(Uuid, Option<Uuid>)>> {
    sqlx::query_as(
        "WITH old AS (
            SELECT w.id, w.feed_id FROM widgets w
            JOIN dashboards d ON d.id = w.dashboard_id
            WHERE w.id = $1 AND d.user_id = $2
            FOR UPDATE OF w
         )
         UPDATE widgets w SET
            title = COALESCE($3, w.title),
            settings = COALESCE($4, w.settings),
            x = COALESCE($5, w.x), y = COALESCE($6, w.y), w = COALESCE($7, w.w), h = COALESCE($8, w.h),
            feed_id = CASE WHEN $9 THEN $10 ELSE w.feed_id END,
            icon = COALESCE($11, w.icon),
            updated_at = now()
         FROM old
         WHERE w.id = old.id
         RETURNING w.dashboard_id, old.feed_id",
    )
    .bind(id)
    .bind(user_id)
    .bind(c.title)
    .bind(c.settings)
    .bind(c.layout.map(|l| l.x))
    .bind(c.layout.map(|l| l.y))
    .bind(c.layout.map(|l| l.w))
    .bind(c.layout.map(|l| l.h))
    .bind(c.feed_id.is_some())
    .bind(c.feed_id.flatten())
    .bind(c.icon)
    .fetch_optional(db)
    .await
}

/// Deletes a widget, returning the feed it referenced (if any).
pub async fn delete(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<(Uuid, Option<Uuid>)>> {
    sqlx::query_as(
        "DELETE FROM widgets w USING dashboards d
         WHERE w.id = $1 AND d.id = w.dashboard_id AND d.user_id = $2
         RETURNING w.dashboard_id, w.feed_id",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await
}

/// Applies positions for many widgets of one dashboard. Ids that do not belong
/// to the dashboard are ignored. Returns the number of widgets updated.
pub async fn update_layout(
    db: impl PgExecutor<'_>,
    dashboard_id: Uuid,
    items: &[(Uuid, GridLayout)],
) -> sqlx::Result<u64> {
    let ids: Vec<Uuid> = items.iter().map(|(id, _)| *id).collect();
    let xs: Vec<i32> = items.iter().map(|(_, l)| l.x).collect();
    let ys: Vec<i32> = items.iter().map(|(_, l)| l.y).collect();
    let ws: Vec<i32> = items.iter().map(|(_, l)| l.w).collect();
    let hs: Vec<i32> = items.iter().map(|(_, l)| l.h).collect();
    let result = sqlx::query(
        "UPDATE widgets AS w SET x = t.x, y = t.y, w = t.w, h = t.h, updated_at = now()
         FROM UNNEST($2::uuid[], $3::int4[], $4::int4[], $5::int4[], $6::int4[]) AS t(id, x, y, w, h)
         WHERE w.id = t.id AND w.dashboard_id = $1
           AND (w.x, w.y, w.w, w.h) IS DISTINCT FROM (t.x, t.y, t.w, t.h)",
    )
    .bind(dashboard_id)
    .bind(ids)
    .bind(xs)
    .bind(ys)
    .bind(ws)
    .bind(hs)
    .execute(db)
    .await?;
    Ok(result.rows_affected())
}
