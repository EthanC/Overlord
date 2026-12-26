//! The posts that items reply to (see `sources/parent.rs`): the preview of a
//! parent post asks this route as it opens, and a stored reply holds none of it.

use axum::{
    Json,
    extract::State,
    http::{HeaderValue, header::CACHE_CONTROL},
    response::{IntoResponse, Response},
};
use serde::Deserialize;

use super::extract::{ApiPath, ApiQuery};
use crate::{
    auth::CurrentUser,
    db,
    error::{AppError, AppResult},
    sources::{FeedPost, MAX_POST_URL, Posted},
    state::AppState,
};

#[derive(Deserialize)]
pub struct PostQuery {
    /// The post's link, as the reply to it gives it (`FeedReply::url`).
    url: String,
}

/// `GET /posts/{resolver}?url=`: the post at `url` (a `FeedPost`). One of the
/// user's items when they have it stored, else as `resolver` finds it. 404
/// when there is no such resolver, `url` is no link of its posts, or upstream
/// shows no post there; 503 (with `Retry-After`, if known) while upstream's
/// rate limit holds. Never cached by the browser: the resolver keeps what it
/// found for a while.
pub async fn post(
    State(state): State<AppState>,
    user: CurrentUser,
    ApiPath(resolver): ApiPath<String>,
    ApiQuery(PostQuery { url }): ApiQuery<PostQuery>,
) -> AppResult<Response> {
    let missing = || AppError::not_found("Post");
    let told = |post: FeedPost| {
        let cache = (CACHE_CONTROL, HeaderValue::from_static("no-store"));
        ([cache], Json(post)).into_response()
    };
    let resolver = state.sources.posts(&resolver).ok_or_else(missing)?;
    // Before anything is asked upstream: the link is anyone's to type.
    let external_id = (url.len() <= MAX_POST_URL)
        .then(|| resolver.external_id(&url))
        .flatten()
        .ok_or_else(missing)?;
    let stored = db::items::by_url(&state.db, user.id, &external_id, &url).await?;
    if let Some(post) = stored.and_then(FeedPost::stored) {
        return Ok(told(post));
    }
    match resolver.post(&url).await? {
        Posted::Post(post) => Ok(told(*post)),
        Posted::Nothing => Err(missing()),
        Posted::Busy { retry_after } => Err(AppError::Unavailable {
            message: "The posts' host is rate limiting Overlord".into(),
            retry_after,
        }),
    }
}
