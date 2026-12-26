//! Who the people are that items name (see `sources/profile.rs`): a profile
//! preview asks this route as it opens, and a stored item holds none of it.

use axum::{
    Json,
    extract::State,
    http::{HeaderValue, header::CACHE_CONTROL},
    response::{IntoResponse, Response},
};

use super::extract::ApiPath;
use crate::{
    auth::CurrentUser,
    error::{AppError, AppResult},
    sources::{Profiled, profile_handle},
    state::AppState,
};

/// `GET /profiles/{resolver}/{handle}`: the profile of the account with
/// `handle`, as `resolver` finds it (a `FeedProfile`). 404 when there is no
/// such resolver, `handle` can be none, or upstream shows no such account;
/// 503 (with `Retry-After`, if known) while upstream's rate limit holds.
/// Never cached by the browser: the resolver keeps what it found for a while.
pub async fn profile(
    State(state): State<AppState>,
    _user: CurrentUser,
    ApiPath((resolver, handle)): ApiPath<(String, String)>,
) -> AppResult<Response> {
    let missing = || AppError::not_found("Profile");
    let resolver = state.sources.profiles(&resolver).ok_or_else(missing)?;
    // Before anything is asked upstream: the path is anyone's to type.
    let handle = profile_handle(&handle).ok_or_else(missing)?;
    match resolver.profile(handle).await? {
        Profiled::Profile(profile) => {
            let cache = (CACHE_CONTROL, HeaderValue::from_static("no-store"));
            Ok(([cache], Json(profile)).into_response())
        }
        Profiled::Nothing => Err(missing()),
        Profiled::Busy { retry_after } => Err(AppError::Unavailable {
            message: "The profiles' host is rate limiting Overlord".into(),
            retry_after,
        }),
    }
}
