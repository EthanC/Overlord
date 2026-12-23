use axum::{Json, extract::State};
use serde::Deserialize;
use ts_rs::TS;
use uuid::Uuid;

use super::{
    extract::{ApiJson, ApiPath, ClientId},
    widgets::described,
    write::DashboardWrite,
};
use crate::{
    auth::CurrentUser,
    db,
    db::dashboards::DashboardChanges,
    error::{AppError, AppResult},
    models::{
        ARRIVAL_MS_MAX, ARRIVAL_MS_MIN, Dashboard, DashboardDetail, DashboardTheme, WidgetMargin,
        WidgetRadius,
    },
    state::AppState,
};

const MAX_NAME_CHARS: usize = 100;

/// Partial update; omitted fields are left unchanged.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct UpdateDashboard {
    /// Trimmed; must not be empty.
    #[serde(default)]
    #[ts(optional)]
    pub name: Option<String>,
    /// Locks or unlocks the layout.
    #[serde(default)]
    #[ts(optional)]
    pub locked: Option<bool>,
    /// Gap around each widget.
    #[serde(default)]
    #[ts(optional)]
    pub widget_margin: Option<WidgetMargin>,
    /// Corner rounding of each widget.
    #[serde(default)]
    #[ts(optional)]
    pub widget_radius: Option<WidgetRadius>,
    /// Whether feed widgets slide new items in.
    #[serde(default)]
    #[ts(optional)]
    pub animate_arrivals: Option<bool>,
    /// Length of the slide-in, in ms (100 to 2000).
    #[serde(default)]
    #[ts(optional)]
    pub arrival_ms: Option<i32>,
    /// Whether animated images in feed galleries play on their own.
    #[serde(default)]
    #[ts(optional)]
    pub autoplay_animations: Option<bool>,
    /// Whether explicit media shows blurred until it is clicked.
    #[serde(default)]
    #[ts(optional)]
    pub blur_explicit: Option<bool>,
    /// Whether a post that came with a translation shows it at first.
    #[serde(default)]
    #[ts(optional)]
    pub translate_posts: Option<bool>,
    /// Colour theme.
    #[serde(default)]
    #[ts(optional)]
    pub theme: Option<DashboardTheme>,
}

fn validate_name(name: &str) -> AppResult<&str> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::bad_request("name must not be empty"));
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(AppError::bad_request(format!(
            "name must be at most {MAX_NAME_CHARS} characters"
        )));
    }
    Ok(name)
}

fn validate_arrival_ms(ms: i32) -> AppResult<i32> {
    if !(ARRIVAL_MS_MIN..=ARRIVAL_MS_MAX).contains(&ms) {
        return Err(AppError::bad_request(format!(
            "arrival_ms must be between {ARRIVAL_MS_MIN} and {ARRIVAL_MS_MAX}"
        )));
    }
    Ok(ms)
}

/// `GET /dashboards`
pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
) -> AppResult<Json<Vec<Dashboard>>> {
    Ok(Json(db::dashboards::list(&state.db, user.id).await?))
}

/// `GET /dashboards/{id}`: the dashboard with its widgets.
pub async fn get(
    State(state): State<AppState>,
    user: CurrentUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<Json<DashboardDetail>> {
    let dashboard = db::dashboards::get(&state.db, user.id, id)
        .await?
        .ok_or_else(|| AppError::not_found("Dashboard"))?;
    let widgets = db::widgets::list_for_dashboard(&state.db, user.id, id)
        .await?
        .into_iter()
        .map(|widget| described(&state, widget))
        .collect();
    Ok(Json(DashboardDetail { dashboard, widgets }))
}

/// `PATCH /dashboards/{id}`
pub async fn update(
    State(state): State<AppState>,
    user: CurrentUser,
    client: ClientId,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<UpdateDashboard>,
) -> AppResult<Json<Dashboard>> {
    let changes = DashboardChanges {
        name: body.name.as_deref().map(validate_name).transpose()?,
        locked: body.locked,
        widget_margin: body.widget_margin,
        widget_radius: body.widget_radius,
        animate_arrivals: body.animate_arrivals,
        arrival_ms: body.arrival_ms.map(validate_arrival_ms).transpose()?,
        autoplay_animations: body.autoplay_animations,
        blur_explicit: body.blur_explicit,
        translate_posts: body.translate_posts,
        theme: body.theme,
    };

    let mut write = DashboardWrite::begin(&state, user, client).await?;
    let dashboard = db::dashboards::update(write.conn(), user.id, id, changes)
        .await?
        .ok_or_else(|| AppError::not_found("Dashboard"))?;
    write.commit(id).await?;
    Ok(Json(dashboard))
}
