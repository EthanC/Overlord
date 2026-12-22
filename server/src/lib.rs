//! Overlord server library. `main.rs` wires it up; integration tests use
//! [`app`] directly.

pub mod api;
pub mod auth;
pub mod config;
pub mod db;
pub mod error;
pub mod models;
pub mod python;
pub mod realtime;
pub mod sources;
pub mod state;
pub mod web;

use axum::{Router, middleware};
use tower_http::{
    compression::{
        CompressionLayer,
        predicate::{DefaultPredicate, NotForContentType, Predicate},
    },
    trace::TraceLayer,
};

pub use state::AppState;

/// Builds the HTTP application: the API under `/api/v1` and, when configured,
/// the web app (its files, and pages rendered on the server) for every other path.
pub fn app(state: AppState) -> Router {
    let mut router = Router::new().nest("/api/v1", api::router());
    if let (Some(dir), Some(renderer)) = (&state.config.web_dir, &state.renderer) {
        router = router.merge(web::router(dir, renderer.clone()));
    }
    router
        // Pages carry the dashboard's data too, so they need the DNS-rebinding guard as
        // much as the API does.
        .layer(middleware::from_fn_with_state(
            state.clone(),
            api::host::guard,
        ))
        // Video and audio are compressed already, and a compressed response
        // loses `Accept-Ranges`, without which Safari does not play a video.
        .layer(
            CompressionLayer::new().compress_when(
                DefaultPredicate::new()
                    .and(NotForContentType::new("video/"))
                    .and(NotForContentType::new("audio/")),
            ),
        )
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
