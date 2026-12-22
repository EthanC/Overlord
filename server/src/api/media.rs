//! Media a source gives no lasting address (see `sources/resolve.rs`): the
//! browser plays it from this route, which finds where it plays from now.

use axum::{
    extract::State,
    http::{
        HeaderValue, StatusCode,
        header::{CACHE_CONTROL, LOCATION, REFERRER_POLICY},
    },
    response::{IntoResponse, Response},
};

use super::extract::ApiPath;
use crate::{
    auth::CurrentUser,
    error::{AppError, AppResult},
    sources::Resolved,
    state::AppState,
};

/// The longest key the route passes on.
const MAX_KEY: usize = 128;

/// `GET /media/{resolver}/{key}`: redirects to where the media `key` of
/// `resolver` plays from now. 404 when nothing plays by that key, 503 (with
/// `Retry-After`, if known) while upstream's rate limit holds. Never cached:
/// the address changes, and stops working.
pub async fn play(
    State(state): State<AppState>,
    _user: CurrentUser,
    ApiPath((resolver, key)): ApiPath<(String, String)>,
) -> AppResult<Response> {
    let missing = || AppError::not_found("Media");
    let resolver = state.sources.media(&resolver).ok_or_else(missing)?;
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    if key.is_empty() || key.len() > MAX_KEY || !key.chars().all(plain) {
        return Err(missing());
    }
    match resolver.resolve(&key).await? {
        Resolved::At(url) => {
            // Only ever to an `https` address, whatever upstream answered.
            let location = Some(url.as_str())
                .filter(|url| url.starts_with("https://"))
                .and_then(|url| HeaderValue::from_str(url).ok())
                .ok_or_else(missing)?;
            let headers = [
                (LOCATION, location),
                (CACHE_CONTROL, HeaderValue::from_static("no-store")),
                // The page it plays on is nothing its host needs to know.
                (REFERRER_POLICY, HeaderValue::from_static("no-referrer")),
            ];
            Ok((StatusCode::FOUND, headers).into_response())
        }
        Resolved::Nothing => Err(missing()),
        Resolved::Busy { retry_after } => Err(AppError::Unavailable {
            message: "The media's host is rate limiting Overlord".into(),
            retry_after,
        }),
    }
}
