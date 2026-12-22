use axum::{Json, extract::State};
use serde::Deserialize;
use serde_json::Value;
use ts_rs::TS;

use super::extract::{ApiJson, ApiPath};
use crate::{
    auth::CurrentUser,
    error::{AppError, AppResult},
    sources::{ConfigCheck, SourceMeta},
    state::AppState,
};

/// `GET /sources`: every registered source and its configuration schema.
pub async fn list(State(state): State<AppState>) -> Json<Vec<SourceMeta>> {
    Json(state.sources.metas())
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct CheckConfig {
    /// As in a `FeedSpec`: omitted keys get defaults.
    #[serde(default)]
    pub config: Value,
    /// The text of the config's budget, as edited: the config is set from it
    /// first, and the answer carries the result.
    #[serde(default)]
    #[ts(optional)]
    pub text: Option<String>,
}

/// `POST /sources/{id}/check`: whether a configuration would be accepted and
/// what it uses of the source's limit. Stores nothing and asks upstream
/// nothing, so a form can call it as it is filled in.
pub async fn check(
    _user: CurrentUser,
    State(state): State<AppState>,
    ApiPath(id): ApiPath<String>,
    ApiJson(body): ApiJson<CheckConfig>,
) -> AppResult<ApiJson<ConfigCheck>> {
    state
        .sources
        .check_config(&id, &body.config, body.text.as_deref())
        .map(ApiJson)
        .ok_or_else(|| AppError::not_found("Source"))
}
