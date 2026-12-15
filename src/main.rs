use std::io::ErrorKind;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpListener;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

use devbox::cli::{help_text, parse_cli_args};
use devbox::config::AppConfig;
use devbox::db::init_pool;
use devbox::jobs::runner::JobRunner;
use devbox::logs::{LogStore, MemoryLogLayer, DEFAULT_LOG_CAPACITY};
use devbox::secrets::SecretStore;
use devbox::state::AppState;
use devbox::temp_manager::{spawn_cleanup_loop, TempManager};
use devbox::tools::file_utils::rename::FileUndoStore;
use devbox::tools::network::lan_drop::LanDropManager;
use devbox::{build_router, error::AppError};

#[tokio::main]
async fn main() {
    let cli = match parse_cli_args(std::env::args()) {
        Ok(opts) => opts,
        Err(msg) => {
            eprintln!("Error: {msg}");
            std::process::exit(2);
        }
    };

    if cli.show_help {
        print!("{}", help_text());
        return;
    }

    if cli.show_version {
        println!("devbox {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let log_store = Arc::new(LogStore::new(DEFAULT_LOG_CAPACITY));
    init_tracing(Arc::clone(&log_store));

    if let Err(err) = run(cli, log_store).await {
        tracing::error!(error = %err, "DevBox server terminated with error");
        std::process::exit(1);
    }
}

async fn run(cli: devbox::cli::CliOptions, logs: Arc<LogStore>) -> Result<(), AppError> {
    let config = Arc::new(AppConfig::from_env_and_cli(&cli));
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
        logs,
        file_undo: Arc::new(FileUndoStore::new()),
        secrets: SecretStore::windows_keyring("devbox-local", "ai-api-key"),
        config: Arc::clone(&config),
    };

    let app = build_router(state);
    let bind_addr = config.bind_addr();
    let listener = match TcpListener::bind(&bind_addr).await {
        Ok(l) => l,
        Err(err) if err.kind() == ErrorKind::AddrInUse => {
            eprintln!(
                "Port {} is already in use on 127.0.0.1. Run 'devbox --port {}' or stop the existing process.",
                config.port,
                config.port.saturating_add(1)
            );
            return Err(AppError::Io(err));
        }
        Err(err) => return Err(AppError::Io(err)),
    };

    let url = config.base_url();
    let ui_mode = match config.static_dir.as_ref() {
        Some(dir) if dir.join("index.html").is_file() => format!("disk ({})", dir.display()),
        _ => "embedded (single binary)".to_string(),
    };

    println!();
    println!(
        "  DevBox v{} (Local Developer Workbench)",
        env!("CARGO_PKG_VERSION")
    );
    println!("  URL      : {url}");
    println!("  Data Dir : {}", config.data_dir.display());
    println!("  UI Mode  : {ui_mode}");
    println!("  Press Ctrl+C to stop.");
    println!();

    tracing::info!("DevBox listening on {url}");

    if config.open_browser {
        let open_url = url.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(250)).await;
            open_local_browser(&open_url);
        });
    }

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    jobs.cancel_all().await;
    let _ = lan_drop.stop().await;
    cleanup_handle.abort();
    Ok(())
}

/// Opens a strictly validated localhost URL in the user's default browser without invoking a shell.
fn open_local_browser(url: &str) {
    if !url.starts_with("http://127.0.0.1:") {
        return;
    }

    #[cfg(windows)]
    let _ = std::process::Command::new("explorer.exe")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open")
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn init_tracing(log_store: Arc<LogStore>) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer())
        .with(MemoryLogLayer::new(log_store))
        .init();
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
