use std::path::PathBuf;

use chrono::Utc;
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};

use crate::error::AppError;

use super::model::{JobOutput, JobRecord, JobStatus, NewJob};

const JOB_COLUMNS: &str = "id, kind, title, status, progress_pct, stage_message, input_summary_json, output_path, output_filename, output_mime, error_message, created_at, updated_at";

pub async fn insert_job(db: &SqlitePool, job: &NewJob) -> Result<JobRecord, AppError> {
    sqlx::query(
        r#"
        INSERT INTO jobs (id, kind, title, status, progress_pct, stage_message, input_summary_json, created_at, updated_at)
        VALUES (?, ?, ?, 'queued', 0, 'Queued', ?, ?, ?)
        "#,
    )
    .bind(&job.id)
    .bind(&job.kind)
    .bind(&job.title)
    .bind(&job.input_summary_json)
    .bind(&job.created_at)
    .bind(&job.created_at)
    .execute(db)
    .await?;

    get_job(db, &job.id)
        .await?
        .ok_or_else(|| AppError::Internal("inserted job missing on immediate reload".to_string()))
}

pub async fn get_job(db: &SqlitePool, id: &str) -> Result<Option<JobRecord>, AppError> {
    let sql = format!("SELECT {JOB_COLUMNS} FROM jobs WHERE id = ?");
    let row = sqlx::query(&sql).bind(id).fetch_optional(db).await?;
    row.as_ref().map(row_to_record).transpose()
}

pub async fn get_job_output_meta(
    db: &SqlitePool,
    id: &str,
) -> Result<Option<(PathBuf, String, String)>, AppError> {
    let row = sqlx::query(
        "SELECT status, output_path, output_filename, output_mime FROM jobs WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;

    let Some(row) = row else {
        return Ok(None);
    };

    let status_raw: String = row.try_get("status")?;
    let status = JobStatus::from_db_str(&status_raw)?;
    if status != JobStatus::Completed {
        return Ok(None);
    }

    let path: Option<String> = row.try_get("output_path")?;
    let filename: Option<String> = row.try_get("output_filename")?;
    let mime: Option<String> = row.try_get("output_mime")?;

    match (path, filename, mime) {
        (Some(p), Some(f), Some(m)) if !p.is_empty() && !f.is_empty() => {
            Ok(Some((PathBuf::from(p), f, m)))
        }
        _ => Ok(None),
    }
}

pub async fn list_recent_jobs(
    db: &SqlitePool,
    limit: i64,
    status_filter: Option<JobStatus>,
) -> Result<Vec<JobRecord>, AppError> {
    let clamped_limit = limit.clamp(1, 100);
    let rows = match status_filter {
        Some(status) => {
            let sql = format!(
                "SELECT {JOB_COLUMNS} FROM jobs WHERE status = ? ORDER BY created_at DESC, rowid DESC LIMIT ?"
            );
            sqlx::query(&sql)
                .bind(status.as_str())
                .bind(clamped_limit)
                .fetch_all(db)
                .await?
        }
        None => {
            let sql = format!(
                "SELECT {JOB_COLUMNS} FROM jobs ORDER BY created_at DESC, rowid DESC LIMIT ?"
            );
            sqlx::query(&sql).bind(clamped_limit).fetch_all(db).await?
        }
    };

    rows.iter().map(row_to_record).collect()
}

pub async fn update_job_progress(
    db: &SqlitePool,
    id: &str,
    status: JobStatus,
    progress_pct: u8,
    stage_message: &str,
) -> Result<JobRecord, AppError> {
    let now = Utc::now().to_rfc3339();
    let clamped_pct = i64::from(progress_pct.min(100));

    sqlx::query(
        r#"
        UPDATE jobs
        SET status = ?, progress_pct = ?, stage_message = ?, updated_at = ?
        WHERE id = ? AND status NOT IN ('completed', 'failed', 'cancelled')
        "#,
    )
    .bind(status.as_str())
    .bind(clamped_pct)
    .bind(stage_message)
    .bind(&now)
    .bind(id)
    .execute(db)
    .await?;

    get_job(db, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("job '{id}' not found")))
}

pub async fn mark_job_completed(
    db: &SqlitePool,
    id: &str,
    output: Option<&JobOutput>,
    stage_message: &str,
) -> Result<JobRecord, AppError> {
    let now = Utc::now().to_rfc3339();
    let output_path = output.map(|o| o.path.to_string_lossy().into_owned());
    let output_filename = output.map(|o| o.filename.as_str());
    let output_mime = output.map(|o| o.mime.as_str());

    sqlx::query(
        r#"
        UPDATE jobs
        SET status = 'completed',
            progress_pct = 100,
            stage_message = ?,
            output_path = ?,
            output_filename = ?,
            output_mime = ?,
            error_message = NULL,
            updated_at = ?
        WHERE id = ? AND status != 'cancelled'
        "#,
    )
    .bind(stage_message)
    .bind(output_path.as_deref())
    .bind(output_filename)
    .bind(output_mime)
    .bind(&now)
    .bind(id)
    .execute(db)
    .await?;

    get_job(db, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("job '{id}' not found")))
}

pub async fn mark_job_failed(
    db: &SqlitePool,
    id: &str,
    error_message: &str,
) -> Result<JobRecord, AppError> {
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        r#"
        UPDATE jobs
        SET status = 'failed',
            stage_message = 'Failed',
            error_message = ?,
            updated_at = ?
        WHERE id = ? AND status != 'cancelled'
        "#,
    )
    .bind(error_message)
    .bind(&now)
    .bind(id)
    .execute(db)
    .await?;

    get_job(db, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("job '{id}' not found")))
}

pub async fn mark_job_cancelled(
    db: &SqlitePool,
    id: &str,
    stage_message: &str,
) -> Result<JobRecord, AppError> {
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        r#"
        UPDATE jobs
        SET status = 'cancelled',
            stage_message = ?,
            output_path = NULL,
            output_filename = NULL,
            output_mime = NULL,
            updated_at = ?
        WHERE id = ? AND status NOT IN ('completed', 'failed')
        "#,
    )
    .bind(stage_message)
    .bind(&now)
    .bind(id)
    .execute(db)
    .await?;

    get_job(db, id)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("job '{id}' not found")))
}

pub async fn recover_orphaned_jobs(db: &SqlitePool) -> Result<u64, AppError> {
    let now = Utc::now().to_rfc3339();
    let res = sqlx::query(
        r#"
        UPDATE jobs
        SET status = 'failed',
            stage_message = 'Interrupted',
            error_message = 'Interrupted because DevBox server restarted',
            updated_at = ?
        WHERE status IN ('queued', 'running')
        "#,
    )
    .bind(&now)
    .execute(db)
    .await?;

    Ok(res.rows_affected())
}

pub async fn clear_terminal_jobs(db: &SqlitePool) -> Result<u64, AppError> {
    let res = sqlx::query("DELETE FROM jobs WHERE status IN ('completed', 'failed', 'cancelled')")
        .execute(db)
        .await?;

    Ok(res.rows_affected())
}

pub async fn count_active_jobs(db: &SqlitePool) -> Result<i64, AppError> {
    let row = sqlx::query("SELECT COUNT(*) AS cnt FROM jobs WHERE status IN ('queued', 'running')")
        .fetch_one(db)
        .await?;

    let count: i64 = row.try_get("cnt")?;
    Ok(count)
}

fn row_to_record(row: &SqliteRow) -> Result<JobRecord, AppError> {
    let status_raw: String = row.try_get("status")?;
    let status = JobStatus::from_db_str(&status_raw)?;
    let progress_i64: i64 = row.try_get("progress_pct")?;
    let progress_pct = u8::try_from(progress_i64.clamp(0, 100)).unwrap_or(0);
    let summary_raw: String = row.try_get("input_summary_json")?;
    let input_summary = serde_json::from_str(&summary_raw)
        .unwrap_or_else(|_| serde_json::Value::Object(serde_json::Map::new()));
    let output_path: Option<String> = row.try_get("output_path")?;

    Ok(JobRecord {
        id: row.try_get("id")?,
        kind: row.try_get("kind")?,
        title: row.try_get("title")?,
        status,
        progress_pct,
        stage_message: row.try_get("stage_message")?,
        input_summary,
        has_output: output_path
            .as_deref()
            .map(|p| !p.is_empty())
            .unwrap_or(false)
            && status == JobStatus::Completed,
        output_filename: row.try_get("output_filename")?,
        output_mime: row.try_get("output_mime")?,
        error_message: row.try_get("error_message")?,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}
