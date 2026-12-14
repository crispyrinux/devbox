use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use devbox::config::AppConfig;
use devbox::db::init_pool;
use devbox::jobs::runner::JobRunner;
use devbox::secrets::SecretStore;
use devbox::state::AppState;
use devbox::temp_manager::{spawn_cleanup_loop, TempManager};
use devbox::tools::file_utils::rename::FileUndoStore;
use devbox::tools::network::lan_drop::LanDropManager;
use devbox::{build_router, error::AppError};

#[tokio::main]
async fn main() {
    init_tracing();

    if let Err(err) = run().await {
        tracing::error!(error = %err, "DevBox server terminated with error");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), AppError> {
    let config = Arc::new(AppConfig::from_env());
    tokio::fs::create_dir_all(&config.data_dir).await?;

    let db = init_pool(&config.db_path).await?;
    let temp = Arc::new(TempManager::new(
        config.temp_dir.clone(),
        Duration::from_secs(config.temp_ttl_secs),
    ));
    temp.ensure_dir().await?;
    let cleanup_handle = spawn_cleanup_loop(Arc::clone(&temp));

    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|err| AppError::Internal(format!("failed to build HTTP client: {err}")))?;

    let lan_drop = Arc::new(LanDropManager::new(Arc::clone(&temp)));
    let jobs = Arc::new(JobRunner::new(db.clone(), Arc::clone(&temp)));
    let recovered_orphans = jobs.recover_orphans().await?;
    if recovered_orphans > 0 {
        tracing::warn!(
            recovered = recovered_orphans,
            "marked stale jobs from previous run as failed"
        );
    }

    let state = AppState {
        db,
        http,
        temp,
        lan_drop: Arc::clone(&lan_drop),
        jobs: Arc::clone(&jobs),
        file_undo: Arc::new(FileUndoStore::new()),
        secrets: SecretStore::windows_keyring("devbox-local", "ai-api-key"),
        config: Arc::clone(&config),
    };

    let app = build_router(state);
    let bind_addr = config.bind_addr();
    let listener = TcpListener::bind(&bind_addr).await?;

    tracing::info!("DevBox listening on http://{bind_addr}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    jobs.cancel_all().await;
    let _ = lan_drop.stop().await;
    cleanup_handle.abort();
    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(err) = tokio::signal::ctrl_c().await {
            tracing::warn!(error = %err, "failed to install Ctrl+C handler");
        }
    };

    ctrl_c.await;
    tracing::info!("Shutdown signal received, stopping DevBox");
}
