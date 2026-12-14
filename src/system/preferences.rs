use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};

use crate::error::AppError;

pub const HARD_MAX_UPLOAD_MB: u32 = 1024;
pub const MIN_UPLOAD_MB: u32 = 10;
pub const MIN_PDF_MERGE_FILES: u32 = 2;
pub const MAX_PDF_MERGE_FILES_CAP: u32 = 50;
pub const MIN_IMAGE_BATCH_FILES: u32 = 5;
pub const MAX_IMAGE_BATCH_FILES_CAP: u32 = 200;
pub const MIN_IMAGE_CHUNK: u32 = 1;
pub const MAX_IMAGE_CHUNK: u32 = 16;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AppPreferences {
    pub max_pdf_upload_mb: u32,
    pub max_pdf_merge_files: u32,
    pub max_image_upload_mb: u32,
    pub max_image_batch_files: u32,
    pub image_parallel_chunk: u32,
    pub hard_max_upload_mb: u32,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            max_pdf_upload_mb: 250,
            max_pdf_merge_files: 20,
            max_image_upload_mb: 250,
            max_image_batch_files: 50,
            image_parallel_chunk: 4,
            hard_max_upload_mb: HARD_MAX_UPLOAD_MB,
        }
    }
}

impl AppPreferences {
    pub fn max_pdf_upload_bytes(&self) -> usize {
        (self.max_pdf_upload_mb as usize).saturating_mul(1024 * 1024)
    }

    pub fn max_image_upload_bytes(&self) -> usize {
        (self.max_image_upload_mb as usize).saturating_mul(1024 * 1024)
    }
}

#[derive(Debug, Deserialize)]
pub struct UpdatePreferencesRequest {
    pub max_pdf_upload_mb: Option<u32>,
    pub max_pdf_merge_files: Option<u32>,
    pub max_image_upload_mb: Option<u32>,
    pub max_image_batch_files: Option<u32>,
    pub image_parallel_chunk: Option<u32>,
}

fn check_range(name: &str, value: u32, min: u32, max: u32) -> Result<u32, AppError> {
    if !(min..=max).contains(&value) {
        return Err(AppError::Validation(format!(
            "{name} must be between {min} and {max}."
        )));
    }
    Ok(value)
}

pub async fn get_preferences(db: &SqlitePool) -> Result<AppPreferences, AppError> {
    let row = sqlx::query(
        "SELECT max_pdf_upload_mb, max_pdf_merge_files, max_image_upload_mb, max_image_batch_files, image_parallel_chunk
         FROM app_preferences WHERE id = 1",
    )
    .fetch_optional(db)
    .await?;

    let Some(row) = row else {
        return Ok(AppPreferences::default());
    };

    Ok(AppPreferences {
        max_pdf_upload_mb: (row.try_get::<i64, _>("max_pdf_upload_mb")? as u32)
            .clamp(MIN_UPLOAD_MB, HARD_MAX_UPLOAD_MB),
        max_pdf_merge_files: (row.try_get::<i64, _>("max_pdf_merge_files")? as u32)
            .clamp(MIN_PDF_MERGE_FILES, MAX_PDF_MERGE_FILES_CAP),
        max_image_upload_mb: (row.try_get::<i64, _>("max_image_upload_mb")? as u32)
            .clamp(MIN_UPLOAD_MB, HARD_MAX_UPLOAD_MB),
        max_image_batch_files: (row.try_get::<i64, _>("max_image_batch_files")? as u32)
            .clamp(MIN_IMAGE_BATCH_FILES, MAX_IMAGE_BATCH_FILES_CAP),
        image_parallel_chunk: (row.try_get::<i64, _>("image_parallel_chunk")? as u32)
            .clamp(MIN_IMAGE_CHUNK, MAX_IMAGE_CHUNK),
        hard_max_upload_mb: HARD_MAX_UPLOAD_MB,
    })
}

pub async fn save_preferences(
    db: &SqlitePool,
    req: &UpdatePreferencesRequest,
) -> Result<AppPreferences, AppError> {
    let current = get_preferences(db).await?;
    let next = AppPreferences {
        max_pdf_upload_mb: check_range(
            "max_pdf_upload_mb",
            req.max_pdf_upload_mb.unwrap_or(current.max_pdf_upload_mb),
            MIN_UPLOAD_MB,
            HARD_MAX_UPLOAD_MB,
        )?,
        max_pdf_merge_files: check_range(
            "max_pdf_merge_files",
            req.max_pdf_merge_files
                .unwrap_or(current.max_pdf_merge_files),
            MIN_PDF_MERGE_FILES,
            MAX_PDF_MERGE_FILES_CAP,
        )?,
        max_image_upload_mb: check_range(
            "max_image_upload_mb",
            req.max_image_upload_mb
                .unwrap_or(current.max_image_upload_mb),
            MIN_UPLOAD_MB,
            HARD_MAX_UPLOAD_MB,
        )?,
        max_image_batch_files: check_range(
            "max_image_batch_files",
            req.max_image_batch_files
                .unwrap_or(current.max_image_batch_files),
            MIN_IMAGE_BATCH_FILES,
            MAX_IMAGE_BATCH_FILES_CAP,
        )?,
        image_parallel_chunk: check_range(
            "image_parallel_chunk",
            req.image_parallel_chunk
                .unwrap_or(current.image_parallel_chunk),
            MIN_IMAGE_CHUNK,
            MAX_IMAGE_CHUNK,
        )?,
        hard_max_upload_mb: HARD_MAX_UPLOAD_MB,
    };

    let now = Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO app_preferences (
            id, max_pdf_upload_mb, max_pdf_merge_files, max_image_upload_mb, max_image_batch_files, image_parallel_chunk, updated_at
         ) VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(id) DO UPDATE SET
            max_pdf_upload_mb = excluded.max_pdf_upload_mb,
            max_pdf_merge_files = excluded.max_pdf_merge_files,
            max_image_upload_mb = excluded.max_image_upload_mb,
            max_image_batch_files = excluded.max_image_batch_files,
            image_parallel_chunk = excluded.image_parallel_chunk,
            updated_at = excluded.updated_at",
    )
    .bind(next.max_pdf_upload_mb as i64)
    .bind(next.max_pdf_merge_files as i64)
    .bind(next.max_image_upload_mb as i64)
    .bind(next.max_image_batch_files as i64)
    .bind(next.image_parallel_chunk as i64)
    .bind(now)
    .execute(db)
    .await?;

    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::init_memory_pool;

    #[tokio::test]
    async fn preferences_default_save_and_reject_out_of_bounds() {
        let pool = init_memory_pool().await.expect("memory pool");
        let initial = get_preferences(&pool).await.expect("defaults");
        assert_eq!(initial.max_pdf_upload_mb, 250);
        assert_eq!(initial.image_parallel_chunk, 4);

        let updated = save_preferences(
            &pool,
            &UpdatePreferencesRequest {
                max_pdf_upload_mb: Some(500),
                max_pdf_merge_files: Some(30),
                max_image_upload_mb: Some(400),
                max_image_batch_files: Some(80),
                image_parallel_chunk: Some(6),
            },
        )
        .await
        .expect("save prefs");
        assert_eq!(updated.max_pdf_upload_mb, 500);
        assert_eq!(updated.max_image_batch_files, 80);

        let bad = save_preferences(
            &pool,
            &UpdatePreferencesRequest {
                max_pdf_upload_mb: Some(2048),
                max_pdf_merge_files: None,
                max_image_upload_mb: None,
                max_image_batch_files: None,
                image_parallel_chunk: None,
            },
        )
        .await;
        assert!(matches!(bad, Err(AppError::Validation(_))));
    }
}
