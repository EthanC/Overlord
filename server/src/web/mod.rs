//! Serves the web app: SvelteKit's `adapter-node` build.
//!
//! Files in its `client/` folder (scripts, styles, `web/static`) are served from disk:
//! hashed assets under `/_app/immutable` are cached forever, everything else is
//! revalidated. The build compresses each of them once, as well as can be (`app.js.br` and
//! `app.js.gz` beside `app.js`): a browser that accepts one gets that file as it is, which
//! is smaller than what the compression layer makes of the file on every request. Every
//! other request is a page, rendered by the [`Renderer`].

pub mod renderer;

use std::path::Path;

use axum::{
    Router,
    extract::Request,
    handler::HandlerWithoutStateExt,
    http::{HeaderValue, header},
};
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer};

pub use renderer::Renderer;

use crate::state::AppState;

/// Serves a file's `.br` or `.gz` neighbour, if it has one, to a browser that accepts it.
fn precompressed<F>(files: ServeDir<F>) -> ServeDir<F> {
    files.precompressed_br().precompressed_gzip()
}

pub fn router(web_dir: &Path, renderer: Renderer) -> Router<AppState> {
    let client = web_dir.join("client");
    let immutable = Router::new()
        .fallback_service(precompressed(ServeDir::new(
            client.join("_app").join("immutable"),
        )))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=31536000, immutable"),
        ));

    let pages = (move |request: Request| {
        let renderer = renderer.clone();
        async move { renderer.render(request).await }
    })
    .into_service();
    let files = precompressed(ServeDir::new(client))
        // A folder is a page path, never a listing or an index.html.
        .append_index_html_on_directories(false)
        .call_fallback_on_method_not_allowed(true)
        .fallback(pages);

    Router::new()
        .nest("/_app/immutable", immutable)
        .fallback_service(Router::new().fallback_service(files).layer(
            SetResponseHeaderLayer::if_not_present(
                header::CACHE_CONTROL,
                HeaderValue::from_static("no-cache"),
            ),
        ))
}
