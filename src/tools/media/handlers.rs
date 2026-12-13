use axum::extract::State;
use axum::Json;

use crate::error::AppError;
use crate::jobs::model::JobRecord;
use crate::state::AppState;

use super::youtube::{
    fetch_youtube_info, probe_media_capabilities, run_youtube_download_job, validate_youtube_url,
    MediaCapabilities, YoutubeDownloadRequest, YoutubeInfoRequest, YoutubeVideoInfo,
};

pub async fn get_capabilities() -> Json<MediaCapabilities> {
    Json(probe_media_capabilities().await)
}

pub async fn youtube_info(
    Json(payload): Json<YoutubeInfoRequest>,
) -> Result<Json<YoutubeVideoInfo>, AppError> {
    let info = fetch_youtube_info(&payload.url).await?;
    Ok(Json(info))
}

pub async fn youtube_download(
    State(state): State<AppState>,
    Json(payload): Json<YoutubeDownloadRequest>,
) -> Result<Json<JobRecord>, AppError> {
    let clean_url = validate_youtube_url(&payload.url)?;
    let caps = probe_media_capabilities().await;

    if !caps.yt_dlp_available {
        return Err(AppError::External(format!(
            "yt-dlp is not installed on this machine. Install dependencies first: {}",
            caps.install_hint
        )));
    }
    if payload.mode.requires_ffmpeg() && !caps.ffmpeg_available {
        return Err(AppError::External(format!(
            "ffmpeg is required for {} and was not found on PATH. Install with: {}",
            payload.mode.label(),
            caps.install_hint
        )));
    }

    let title_hint = payload
        .title_hint
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let job_title = match title_hint.as_deref() {
        Some(t) => format!("YouTube ({}): {t}", payload.mode.label()),
        None => format!("YouTube ({})", payload.mode.label()),
    };

    let summary = serde_json::json!({
        "url": clean_url,
        "mode": payload.mode,
    });

    let mode = payload.mode;
    let url_for_job = clean_url.clone();
    let title_for_job = title_hint.clone();

    let record = state
        .jobs
        .submit("youtube_download", &job_title, summary, move |ctx| {
            run_youtube_download_job(ctx, url_for_job, mode, title_for_job)
        })
        .await?;

    Ok(Json(record))
}
