use chrono::Utc;
use sqlx::{Row, SqlitePool};

use crate::error::AppError;

use super::{
    AiBackendKind, AiSettingsRow, DEFAULT_BASE_URL, DEFAULT_MODEL, DEFAULT_PROVIDER_PRESET,
};

pub async fn get_settings(db: &SqlitePool) -> Result<AiSettingsRow, AppError> {
    let row = sqlx::query(
        "SELECT active_backend, provider_preset, base_url, model, updated_at FROM ai_settings WHERE id = 1",
    )
    .fetch_optional(db)
    .await?;

    let Some(row) = row else {
        return Ok(AiSettingsRow {
            active_backend: AiBackendKind::None,
            provider_preset: DEFAULT_PROVIDER_PRESET.to_string(),
            base_url: DEFAULT_BASE_URL.to_string(),
            model: DEFAULT_MODEL.to_string(),
            updated_at: Utc::now().to_rfc3339(),
        });
    };

    let backend_raw: String = row.try_get("active_backend")?;
    Ok(AiSettingsRow {
        active_backend: AiBackendKind::from_db_str(&backend_raw)?,
        provider_preset: row.try_get("provider_preset")?,
        base_url: row.try_get("base_url")?,
        model: row.try_get("model")?,
        updated_at: row.try_get("updated_at")?,
    })
}

pub async fn upsert_settings(
    db: &SqlitePool,
    settings: &AiSettingsRow,
) -> Result<AiSettingsRow, AppError> {
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        r#"
        INSERT INTO ai_settings (id, active_backend, provider_preset, base_url, model, updated_at)
        VALUES (1, ?, ?, ?, ?, ?)
        ON CONFLICT(id) DO UPDATE SET
            active_backend = excluded.active_backend,
            provider_preset = excluded.provider_preset,
            base_url = excluded.base_url,
            model = excluded.model,
            updated_at = excluded.updated_at
        "#,
    )
    .bind(settings.active_backend.as_str())
    .bind(&settings.provider_preset)
    .bind(&settings.base_url)
    .bind(&settings.model)
    .bind(&now)
    .execute(db)
    .await?;

    get_settings(db).await
}
