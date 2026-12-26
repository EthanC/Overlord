//! REST + WebSocket API, mounted at `/api/v1`.

pub mod dashboards;
pub mod extract;
pub mod feeds;
pub mod health;
pub mod host;
pub mod media;
pub mod posts;
pub mod profiles;
pub mod sources;
pub mod stocks;
pub mod widgets;
mod write;
pub mod ws;

use axum::{
    Router,
    routing::{get, patch, post, put},
};

use crate::{error::AppError, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(health::health))
        .route("/sources", get(sources::list))
        .route("/sources/{id}/check", post(sources::check))
        .route("/dashboards", get(dashboards::list))
        .route(
            "/dashboards/{id}",
            get(dashboards::get).patch(dashboards::update),
        )
        .route("/dashboards/{id}/widgets", post(widgets::create))
        .route("/dashboards/{id}/layout", put(widgets::update_layout))
        .route(
            "/widgets/{id}",
            patch(widgets::update).delete(widgets::delete),
        )
        .route("/feeds/{id}/items", get(feeds::items))
        .route("/feeds/{id}/list", get(feeds::list))
        .route("/media/{resolver}/{key}", get(media::play))
        .route("/posts/{resolver}", get(posts::post))
        .route("/profiles/{resolver}/{handle}", get(profiles::profile))
        .route("/stocks/{resolver}/{symbol}", get(stocks::quote))
        .route("/ws", get(ws::handler))
        .fallback(|| async { AppError::not_found("Endpoint") })
}
