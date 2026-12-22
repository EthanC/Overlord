use axum::{Json, extract::State};
use serde::Deserialize;
use ts_rs::TS;
use uuid::Uuid;

use super::extract::{ApiPath, ApiQuery};
use crate::{
    auth::CurrentUser,
    db::{self, items::Cursor},
    error::{AppError, AppResult},
    models::FeedItemsPage,
    sources::list::FeedList,
    state::AppState,
};

const DEFAULT_LIMIT: i64 = 50;
const MAX_LIMIT: i64 = 200;

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct FeedItemsQuery {
    /// Return items older than this: `next_cursor` from the previous page, or
    /// `<published_at>_<id>` of any item.
    #[ts(optional)]
    pub cursor: Option<String>,
    /// Page size, 1-200 (default 50).
    #[ts(optional)]
    pub limit: Option<i64>,
}

/// `GET /feeds/{id}/items`: stored items, newest first, keyset-paginated.
pub async fn items(
    State(state): State<AppState>,
    user: CurrentUser,
    ApiPath(id): ApiPath<Uuid>,
    ApiQuery(query): ApiQuery<FeedItemsQuery>,
) -> AppResult<Json<FeedItemsPage>> {
    let cursor = match query.cursor.as_deref() {
        Some(raw) => {
            Some(Cursor::decode(raw).ok_or_else(|| AppError::bad_request("invalid cursor"))?)
        }
        None => None,
    };
    let limit = query.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    db::items::page(&state.db, user.id, id, cursor, limit)
        .await?
        .map(Json)
        .ok_or_else(|| AppError::not_found("Feed"))
}

/// `GET /feeds/{id}/list`: the list a list source last pushed, in its order;
/// empty before the first.
pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
    ApiPath(id): ApiPath<Uuid>,
) -> AppResult<Json<FeedList>> {
    db::lists::get(&state.db, user.id, id)
        .await?
        .map(Json)
        .ok_or_else(|| AppError::not_found("Feed"))
}
