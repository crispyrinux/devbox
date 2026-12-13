use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use serde::Serialize;
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::error::AppError;

#[derive(Debug)]
pub struct TempManager {
    root: PathBuf,
    ttl: Duration,
}

#[derive(Debug, Clone, Serialize)]
pub struct TempStats {
    pub root_dir: String,
    pub entry_count: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CleanupReport {
    pub removed_entries: u64,
    pub freed_bytes: u64,
}

impl TempManager {
    pub fn new(root: PathBuf, ttl: Duration) -> Self {
        Self { root, ttl }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub async fn ensure_dir(&self) -> Result<(), AppError> {
        tokio::fs::create_dir_all(&self.root).await?;
        Ok(())
    }

    // Isolate tool scratch files inside UUID directories rather than using raw user filenames.
    pub async fn create_scoped_dir(&self) -> Result<PathBuf, AppError> {
        self.ensure_dir().await?;
        let dir = self.root.join(Uuid::new_v4().to_string());
        tokio::fs::create_dir_all(&dir).await?;
        Ok(dir)
    }

    pub async fn stats(&self) -> Result<TempStats, AppError> {
        self.ensure_dir().await?;
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || compute_stats(&root))
            .await
            .map_err(|err| AppError::Internal(format!("temp stats task failed: {err}")))?
    }

    pub async fn cleanup(&self, force_all: bool) -> Result<CleanupReport, AppError> {
        self.ensure_dir().await?;
        let root = self.root.clone();
        let ttl = self.ttl;
        tokio::task::spawn_blocking(move || run_cleanup(&root, ttl, force_all))
            .await
            .map_err(|err| AppError::Internal(format!("temp cleanup task failed: {err}")))?
    }
}

pub fn spawn_cleanup_loop(manager: Arc<TempManager>) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(15 * 60));
        loop {
            ticker.tick().await;
            if let Err(err) = manager.cleanup(false).await {
                tracing::warn!(error = %err, "scheduled temp cleanup failed");
            }
        }
    })
}

fn compute_stats(root: &Path) -> Result<TempStats, AppError> {
    let mut entry_count = 0_u64;
    let mut total_bytes = 0_u64;

    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        let (files, bytes) = entry_size(&entry.path())?;
        entry_count += files;
        total_bytes += bytes;
    }

    Ok(TempStats {
        root_dir: root.display().to_string(),
        entry_count,
        total_bytes,
    })
}

fn run_cleanup(root: &Path, ttl: Duration, force_all: bool) -> Result<CleanupReport, AppError> {
    let now = SystemTime::now();
    let mut removed_entries = 0_u64;
    let mut freed_bytes = 0_u64;

    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        let meta = entry.metadata()?;

        let expired = if force_all {
            true
        } else {
            meta.modified()
                .ok()
                .and_then(|modified| now.duration_since(modified).ok())
                .is_some_and(|age| age >= ttl)
        };

        if !expired {
            continue;
        }

        let (files, bytes) = entry_size(&path)?;
        if meta.is_dir() {
            std::fs::remove_dir_all(&path)?;
            removed_entries += files.max(1);
        } else {
            std::fs::remove_file(&path)?;
            removed_entries += 1;
        }
        freed_bytes += bytes;
    }

    Ok(CleanupReport {
        removed_entries,
        freed_bytes,
    })
}

fn entry_size(path: &Path) -> Result<(u64, u64), AppError> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.is_file() {
        return Ok((1, meta.len()));
    }
    if meta.is_dir() {
        let mut files = 0_u64;
        let mut bytes = 0_u64;
        for child in std::fs::read_dir(path)? {
            let child = child?;
            let (child_files, child_bytes) = entry_size(&child.path())?;
            files += child_files;
            bytes += child_bytes;
        }
        return Ok((files, bytes));
    }
    Ok((0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn scoped_dir_uses_uuid_and_cleanup_respects_ttl() {
        let temp_root = tempfile::tempdir().expect("create tempdir");
        let manager = TempManager::new(temp_root.path().to_path_buf(), Duration::from_secs(3600));

        let scoped = manager
            .create_scoped_dir()
            .await
            .expect("create scoped dir");
        assert!(scoped.starts_with(temp_root.path()));
        let file_path = scoped.join("sample.txt");
        tokio::fs::write(&file_path, b"hello")
            .await
            .expect("write file");

        let stats = manager.stats().await.expect("stats");
        assert_eq!(stats.entry_count, 1);
        assert_eq!(stats.total_bytes, 5);

        // Fresh file should survive non-forced cleanup.
        let report_ttl = manager.cleanup(false).await.expect("cleanup ttl");
        assert_eq!(report_ttl.removed_entries, 0);
        assert!(file_path.exists());

        // Forced cleanup clears everything.
        let report_force = manager.cleanup(true).await.expect("cleanup force");
        assert_eq!(report_force.removed_entries, 1);
        assert_eq!(report_force.freed_bytes, 5);
        assert!(!scoped.exists());
    }

    #[tokio::test]
    async fn zero_ttl_expires_existing_entries() {
        let temp_root = tempfile::tempdir().expect("create tempdir");
        let manager = TempManager::new(temp_root.path().to_path_buf(), Duration::from_secs(0));

        let scoped = manager
            .create_scoped_dir()
            .await
            .expect("create scoped dir");
        tokio::fs::write(scoped.join("old.bin"), b"123456")
            .await
            .expect("write file");

        let report = manager.cleanup(false).await.expect("cleanup expired");
        assert_eq!(report.removed_entries, 1);
        assert_eq!(report.freed_bytes, 6);
    }
}
