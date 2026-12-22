use std::{future::IntoFuture, io::IsTerminal, time::Duration};

use anyhow::Context;
use axum::serve::ListenerExt;
use overlord::{AppState, config::Config, db, sources::SourceRegistry, web::Renderer};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[cfg(target_env = "musl")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// How long open requests get to finish once the server is told to stop.
/// After that they are cut off, so that the feeds are stopped and the database
/// closed in good order before whoever stops the server loses patience
/// (Docker kills a container 10 s after asking it to stop).
const DRAIN: Duration = Duration::from_secs(5);

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // `.env` is optional; it is only used in development.
    let _ = dotenvy::dotenv();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_env("OVERLORD_LOG").unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_ansi(std::io::stdout().is_terminal())
        .init();

    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| anyhow::anyhow!("failed to install TLS crypto provider"))?;

    let config = Config::from_env()?;
    let listen = config.listen;

    let pool = db::connect(config.connect_options()?, config.db_max_connections).await?;
    db::MIGRATOR
        .run(&pool)
        .await
        .context("running database migrations")?;

    let sources = SourceRegistry::builtin(&config);
    let mut state = AppState::new(pool, config, sources).await?;
    state.supervisor.start_all().await?;

    let listener = TcpListener::bind(listen)
        .await
        .with_context(|| format!("binding {listen}"))?;
    let address = listener.local_addr()?;

    // The web app's pages are rendered by its own server, which reads the API at `address`.
    let mut renderer_task = None;
    if let Some(web_dir) = state.config.web_dir.clone() {
        let (renderer, task) = Renderer::spawn(
            &state.config.node,
            &web_dir,
            address,
            state.shutdown.clone(),
        )?;
        state.renderer = Some(renderer);
        renderer_task = Some(task);
    }
    tracing::info!("Overlord listening on http://{address}");

    // Without this the system may hold a small write back while an earlier
    // one is unacknowledged (Nagle's algorithm), and a client that delays its
    // acknowledgements then gets frames pushed one after another, or the end
    // of a response, late. Everything here is written out whole, so there is
    // nothing to gain from waiting for more to send.
    let listener = listener.tap_io(|stream| {
        if let Err(error) = stream.set_nodelay(true) {
            tracing::debug!(%error, "could not set TCP_NODELAY on a connection");
        }
    });

    let shutdown = state.shutdown.clone();
    let serving = axum::serve(listener, overlord::app(state.clone()))
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            tracing::info!("shutting down");
            shutdown.cancel();
        })
        .into_future();
    let stopping = state.shutdown.clone();
    tokio::select! {
        served = serving => served?,
        () = async {
            stopping.cancelled().await;
            tokio::time::sleep(DRAIN).await;
        } => tracing::warn!("requests were still open {DRAIN:?} after the stop; cutting them off"),
    }

    if let Some(task) = renderer_task {
        let _ = task.await;
    }
    state.supervisor.shutdown().await;
    state.db.close().await;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
