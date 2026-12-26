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
    /// Whether its translation is wanted, should upstream have to be asked for
    /// it: a dashboard that translates no posts shows none.
    #[serde(default)]
    translate: bool,
}

/// `GET /posts/{resolver}?url=&translate=`: the post at `url` (a `FeedPost`). One of the
/// user's items when they have it stored (and `resolver` takes that as it
/// stands), else as `resolver` finds it. 404
/// when there is no such resolver, `url` is no link of its posts, or upstream
/// shows no post there; 503 (with `Retry-After`, if known) while upstream's
/// rate limit holds. Never cached by the browser: the resolver keeps what it
/// found for a while.
pub async fn post(
    State(state): State<AppState>,
    user: CurrentUser,
    ApiPath(resolver): ApiPath<String>,
    ApiQuery(PostQuery { url, translate }): ApiQuery<PostQuery>,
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
    let stands = stored
        .as_ref()
        .is_some_and(|item| !translate || resolver.stands(&item.payload));
    let stored = stored.and_then(FeedPost::stored);
    if stands && let Some(post) = stored {
        return Ok(told(post));
    }
    let found = resolver.post(&url, translate).await;
    if let Some(post) = stored
        && !matches!(found, Ok(Posted::Post(_)))
    {
        return Ok(told(post));
    }
    match found? {
        Posted::Post(post) => Ok(told(*post)),
        Posted::Nothing => Err(missing()),
        Posted::Busy { retry_after } => Err(AppError::Unavailable {
            message: "The posts' host is rate limiting Overlord".into(),
            retry_after,
        }),
    }
}
