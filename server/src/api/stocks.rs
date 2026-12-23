//! What the assets of stock cards trade at (see `sources/stock.rs`): a card
//! asks this route when it is shown, and a stored item holds no price.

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
    sources::{Quoted, stock_symbol},
    state::AppState,
};

/// `GET /stocks/{resolver}/{symbol}`: what the asset `symbol` trades at, as
/// `resolver` finds it (a `StockQuote`). 404 when there is no such resolver,
/// `symbol` is no ticker symbol, or upstream knows nothing of it; 503 (with
/// `Retry-After`, if known) while upstream's rate limit holds. Never cached
/// by the browser: the resolver keeps what it found for as long as it holds.
pub async fn quote(
    State(state): State<AppState>,
    _user: CurrentUser,
    ApiPath((resolver, symbol)): ApiPath<(String, String)>,
) -> AppResult<Response> {
    let missing = || AppError::not_found("Stock");
    let resolver = state.sources.stocks(&resolver).ok_or_else(missing)?;
    // Before anything is asked upstream: the path is anyone's to type.
    let symbol = stock_symbol(&symbol).ok_or_else(missing)?;
    match resolver.quote(&symbol).await? {
        Quoted::Quote(quote) => {
            let quote = quote.shown();
            if quote.is_empty() {
                return Err(missing());
            }
            let cache = (CACHE_CONTROL, HeaderValue::from_static("no-store"));
            Ok(([cache], Json(quote)).into_response())
        }
        Quoted::Nothing => Err(missing()),
        Quoted::Busy { retry_after } => Err(AppError::Unavailable {
            message: "The prices' host is rate limiting Overlord".into(),
            retry_after,
        }),
    }
}
