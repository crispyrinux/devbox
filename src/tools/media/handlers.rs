use std::collections::HashMap;

use axum::extract::{Multipart, State};
use axum::Json;

use crate::error::AppError;
use crate::jobs::model::JobRecord;
use crate::state::AppState;
use crate::system::cli_paths::resolve_cli;
use crate::upload::validate_magic_bytes;

use super::ffmpeg::{
    parse_timestamp_secs, run_compress_job, run_extract_audio_job, run_sequence_to_mp4_job,
    run_to_gif_job, run_trim_job, AudioExtractFormat, ALLOWED_MEDIA_MIMES, ALLOWED_VIDEO_MIMES,
    ALLOWED_ZIP_MIMES, MAX_MEDIA_UPLOAD_BYTES,
};
use super::youtube::{
    fetch_youtube_info, probe_media_capabilities, run_youtube_download_job, validate_youtube_url,
    MediaCapabilities, YoutubeDownloadRequest, YoutubeInfoRequest, YoutubeVideoInfo,
};

pub async fn get_capabilities(State(state): State<AppState>) -> Json<MediaCapabilities> {
    Json(probe_media_capabilities(&state.db).await)
}

pub async fn youtube_info(
    State(state): State<AppState>,
    Json(payload): Json<YoutubeInfoRequest>,
) -> Result<Json<YoutubeVideoInfo>, AppError> {
    let info = fetch_youtube_info(&state.db, &payload.url).await?;
    Ok(Json(info))
}

pub async fn youtube_download(
    State(state): State<AppState>,
    Json(payload): Json<YoutubeDownloadRequest>,
) -> Result<Json<JobRecord>, AppError> {
    let clean_url = validate_youtube_url(&payload.url)?;
    let caps = probe_media_capabilities(&state.db).await;
    let yt_cmd = resolve_cli(&state.db, "yt-dlp").await;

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
            run_youtube_download_job(ctx, yt_cmd, url_for_job, mode, title_for_job)
        })
        .await?;

    Ok(Json(record))
}

struct ParsedMediaUpload {
    fields: HashMap<String, String>,
    filename: String,
    ext: &'static str,
    bytes: Vec<u8>,
}

async fn parse_media_multipart(
    mut multipart: Multipart,
    allowed_mimes: &[&str],
) -> Result<ParsedMediaUpload, AppError> {
    let mut fields: HashMap<String, String> = HashMap::new();
    let mut uploaded: Option<(String, &'static str, Vec<u8>)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::Validation(format!("invalid multipart payload: {err}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if name == "file" || field.file_name().is_some() {
            if uploaded.is_some() {
                return Err(AppError::Validation(
                    "upload exactly one media file per job".to_string(),
                ));
            }
            let filename = field
                .file_name()
                .map(str::to_string)
                .unwrap_or_else(|| "media.bin".to_string());
            let bytes = field.bytes().await.map_err(|err| {
                AppError::Validation(format!("failed reading uploaded file: {err}"))
            })?;
            if bytes.len() > MAX_MEDIA_UPLOAD_BYTES {
                return Err(AppError::Validation(format!(
                    "uploaded file exceeds {} MiB limit",
                    MAX_MEDIA_UPLOAD_BYTES / (1024 * 1024)
                )));
            }
            let raw = bytes.to_vec();
            let (_mime, ext) = validate_magic_bytes(&raw, allowed_mimes)?;
            uploaded = Some((filename, ext, raw));
        } else {
            let text = field
                .text()
                .await
                .map_err(|err| AppError::Validation(format!("invalid field '{name}': {err}")))?;
            fields.insert(name, text);
        }
    }

    let (filename, ext, bytes) = uploaded.ok_or_else(|| {
        AppError::Validation("upload a media file in the 'file' field".to_string())
    })?;

    Ok(ParsedMediaUpload {
        fields,
        filename,
        ext,
        bytes,
    })
}

async fn ensure_ffmpeg(db: &sqlx::SqlitePool, require_ffprobe: bool) -> Result<(), AppError> {
    let caps = probe_media_capabilities(db).await;
    if !caps.ffmpeg_available {
        return Err(AppError::External(format!(
            "ffmpeg is not installed on PATH. Install with: {}",
            caps.install_hint
        )));
    }
    if require_ffprobe && !caps.ffprobe_available {
        return Err(AppError::External(format!(
            "ffprobe is required for duration analysis and was not found on PATH. Install with: {}",
            caps.install_hint
        )));
    }
    Ok(())
}

pub async fn ffmpeg_trim(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<Json<JobRecord>, AppError> {
    let upload = parse_media_multipart(multipart, &ALLOWED_MEDIA_MIMES).await?;

    let start_raw = upload
        .fields
        .get("start")
        .map(String::as_str)
        .unwrap_or("0");
    let end_raw = upload.fields.get("end").map(String::as_str).unwrap_or("");
    let start_secs = parse_timestamp_secs(start_raw)?;
    let end_secs = parse_timestamp_secs(end_raw)?;
    if end_secs <= start_secs {
        return Err(AppError::Validation(
            "end timestamp must be greater than start timestamp".to_string(),
        ));
    }

    let precise = upload
        .fields
        .get("precise")
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes"))
        .unwrap_or(false);

    ensure_ffmpeg(&state.db, false).await?;

    let title = format!("FFmpeg Trim: {}", upload.filename);
    let summary = serde_json::json!({
        "filename": upload.filename,
        "start_secs": start_secs,
        "end_secs": end_secs,
        "precise": precise,
    });
    let orig_name = upload.filename;
    let ext = upload.ext;
    let bytes = upload.bytes;

    let record = state
        .jobs
        .submit("ffmpeg_trim", &title, summary, move |ctx| {
            run_trim_job(ctx, orig_name, ext, bytes, start_secs, end_secs, precise)
        })
        .await?;

    Ok(Json(record))
}

pub async fn ffmpeg_extract_audio(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<Json<JobRecord>, AppError> {
    let upload = parse_media_multipart(multipart, &ALLOWED_VIDEO_MIMES).await?;
    let format = AudioExtractFormat::from_form_str(
        upload
            .fields
            .get("format")
            .map(String::as_str)
            .unwrap_or("mp3"),
    )?;

    ensure_ffmpeg(&state.db, false).await?;

    let title = format!(
        "FFmpeg Extract Audio ({}): {}",
        format.ext().to_uppercase(),
        upload.filename
    );
    let summary = serde_json::json!({
        "filename": upload.filename,
        "format": format,
    });
    let orig_name = upload.filename;
    let ext = upload.ext;
    let bytes = upload.bytes;

    let record = state
        .jobs
        .submit("ffmpeg_extract_audio", &title, summary, move |ctx| {
            run_extract_audio_job(ctx, orig_name, ext, bytes, format)
        })
        .await?;

    Ok(Json(record))
}

pub async fn ffmpeg_to_gif(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<Json<JobRecord>, AppError> {
    let upload = parse_media_multipart(multipart, &ALLOWED_VIDEO_MIMES).await?;

    let start_secs = parse_timestamp_secs(
        upload
            .fields
            .get("start")
            .map(String::as_str)
            .unwrap_or("0"),
    )?;
    let duration_secs = parse_f64_field(
        upload.fields.get("duration").map(String::as_str),
        5.0,
        "duration",
        0.5,
        30.0,
    )?;
    let fps = parse_u32_field(
        upload.fields.get("fps").map(String::as_str),
        15,
        "fps",
        5,
        30,
    )?;
    let width = parse_u32_field(
        upload.fields.get("width").map(String::as_str),
        480,
        "width",
        120,
        1280,
    )?;

    ensure_ffmpeg(&state.db, false).await?;

    let title = format!("FFmpeg Video to GIF: {}", upload.filename);
    let summary = serde_json::json!({
        "filename": upload.filename,
        "start_secs": start_secs,
        "duration_secs": duration_secs,
        "fps": fps,
        "width": width,
    });
    let orig_name = upload.filename;
    let ext = upload.ext;
    let bytes = upload.bytes;

    let record = state
        .jobs
        .submit("ffmpeg_to_gif", &title, summary, move |ctx| {
            run_to_gif_job(
                ctx,
                orig_name,
                ext,
                bytes,
                start_secs,
                duration_secs,
                fps,
                width,
            )
        })
        .await?;

    Ok(Json(record))
}

pub async fn ffmpeg_compress(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<Json<JobRecord>, AppError> {
    let upload = parse_media_multipart(multipart, &ALLOWED_VIDEO_MIMES).await?;
    let target_mb = parse_f64_field(
        upload.fields.get("target_mb").map(String::as_str),
        8.0,
        "target_mb",
        0.2,
        2048.0,
    )?;

    ensure_ffmpeg(&state.db, true).await?;

    let title = format!("FFmpeg Two-Pass ({target_mb:.1} MB): {}", upload.filename);
    let summary = serde_json::json!({
        "filename": upload.filename,
        "target_mb": target_mb,
    });
    let orig_name = upload.filename;
    let ext = upload.ext;
    let bytes = upload.bytes;

    let record = state
        .jobs
        .submit("ffmpeg_compress", &title, summary, move |ctx| {
            run_compress_job(ctx, orig_name, ext, bytes, target_mb)
        })
        .await?;

    Ok(Json(record))
}

pub async fn ffmpeg_sequence_to_mp4(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<Json<JobRecord>, AppError> {
    let upload = parse_media_multipart(multipart, &ALLOWED_ZIP_MIMES).await?;
    let fps = parse_u32_field(
        upload.fields.get("fps").map(String::as_str),
        24,
        "fps",
        1,
        120,
    )?;
    let crf = parse_u32_field(
        upload.fields.get("crf").map(String::as_str),
        18,
        "crf",
        0,
        51,
    )?;

    ensure_ffmpeg(&state.db, false).await?;

    let title = format!("FFmpeg PNG Sequence ({fps} fps): {}", upload.filename);
    let summary = serde_json::json!({
        "filename": upload.filename,
        "fps": fps,
        "crf": crf,
    });
    let orig_name = upload.filename;
    let bytes = upload.bytes;

    let record = state
        .jobs
        .submit("ffmpeg_sequence_to_mp4", &title, summary, move |ctx| {
            run_sequence_to_mp4_job(ctx, orig_name, bytes, fps, crf)
        })
        .await?;

    Ok(Json(record))
}

fn parse_f64_field(
    raw: Option<&str>,
    default: f64,
    field: &str,
    min: f64,
    max: f64,
) -> Result<f64, AppError> {
    let Some(val) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(default);
    };
    let parsed = val
        .parse::<f64>()
        .map_err(|_| AppError::Validation(format!("{field} must be a valid number")))?;
    if !parsed.is_finite() || parsed < min || parsed > max {
        return Err(AppError::Validation(format!(
            "{field} must be between {min} and {max}"
        )));
    }
    Ok(parsed)
}

fn parse_u32_field(
    raw: Option<&str>,
    default: u32,
    field: &str,
    min: u32,
    max: u32,
) -> Result<u32, AppError> {
    let Some(val) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(default);
    };
    let parsed = val
        .parse::<u32>()
        .map_err(|_| AppError::Validation(format!("{field} must be an integer")))?;
    if parsed < min || parsed > max {
        return Err(AppError::Validation(format!(
            "{field} must be between {min} and {max}"
        )));
    }
    Ok(parsed)
}
