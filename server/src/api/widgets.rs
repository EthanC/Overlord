use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

use super::{
    extract::{ApiJson, ApiPath, ClientId},
    write::DashboardWrite,
};
use crate::{
    auth::CurrentUser,
    db::{
        self,
        widgets::{NewWidget, WidgetChanges},
    },
    error::{AppError, AppResult},
    models::{GridLayout, Widget},
    sources::schema::is_valid_id,
    state::AppState,
};

const MAX_TITLE_CHARS: usize = 200;
const MAX_ICON_CHARS: usize = 64;
const MAX_SETTINGS_BYTES: usize = 32 * 1024;
const MAX_LAYOUT_ITEMS: usize = 500;

/// Source + configuration backing a widget.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
pub struct FeedSpec {
    pub source: String,
    /// Validated against the source's config schema; omitted keys get defaults.
    #[serde(default)]
    pub config: Value,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct CreateWidget {
    /// Front-end widget type id, e.g. `feed`.
    pub kind: String,
    #[serde(default)]
    #[ts(optional)]
    pub title: Option<String>,
    /// Icon override; empty or omitted uses the default icon.
    #[serde(default)]
    #[ts(optional)]
    pub icon: Option<String>,
    pub layout: GridLayout,
    #[serde(default)]
    #[ts(optional)]
    pub settings: Option<Value>,
    #[serde(default)]
    #[ts(optional)]
    pub feed: Option<FeedSpec>,
}

/// Partial update; omitted fields are left unchanged.
#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct UpdateWidget {
    #[serde(default)]
    #[ts(optional)]
    pub title: Option<String>,
    /// Icon override; empty resets to the default icon.
    #[serde(default)]
    #[ts(optional)]
    pub icon: Option<String>,
    /// Replaces the settings object.
    #[serde(default)]
    #[ts(optional)]
    pub settings: Option<Value>,
    #[serde(default)]
    #[ts(optional)]
    pub layout: Option<GridLayout>,
    /// A new source configuration, or `null` to detach the feed.
    #[serde(default)]
    #[ts(as = "Option<FeedSpec>", optional = nullable)]
    pub feed: Patch<FeedSpec>,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct LayoutUpdate {
    pub items: Vec<LayoutItem>,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct LayoutItem {
    pub id: Uuid,
    pub layout: GridLayout,
}

/// A field of a partial update that distinguishes "absent" from `null`.
#[derive(Debug, Clone, Default)]
pub enum Patch<T> {
    #[default]
    Absent,
    Null,
    Value(T),
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Patch<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match Option::<T>::deserialize(d)? {
            Some(value) => Self::Value(value),
            None => Self::Null,
        })
    }
}

fn validate_title(title: &str) -> AppResult<&str> {
    let title = title.trim();
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(AppError::bad_request(format!(
            "title must be at most {MAX_TITLE_CHARS} characters"
        )));
    }
    Ok(title)
}

/// Icon names are kebab-case (`[a-z0-9-]`, starting with a letter or digit), or empty.
/// The server does not know the icon set: the web app falls back to the default
/// icon for names it does not recognise.
fn validate_icon(icon: &str) -> AppResult<&str> {
    let valid = icon.is_empty()
        || (icon.len() <= MAX_ICON_CHARS
            && icon.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
            && icon
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'));
    if !valid {
        return Err(AppError::bad_request("invalid icon name"));
    }
    Ok(icon)
}

fn validate_settings(settings: &Value) -> AppResult<()> {
    if !settings.is_object() {
        return Err(AppError::bad_request("settings must be an object"));
    }
    if settings.to_string().len() > MAX_SETTINGS_BYTES {
        return Err(AppError::bad_request("settings are too large"));
    }
    Ok(())
}

/// Checks that `layout` lies inside the dashboard grid.
fn validate_layout(layout: &GridLayout) -> AppResult<()> {
    layout.validate().map_err(AppError::BadRequest)
}

/// Validates a feed spec and returns `(source, normalized config)`.
fn normalize_feed(state: &AppState, spec: &FeedSpec) -> AppResult<(String, Value)> {
    let config = state
        .sources
        .normalize_config(&spec.source, &spec.config)
        .map_err(AppError::BadRequest)?;
    Ok((spec.source.clone(), config))
}

/// `widget` as a client gets it: its feed with what its source says of the
/// config (`Feed::match_terms`).
pub(super) fn described(state: &AppState, mut widget: Widget) -> Widget {
    if let Some(feed) = &mut widget.feed {
        state.sources.describe(feed);
    }
    widget
}

async fn load(state: &AppState, user: CurrentUser, id: Uuid) -> AppResult<Widget> {
    let widget = db::widgets::get(&state.db, user.id, id)
        .await?
        .ok_or_else(|| AppError::not_found("Widget"))?;
    Ok(described(state, widget))
}

/// `POST /dashboards/{id}/widgets`
pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    client: ClientId,
    ApiPath(dashboard_id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<CreateWidget>,
) -> AppResult<(StatusCode, Json<Widget>)> {
    if !is_valid_id(&body.kind) {
        return Err(AppError::bad_request("invalid widget kind"));
    }
    let title = validate_title(body.title.as_deref().unwrap_or_default())?;
    let icon = validate_icon(body.icon.as_deref().unwrap_or_default())?;
    let settings = body
        .settings
        .unwrap_or_else(|| Value::Object(Default::default()));
    validate_settings(&settings)?;
    validate_layout(&body.layout)?;
    let feed_spec = body
        .feed
        .as_ref()
        .map(|f| normalize_feed(&state, f))
        .transpose()?;

    let mut write = DashboardWrite::begin(&state, user, client).await?;
    // The widget's row only names its dashboard: check here that it is the user's.
    db::dashboards::get(write.conn(), user.id, dashboard_id)
        .await?
        .ok_or_else(|| AppError::not_found("Dashboard"))?;
    let feed_id = match &feed_spec {
        Some((source, config)) => Some(write.feed(source, config).await?),
        None => None,
    };
    let id = db::widgets::insert(
        write.conn(),
        NewWidget {
            dashboard_id,
            kind: &body.kind,
            title,
            icon,
            layout: body.layout,
            settings: &settings,
            feed_id,
        },
    )
    .await?;
    write.commit(dashboard_id).await?;
    Ok((StatusCode::CREATED, Json(load(&state, user, id).await?)))
}

/// `PATCH /widgets/{id}`
pub async fn update(
    State(state): State<AppState>,
    user: CurrentUser,
    client: ClientId,
    ApiPath(id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<UpdateWidget>,
) -> AppResult<Json<Widget>> {
    let title = body.title.as_deref().map(validate_title).transpose()?;
    let icon = body.icon.as_deref().map(validate_icon).transpose()?;
    if let Some(settings) = &body.settings {
        validate_settings(settings)?;
    }
    if let Some(layout) = &body.layout {
        validate_layout(layout)?;
    }
    let feed_spec = match &body.feed {
        Patch::Value(spec) => Some(Some(normalize_feed(&state, spec)?)),
        Patch::Null => Some(None),
        Patch::Absent => None,
    };

    let mut write = DashboardWrite::begin(&state, user, client).await?;
    // `Some(None)` detaches the feed.
    let new_feed: Option<Option<Uuid>> = match &feed_spec {
        Some(Some((source, config))) => {
            Some(Some(write.feed_for_widget(id, source, config).await?))
        }
        Some(None) => Some(None),
        None => None,
    };
    // The old feed is read under the row lock taken by the update, not before
    // the transaction: a concurrent switch may have changed it in between.
    let (dashboard_id, old_feed) = db::widgets::update(
        write.conn(),
        user.id,
        id,
        WidgetChanges {
            title,
            icon,
            settings: body.settings.as_ref(),
            layout: body.layout,
            feed_id: new_feed,
        },
    )
    .await?
    .ok_or_else(|| AppError::not_found("Widget"))?;
    if let (Some(new), Some(old)) = (new_feed, old_feed)
        && new != Some(old)
    {
        write.release(old).await?;
    }
    write.commit(dashboard_id).await?;
    Ok(Json(load(&state, user, id).await?))
}

/// `DELETE /widgets/{id}`
pub async fn delete(
    State(state): State<AppState>,
    user: CurrentUser,
    client: ClientId,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<StatusCode> {
    let mut write = DashboardWrite::begin(&state, user, client).await?;
    let (dashboard_id, feed_id) = db::widgets::delete(write.conn(), user.id, id)
        .await?
        .ok_or_else(|| AppError::not_found("Widget"))?;
    if let Some(feed_id) = feed_id {
        write.release(feed_id).await?;
    }
    write.commit(dashboard_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /dashboards/{id}/layout`: saves positions after drag/resize.
pub async fn update_layout(
    State(state): State<AppState>,
    user: CurrentUser,
    client: ClientId,
    ApiPath(dashboard_id): ApiPath<Uuid>,
    ApiJson(body): ApiJson<LayoutUpdate>,
) -> AppResult<StatusCode> {
    if body.items.len() > MAX_LAYOUT_ITEMS {
        return Err(AppError::bad_request("too many layout items"));
    }
    for item in &body.items {
        validate_layout(&item.layout)?;
    }
    let mut write = DashboardWrite::begin(&state, user, client).await?;
    // Checks that the dashboard is the user's, and locks it, since the save
    // updates the row (`touch`): saves of one dashboard take turns.
    db::dashboards::lock(write.conn(), user.id, dashboard_id)
        .await?
        .ok_or_else(|| AppError::not_found("Dashboard"))?;
    let items: Vec<(Uuid, GridLayout)> = body.items.iter().map(|i| (i.id, i.layout)).collect();
    if db::widgets::update_layout(write.conn(), dashboard_id, &items).await? > 0 {
        db::dashboards::touch(write.conn(), dashboard_id).await?;
        write.commit(dashboard_id).await?;
    } else {
        // Every widget was where the client has it: nothing to save or tell.
        write.cancel().await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_names_are_kebab_case_or_empty() {
        for ok in ["", "rocket", "gamepad-2", "3d", &"a".repeat(MAX_ICON_CHARS)] {
            assert!(validate_icon(ok).is_ok(), "{ok:?}");
        }
        let too_long = "a".repeat(MAX_ICON_CHARS + 1);
        for bad in [
            "Rocket",
            "-rocket",
            "rocket_ship",
            "rock et",
            "<svg>",
            &too_long,
        ] {
            assert!(validate_icon(bad).is_err(), "{bad:?}");
        }
    }
}
