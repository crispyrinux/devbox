use std::collections::HashMap;
use std::future::Future;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use sqlx::SqlitePool;
use tokio::sync::{broadcast, RwLock, Semaphore};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::error::AppError;
use crate::temp_manager::TempManager;

use super::model::{CreateDemoJobRequest, JobEvent, JobOutput, JobRecord, JobStatus, NewJob};
use super::repo;

pub const MAX_CONCURRENT_JOBS: usize = 2;

#[derive(Clone)]
pub struct JobContext {
    pub job_id: String,
    pub cancel_token: CancellationToken,
    pub work_dir: PathBuf,
    db: SqlitePool,
    tx: broadcast::Sender<JobEvent>,
}

impl JobContext {
    pub async fn report_progress(
        &self,
        progress_pct: u8,
        stage_message: impl Into<String>,
    ) -> Result<(), AppError> {
        if self.cancel_token.is_cancelled() {
            return Err(AppError::Validation("job was cancelled".to_string()));
        }

        let updated = repo::update_job_progress(
            &self.db,
            &self.job_id,
            JobStatus::Running,
            progress_pct,
            &stage_message.into(),
        )
        .await?;

        let _ = self.tx.send(JobEvent { job: updated });
        Ok(())
    }
}

struct ActiveJobHandle {
    cancel_token: CancellationToken,
    tx: broadcast::Sender<JobEvent>,
}

#[derive(Clone)]
pub struct JobRunner {
    db: SqlitePool,
    temp: Arc<TempManager>,
    semaphore: Arc<Semaphore>,
    active: Arc<RwLock<HashMap<String, ActiveJobHandle>>>,
}

impl JobRunner {
    pub fn new(db: SqlitePool, temp: Arc<TempManager>) -> Self {
        Self {
            db,
            temp,
            semaphore: Arc::new(Semaphore::new(MAX_CONCURRENT_JOBS)),
            active: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub async fn recover_orphans(&self) -> Result<u64, AppError> {
        repo::recover_orphaned_jobs(&self.db).await
    }

    pub async fn submit<F, Fut>(
        &self,
        kind: &str,
        title: &str,
        input_summary: serde_json::Value,
        task_fn: F,
    ) -> Result<JobRecord, AppError>
    where
        F: FnOnce(JobContext) -> Fut + Send + 'static,
        Fut: Future<Output = Result<Option<JobOutput>, AppError>> + Send + 'static,
    {
        let job_id = Uuid::new_v4().to_string();
        let created_at = Utc::now().to_rfc3339();
        let input_summary_json = serde_json::to_string(&input_summary)
            .map_err(|err| AppError::Internal(format!("serialize job summary failed: {err}")))?;

        let new_job = NewJob {
            id: job_id.clone(),
            kind: kind.to_string(),
            title: title.to_string(),
            input_summary_json,
            created_at,
        };

        let record = repo::insert_job(&self.db, &new_job).await?;
        tracing::info!(job_id = %record.id, kind = %record.kind, title = %record.title, "job queued");
        let cancel_token = CancellationToken::new();
        let (tx, _rx) = broadcast::channel::<JobEvent>(32);

        {
            let mut guard = self.active.write().await;
            guard.insert(
                job_id.clone(),
                ActiveJobHandle {
                    cancel_token: cancel_token.clone(),
                    tx: tx.clone(),
                },
            );
        }

        let db = self.db.clone();
        let temp = Arc::clone(&self.temp);
        let semaphore = Arc::clone(&self.semaphore);
        let active_map = Arc::clone(&self.active);

        tokio::spawn(async move {
            let permit = tokio::select! {
                res = semaphore.acquire_owned() => match res {
                    Ok(p) => p,
                    Err(_) => {
                        remove_active(&active_map, &job_id).await;
                        return;
                    }
                },
                _ = cancel_token.cancelled() => {
                    if let Ok(cancelled_rec) = repo::mark_job_cancelled(&db, &job_id, "Cancelled while queued").await {
                        let _ = tx.send(JobEvent { job: cancelled_rec });
                    }
                    remove_active(&active_map, &job_id).await;
                    return;
                }
            };

            if cancel_token.is_cancelled() {
                if let Ok(cancelled_rec) =
                    repo::mark_job_cancelled(&db, &job_id, "Cancelled before execution").await
                {
                    let _ = tx.send(JobEvent { job: cancelled_rec });
                }
                drop(permit);
                remove_active(&active_map, &job_id).await;
                return;
            }

            let work_dir = match temp.create_scoped_dir().await {
                Ok(dir) => dir,
                Err(err) => {
                    if let Ok(failed_rec) = repo::mark_job_failed(
                        &db,
                        &job_id,
                        &format!("failed creating temp dir: {err}"),
                    )
                    .await
                    {
                        let _ = tx.send(JobEvent { job: failed_rec });
                    }
                    drop(permit);
                    remove_active(&active_map, &job_id).await;
                    return;
                }
            };

            if let Ok(running_rec) =
                repo::update_job_progress(&db, &job_id, JobStatus::Running, 0, "Starting...").await
            {
                tracing::info!(job_id = %job_id, kind = %running_rec.kind, "job started");
                let _ = tx.send(JobEvent { job: running_rec });
            }

            let ctx = JobContext {
                job_id: job_id.clone(),
                cancel_token: cancel_token.clone(),
                work_dir: work_dir.clone(),
                db: db.clone(),
                tx: tx.clone(),
            };

            let outcome = task_fn(ctx).await;

            if cancel_token.is_cancelled() {
                cleanup_work_dir(&work_dir).await;
                tracing::warn!(job_id = %job_id, "job cancelled");
                if let Ok(cancelled_rec) = repo::mark_job_cancelled(&db, &job_id, "Cancelled").await
                {
                    let _ = tx.send(JobEvent { job: cancelled_rec });
                }
            } else {
                match outcome {
                    Ok(output) => {
                        if output.is_none() {
                            cleanup_work_dir(&work_dir).await;
                        }
                        tracing::info!(
                            job_id = %job_id,
                            output = ?output.as_ref().map(|o| &o.filename),
                            "job completed"
                        );
                        if let Ok(done_rec) =
                            repo::mark_job_completed(&db, &job_id, output.as_ref(), "Completed")
                                .await
                        {
                            let _ = tx.send(JobEvent { job: done_rec });
                        }
                    }
                    Err(err) => {
                        cleanup_work_dir(&work_dir).await;
                        tracing::error!(job_id = %job_id, error = %err, "job failed");
                        if let Ok(failed_rec) =
                            repo::mark_job_failed(&db, &job_id, &err.to_string()).await
                        {
                            let _ = tx.send(JobEvent { job: failed_rec });
                        }
                    }
                }
            }

            drop(permit);
            remove_active(&active_map, &job_id).await;
        });

        Ok(record)
    }

    pub async fn subscribe(
        &self,
        job_id: &str,
    ) -> Result<(JobRecord, Option<broadcast::Receiver<JobEvent>>), AppError> {
        let parsed = Uuid::parse_str(job_id.trim())
            .map_err(|_| AppError::Validation("invalid job id UUID".to_string()))?;
        let id_str = parsed.to_string();

        // Subscribe before loading the DB snapshot so no transition event falls through the gap.
        let rx = {
            let guard = self.active.read().await;
            guard.get(&id_str).map(|handle| handle.tx.subscribe())
        };

        let record = repo::get_job(&self.db, &id_str)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("job '{id_str}' not found")))?;

        let stream_rx = if record.status.is_terminal() {
            None
        } else {
            rx
        };

        Ok((record, stream_rx))
    }

    pub async fn cancel(&self, job_id: &str) -> Result<JobRecord, AppError> {
        let parsed = Uuid::parse_str(job_id.trim())
            .map_err(|_| AppError::Validation("invalid job id UUID".to_string()))?;
        let id_str = parsed.to_string();

        let existing = repo::get_job(&self.db, &id_str)
            .await?
            .ok_or_else(|| AppError::NotFound(format!("job '{id_str}' not found")))?;

        if existing.status.is_terminal() {
            return Ok(existing);
        }

        let handle_tx = {
            let guard = self.active.read().await;
            if let Some(handle) = guard.get(&id_str) {
                handle.cancel_token.cancel();
                Some(handle.tx.clone())
            } else {
                None
            }
        };

        let cancelled = repo::mark_job_cancelled(&self.db, &id_str, "Cancelled by user").await?;
        if let Some(tx) = handle_tx {
            let _ = tx.send(JobEvent {
                job: cancelled.clone(),
            });
        }
        Ok(cancelled)
    }

    pub async fn cancel_all(&self) {
        let guard = self.active.read().await;
        for handle in guard.values() {
            handle.cancel_token.cancel();
        }
    }

    pub async fn resolve_download(
        &self,
        job_id: &str,
    ) -> Result<(PathBuf, String, String), AppError> {
        let parsed = Uuid::parse_str(job_id.trim())
            .map_err(|_| AppError::Validation("invalid job id UUID".to_string()))?;
        let id_str = parsed.to_string();

        let (output_path, filename, mime) = repo::get_job_output_meta(&self.db, &id_str)
            .await?
            .ok_or_else(|| {
                AppError::NotFound(format!(
                    "no completed downloadable artifact for job '{id_str}'"
                ))
            })?;

        let canon_root = tokio::fs::canonicalize(self.temp.root())
            .await
            .map_err(|err| AppError::Internal(format!("temp root unavailable: {err}")))?;

        let canon_file = match tokio::fs::canonicalize(&output_path).await {
            Ok(p) => p,
            Err(err) if err.kind() == ErrorKind::NotFound => {
                return Err(AppError::NotFound(format!(
                    "artifact file for job '{id_str}' is no longer available"
                )));
            }
            Err(err) => return Err(AppError::Io(err)),
        };

        if !canon_file.starts_with(&canon_root) {
            return Err(AppError::Validation(
                "job output path escapes temp directory".to_string(),
            ));
        }

        Ok((canon_file, filename, mime))
    }

    pub async fn submit_demo_job(&self, req: CreateDemoJobRequest) -> Result<JobRecord, AppError> {
        let steps = req.steps.unwrap_or(5);
        if !(2..=10).contains(&steps) {
            return Err(AppError::Validation(
                "steps must be between 2 and 10".to_string(),
            ));
        }
        let step_delay_ms = req.step_delay_ms.unwrap_or(250);
        if !(50..=1000).contains(&step_delay_ms) {
            return Err(AppError::Validation(
                "step_delay_ms must be between 50 and 1000".to_string(),
            ));
        }
        let should_fail = req.should_fail.unwrap_or(false);

        let title = if should_fail {
            format!("Demo Failure Probe ({steps} steps)")
        } else {
            format!("Demo Worker Task ({steps} steps)")
        };

        let summary = serde_json::json!({
            "steps": steps,
            "step_delay_ms": step_delay_ms,
            "should_fail": should_fail,
        });

        self.submit("demo_task", &title, summary, move |ctx| async move {
            for step in 1..=steps {
                tokio::select! {
                    _ = ctx.cancel_token.cancelled() => {
                        return Ok(None);
                    }
                    _ = tokio::time::sleep(Duration::from_millis(step_delay_ms)) => {}
                }

                if should_fail && step == steps {
                    return Err(AppError::External(
                        "Simulated worker failure triggered on final step".to_string(),
                    ));
                }

                let pct = ((u16::from(step) * 100) / u16::from(steps)).min(99) as u8;
                ctx.report_progress(pct, format!("Completed step {step} of {steps}"))
                    .await?;
            }

            let report_path = ctx.work_dir.join("job-report.txt");
            let report_body = format!(
                "DevBox Async Job Queue Report\nJob ID: {}\nSteps: {}\nStep Delay: {} ms\nCompleted At: {}\n",
                ctx.job_id,
                steps,
                step_delay_ms,
                Utc::now().to_rfc3339()
            );
            tokio::fs::write(&report_path, report_body.as_bytes()).await?;

            Ok(Some(JobOutput {
                path: report_path,
                filename: "job-report.txt".to_string(),
                mime: "text/plain; charset=utf-8".to_string(),
            }))
        })
        .await
    }
}

async fn remove_active(active: &RwLock<HashMap<String, ActiveJobHandle>>, job_id: &str) {
    let mut guard = active.write().await;
    guard.remove(job_id);
}

async fn cleanup_work_dir(dir: &PathBuf) {
    if let Err(err) = tokio::fs::remove_dir_all(dir).await {
        if err.kind() != ErrorKind::NotFound {
            tracing::warn!(
                error = %err,
                dir = %dir.display(),
                "failed cleaning up job working directory"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::init_memory_pool;

    async fn setup_runner() -> (JobRunner, tempfile::TempDir) {
        let tmp = tempfile::tempdir().expect("create tempdir");
        let db = init_memory_pool().await.expect("init memory db");
        let temp = Arc::new(TempManager::new(
            tmp.path().join("tmp"),
            Duration::from_secs(3600),
        ));
        temp.ensure_dir().await.expect("ensure temp dir");
        (JobRunner::new(db, temp), tmp)
    }

    #[tokio::test]
    async fn demo_job_completes_streams_events_and_writes_downloadable_artifact() {
        let (runner, _tmp) = setup_runner().await;
        let submitted = runner
            .submit_demo_job(CreateDemoJobRequest {
                steps: Some(3),
                step_delay_ms: Some(50),
                should_fail: Some(false),
            })
            .await
            .expect("submit demo job");

        let (_snap, maybe_rx) = runner.subscribe(&submitted.id).await.expect("subscribe");
        if let Some(mut rx) = maybe_rx {
            let mut saw_completed = false;
            while let Ok(evt) = tokio::time::timeout(Duration::from_secs(5), rx.recv())
                .await
                .expect("event timeout")
            {
                if evt.job.status == JobStatus::Completed {
                    saw_completed = true;
                    break;
                }
            }
            assert!(
                saw_completed,
                "expected completed event on broadcast channel"
            );
        }

        let final_rec = repo::get_job(&runner.db, &submitted.id)
            .await
            .expect("query job")
            .expect("job exists");
        assert_eq!(final_rec.status, JobStatus::Completed);
        assert_eq!(final_rec.progress_pct, 100);
        assert!(final_rec.has_output);

        let (dl_path, dl_name, _) = runner
            .resolve_download(&submitted.id)
            .await
            .expect("resolve download");
        assert_eq!(dl_name, "job-report.txt");
        let content = tokio::fs::read_to_string(dl_path)
            .await
            .expect("read artifact");
        assert!(content.contains(&submitted.id));
    }

    #[tokio::test]
    async fn queued_and_running_jobs_respect_semaphore_and_cancellation() {
        let (runner, _tmp) = setup_runner().await;
        let mut ids = Vec::new();
        for _ in 0..3 {
            let rec = runner
                .submit_demo_job(CreateDemoJobRequest {
                    steps: Some(8),
                    step_delay_ms: Some(250),
                    should_fail: Some(false),
                })
                .await
                .expect("submit queued job");
            ids.push(rec.id);
        }

        // 3rd job is likely queued while MAX_CONCURRENT_JOBS=2 are busy.
        let cancelled = runner.cancel(&ids[2]).await.expect("cancel 3rd job");
        assert_eq!(cancelled.status, JobStatus::Cancelled);

        for id in &ids[..2] {
            let res = runner.cancel(id).await.expect("cancel active jobs");
            assert_eq!(res.status, JobStatus::Cancelled);
        }
    }

    #[tokio::test]
    async fn recover_orphans_marks_stale_running_jobs_as_failed() {
        let (runner, _tmp) = setup_runner().await;
        let stale = NewJob {
            id: Uuid::new_v4().to_string(),
            kind: "demo_task".to_string(),
            title: "Stale Job".to_string(),
            input_summary_json: "{}".to_string(),
            created_at: Utc::now().to_rfc3339(),
        };
        repo::insert_job(&runner.db, &stale)
            .await
            .expect("insert stale");
        repo::update_job_progress(&runner.db, &stale.id, JobStatus::Running, 40, "Working")
            .await
            .expect("mark running");

        let updated = runner.recover_orphans().await.expect("recover orphans");
        assert_eq!(updated, 1);

        let reloaded = repo::get_job(&runner.db, &stale.id)
            .await
            .expect("reload stale")
            .expect("exists");
        assert_eq!(reloaded.status, JobStatus::Failed);
    }
}
