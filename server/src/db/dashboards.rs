use sqlx::{PgExecutor, PgPool};
use uuid::Uuid;

use crate::models::{Dashboard, DashboardTheme, WidgetMargin, WidgetRadius};

macro_rules! columns {
    () => {
        "id, name, position, locked, widget_margin, widget_radius, animate_arrivals, arrival_ms,
         autoplay_animations, blur_explicit, translate_posts, theme, created_at, updated_at"
    };
}

pub async fn list(db: &PgPool, user_id: Uuid) -> sqlx::Result<Vec<Dashboard>> {
    sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM dashboards WHERE user_id = $1 ORDER BY position, created_at"
    ))
    .bind(user_id)
    .fetch_all(db)
    .await
}

pub async fn get(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<Dashboard>> {
    sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM dashboards WHERE id = $1 AND user_id = $2"
    ))
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await
}

/// Like [`get`], and locks the dashboard `FOR UPDATE` for the rest of the
/// transaction, which goes on to change it ([`touch`] counts): two
/// transactions that only shared the row and then both updated it would wait
/// for each other for ever.
pub async fn lock(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<Dashboard>> {
    sqlx::query_as(concat!(
        "SELECT ",
        columns!(),
        " FROM dashboards WHERE id = $1 AND user_id = $2 FOR UPDATE"
    ))
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await
}

pub async fn create(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    name: &str,
    position: i32,
) -> sqlx::Result<Dashboard> {
    sqlx::query_as(concat!(
        "INSERT INTO dashboards (id, user_id, name, position) VALUES ($1, $2, $3, $4) RETURNING ",
        columns!()
    ))
    .bind(Uuid::now_v7())
    .bind(user_id)
    .bind(name)
    .bind(position)
    .fetch_one(db)
    .await
}

/// Fields of a dashboard update; `None` leaves a field untouched.
#[derive(Debug, Default)]
pub struct DashboardChanges<'a> {
    pub name: Option<&'a str>,
    pub locked: Option<bool>,
    pub widget_margin: Option<WidgetMargin>,
    pub widget_radius: Option<WidgetRadius>,
    pub animate_arrivals: Option<bool>,
    pub arrival_ms: Option<i32>,
    pub autoplay_animations: Option<bool>,
    pub blur_explicit: Option<bool>,
    pub translate_posts: Option<bool>,
    pub theme: Option<DashboardTheme>,
}

/// Updates one of the user's dashboards. Returns `None` if the dashboard does
/// not exist or is not the user's.
pub async fn update(
    db: impl PgExecutor<'_>,
    user_id: Uuid,
    id: Uuid,
    changes: DashboardChanges<'_>,
) -> sqlx::Result<Option<Dashboard>> {
    sqlx::query_as(concat!(
        "UPDATE dashboards SET name = COALESCE($3, name), locked = COALESCE($4, locked),
         widget_margin = COALESCE($5, widget_margin),
         widget_radius = COALESCE($6, widget_radius),
         animate_arrivals = COALESCE($7, animate_arrivals),
         arrival_ms = COALESCE($8, arrival_ms),
         autoplay_animations = COALESCE($9, autoplay_animations),
         theme = COALESCE($10, theme),
         blur_explicit = COALESCE($11, blur_explicit),
         translate_posts = COALESCE($12, translate_posts),
         updated_at = now()
         WHERE id = $1 AND user_id = $2 RETURNING ",
        columns!()
    ))
    .bind(id)
    .bind(user_id)
    .bind(changes.name)
    .bind(changes.locked)
    .bind(changes.widget_margin)
    .bind(changes.widget_radius)
    .bind(changes.animate_arrivals)
    .bind(changes.arrival_ms)
    .bind(changes.autoplay_animations)
    .bind(changes.theme)
    .bind(changes.blur_explicit)
    .bind(changes.translate_posts)
    .fetch_optional(db)
    .await
}

/// Bumps `updated_at`, e.g. after the layout changed.
pub async fn touch(db: impl PgExecutor<'_>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE dashboards SET updated_at = now() WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}
