use std::sync::Arc;

use sqlx::SqlitePool;

use crate::config::AppConfig;
use crate::jobs::runner::JobRunner;
use crate::logs::LogStore;
use crate::secrets::SecretStore;
use crate::temp_manager::TempManager;
use crate::tools::file_utils::rename::FileUndoStore;
use crate::tools::network::lan_drop::LanDropManager;

// Pool, reqwest::Client, SecretStore, JobRunner, FileUndoStore, LogStore, and LanDropManager use Arc/inner locks, so cloning AppState only bumps refcounts.
#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub http: reqwest::Client,
    pub temp: Arc<TempManager>,
    pub lan_drop: Arc<LanDropManager>,
    pub jobs: Arc<JobRunner>,
    pub logs: Arc<LogStore>,
    pub file_undo: Arc<FileUndoStore>,
    pub secrets: SecretStore,
    pub config: Arc<AppConfig>,
}
