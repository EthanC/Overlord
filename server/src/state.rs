use std::sync::Arc;

use sqlx::PgPool;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::{
    config::Config,
    db,
    realtime::Hub,
    sources::{SourceRegistry, Supervisor, context::SourceEnv},
    web::Renderer,
};

/// Shared application state, cloned into every handler.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    pub hub: Hub,
    pub sources: Arc<SourceRegistry>,
    pub supervisor: Supervisor,
    /// The implicit user while authentication does not exist. Read it only via
    /// the `CurrentUser` extractor (src/auth.rs).
    pub default_user: Uuid,
    /// Cancelled on shutdown so long-lived connections (WebSockets) close.
    pub shutdown: CancellationToken,
    /// Renders the web app's pages (with `config.web_dir`); `None` serves only the API.
    pub renderer: Option<Renderer>,
}

impl AppState {
    /// Builds the state on a migrated database. Does not start feed tasks;
    /// call `supervisor.start_all()` for that.
    pub async fn new(db: PgPool, config: Config, sources: SourceRegistry) -> anyhow::Result<Self> {
        let default_user = db::users::ensure_default(&db).await?;
        let hub = Hub::new();
        let sources = Arc::new(sources);
        let env = SourceEnv::new(db.clone(), hub.clone(), config.feed_retention)?;
        let supervisor = Supervisor::new(env, sources.clone());
        Ok(Self {
            db,
            config: Arc::new(config),
            hub,
            sources,
            supervisor,
            default_user,
            shutdown: CancellationToken::new(),
            renderer: None,
        })
    }
}
