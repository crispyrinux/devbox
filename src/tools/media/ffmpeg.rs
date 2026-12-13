use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;
use zip::ZipArchive;

use crate::error::AppError;
use crate::jobs::model::JobOutput;
use crate::jobs::runner::JobContext;

pub const ALLOWED_VIDEO_MIMES: [&str; 5] = [
    "video/mp4",
    "video/webm",
    "video/x-matroska",
    "video/quicktime",
    "video/x-msvideo",
];

pub const ALLOWED_MEDIA_MIMES: [&str; 12] = [
    "video/mp4",
    "video/webm",
    "video/x-matroska",
    "video/quicktime",
    "video/x-msvideo",
    "audio/mpeg",
    "audio/wav",
    "audio/x-wav",
    "audio/x-m4a",
    "audio/mp4",
    "audio/ogg",
    "audio/flac",
];

pub const ALLOWED_ZIP_MIMES: [&str; 1] = ["application/zip"];
pub const MAX_MEDIA_UPLOAD_BYTES: usize = 100 * 1024 * 1024;
pub const MAX_SEQUENCE_FRAMES: usize = 2000;
pub const MAX_SEQUENCE_EXTRACTED_BYTES: usize = 250 * 1024 * 1024;
const PNG_MAGIC: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioExtractFormat {
    Mp3,
    Wav,
    M4a,
}

impl AudioExtractFormat {
    pub fn from_form_str(raw: &str) -> Result<Self, AppError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "mp3" | "" => Ok(Self::Mp3),
            "wav" => Ok(Self::Wav),
            "m4a" => Ok(Self::M4a),
            other => Err(AppError::Validation(format!(
                "unsupported audio format '{other}'; expected mp3, wav, or m4a"
            ))),
        }
    }

    pub fn ext(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::Wav => "wav",
            Self::M4a => "m4a",
        }
    }

    pub fn mime(self) -> &'static str {
        match self {
            Self::Mp3 => "audio/mpeg",
            Self::Wav => "audio/wav",
            Self::M4a => "audio/mp4",
        }
    }
}

pub fn parse_timestamp_secs(raw: &str) -> Result<f64, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(
            "timestamp cannot be empty".to_string(),
        ));
    }

    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.is_empty() || parts.len() > 3 {
        return Err(AppError::Validation(format!(
            "invalid timestamp '{trimmed}'; expected SS, MM:SS, or HH:MM:SS"
        )));
    }

    let total_secs = match parts.as_slice() {
        [sec_str] => parse_nonneg_part(sec_str)?,
        [min_str, sec_str] => {
            let mins = parse_nonneg_u64(min_str)?;
            let secs = parse_nonneg_part(sec_str)?;
            if secs >= 60.0 {
                return Err(AppError::Validation(
                    "seconds must be < 60 in MM:SS format".to_string(),
                ));
            }
            (mins as f64) * 60.0 + secs
        }
        [hr_str, min_str, sec_str] => {
            let hrs = parse_nonneg_u64(hr_str)?;
            let mins = parse_nonneg_u64(min_str)?;
            let secs = parse_nonneg_part(sec_str)?;
            if mins >= 60 || secs >= 60.0 {
                return Err(AppError::Validation(
                    "minutes and seconds must be < 60 in HH:MM:SS format".to_string(),
                ));
            }
            (hrs as f64) * 3600.0 + (mins as f64) * 60.0 + secs
        }
        _ => unreachable!(),
    };

    if !total_secs.is_finite() || !(0.0..=86_400.0).contains(&total_secs) {
        return Err(AppError::Validation(
            "timestamp must be between 0 and 86400 seconds".to_string(),
        ));
    }

    Ok(total_secs)
}

fn parse_nonneg_u64(raw: &str) -> Result<u64, AppError> {
    if raw.is_empty() || !raw.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::Validation(format!(
            "invalid numeric time component '{raw}'"
        )));
    }
    raw.parse::<u64>()
        .map_err(|_| AppError::Validation(format!("time component out of range: '{raw}'")))
}

fn parse_nonneg_part(raw: &str) -> Result<f64, AppError> {
    if raw.is_empty() || raw.starts_with('-') || raw.starts_with('+') {
        return Err(AppError::Validation(format!(
            "invalid seconds component '{raw}'"
        )));
    }
    let val = raw
        .parse::<f64>()
        .map_err(|_| AppError::Validation(format!("invalid seconds component '{raw}'")))?;
    if !val.is_finite() || val < 0.0 {
        return Err(AppError::Validation(format!(
            "invalid seconds component '{raw}'"
        )));
    }
    Ok(val)
}

pub fn calculate_target_video_bitrate_kbps(
    duration_secs: f64,
    target_mb: f64,
) -> Result<(u32, u32), AppError> {
    if !duration_secs.is_finite() || duration_secs <= 0.1 {
        return Err(AppError::Validation(
            "media duration is too short for target size calculation".to_string(),
        ));
    }
    if !target_mb.is_finite() || !(0.2..=2048.0).contains(&target_mb) {
        return Err(AppError::Validation(
            "target_mb must be between 0.2 and 2048 MB".to_string(),
        ));
    }

    // Reserve ~5% for MP4 container muxing overhead.
    let usable_kbps = (target_mb * 1024.0 * 1024.0 * 8.0 * 0.95) / (duration_secs * 1000.0);
    let audio_kbps: u32 = if usable_kbps >= 320.0 {
        128
    } else if usable_kbps >= 180.0 {
        96
    } else {
        64
    };

    let video_kbps_f = usable_kbps - f64::from(audio_kbps);
    if video_kbps_f < 50.0 {
        return Err(AppError::Validation(format!(
            "target {target_mb:.1} MB is too small for a {duration_secs:.1}s video (video bitrate drops below 50 kbps)"
        )));
    }

    let video_kbps = (video_kbps_f.floor() as u32).clamp(50, 50_000);
    Ok((video_kbps, audio_kbps))
}

pub fn parse_ffmpeg_progress_us(line: &str) -> Option<u64> {
    let trimmed = line.trim();
    if let Some(raw) = trimmed.strip_prefix("out_time_us=") {
        if let Ok(us) = raw.trim().parse::<i64>() {
            if us >= 0 {
                return Some(us as u64);
            }
        }
    }
    if let Some(raw) = trimmed.strip_prefix("out_time_ms=") {
        if let Ok(ms_or_us) = raw.trim().parse::<i64>() {
            if ms_or_us >= 0 {
                return Some(ms_or_us as u64);
            }
        }
    }
    None
}

pub fn sanitize_stem(filename: &str, fallback: &str) -> String {
    let raw_stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(fallback);

    let mut clean = String::with_capacity(raw_stem.len().min(64));
    for ch in raw_stem.chars() {
        if clean.len() >= 64 {
            break;
        }
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            clean.push(ch);
        } else if !clean.ends_with('_') {
            clean.push('_');
        }
    }
    let trimmed = clean.trim_matches('_');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn extract_png_sequence_zip(zip_bytes: &[u8], dest_dir: &Path) -> Result<usize, AppError> {
    std::fs::create_dir_all(dest_dir)?;

    let mut archive = ZipArchive::new(Cursor::new(zip_bytes))
        .map_err(|err| AppError::Validation(format!("invalid ZIP archive: {err}")))?;

    let mut frames: Vec<(String, Vec<u8>)> = Vec::new();
    let mut total_extracted: usize = 0;

    for idx in 0..archive.len() {
        let mut entry = archive
            .by_index(idx)
            .map_err(|err| AppError::Validation(format!("corrupt ZIP entry: {err}")))?;

        if entry.is_dir() {
            continue;
        }

        let Some(enclosed) = entry.enclosed_name() else {
            return Err(AppError::Validation(
                "ZIP archive contains unsafe relative path traversal".to_string(),
            ));
        };
        let normalized = enclosed.to_string_lossy().replace('\\', "/");
        if normalized.starts_with("__MACOSX/") || normalized.contains("/.") {
            continue;
        }

        let is_png_ext = enclosed
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("png"))
            .unwrap_or(false);
        if !is_png_ext {
            return Err(AppError::Validation(format!(
                "ZIP entry '{normalized}' is not a .png frame"
            )));
        }

        if frames.len() >= MAX_SEQUENCE_FRAMES {
            return Err(AppError::Validation(format!(
                "PNG sequence exceeds maximum of {MAX_SEQUENCE_FRAMES} frames"
            )));
        }

        let remaining = MAX_SEQUENCE_EXTRACTED_BYTES.saturating_sub(total_extracted);
        let mut buf = Vec::new();
        entry
            .by_ref()
            .take((remaining + 1) as u64)
            .read_to_end(&mut buf)?;

        total_extracted = total_extracted.saturating_add(buf.len());
        if total_extracted > MAX_SEQUENCE_EXTRACTED_BYTES {
            return Err(AppError::Validation(format!(
                "extracted PNG frames exceed {} MiB limit",
                MAX_SEQUENCE_EXTRACTED_BYTES / (1024 * 1024)
            )));
        }

        if buf.len() < PNG_MAGIC.len() || &buf[..PNG_MAGIC.len()] != PNG_MAGIC {
            return Err(AppError::Validation(format!(
                "ZIP entry '{normalized}' failed PNG magic signature check"
            )));
        }

        frames.push((normalized, buf));
    }

    if frames.len() < 2 {
        return Err(AppError::Validation(
            "PNG sequence ZIP must contain at least 2 valid PNG frames".to_string(),
        ));
    }

    frames.sort_by(|a, b| a.0.cmp(&b.0));

    for (idx, (_, bytes)) in frames.iter().enumerate() {
        let frame_path = dest_dir.join(format!("frame_{:06}.png", idx + 1));
        std::fs::write(frame_path, bytes)?;
    }

    Ok(frames.len())
}

pub fn build_trim_args(
    input: &Path,
    output: &Path,
    start_secs: f64,
    end_secs: f64,
    precise: bool,
) -> Vec<String> {
    let duration = (end_secs - start_secs).max(0.05);
    let mut args = vec![
        "-ss".to_string(),
        format!("{start_secs:.3}"),
        "-i".to_string(),
        input.to_string_lossy().into_owned(),
        "-t".to_string(),
        format!("{duration:.3}"),
    ];
    if precise {
        args.extend([
            "-c:v".to_string(),
            "libx264".to_string(),
            "-preset".to_string(),
            "medium".to_string(),
            "-crf".to_string(),
            "21".to_string(),
            "-c:a".to_string(),
            "aac".to_string(),
            "-b:a".to_string(),
            "160k".to_string(),
            "-movflags".to_string(),
            "+faststart".to_string(),
        ]);
    } else {
        args.extend([
            "-c".to_string(),
            "copy".to_string(),
            "-movflags".to_string(),
            "+faststart".to_string(),
        ]);
    }
    args.push(output.to_string_lossy().into_owned());
    args
}

pub fn build_extract_audio_args(
    input: &Path,
    output: &Path,
    format: AudioExtractFormat,
) -> Vec<String> {
    let mut args = vec![
        "-i".to_string(),
        input.to_string_lossy().into_owned(),
        "-vn".to_string(),
    ];
    match format {
        AudioExtractFormat::Mp3 => {
            args.extend([
                "-c:a".to_string(),
                "libmp3lame".to_string(),
                "-q:a".to_string(),
                "2".to_string(),
            ]);
        }
        AudioExtractFormat::Wav => {
            args.extend(["-c:a".to_string(), "pcm_s16le".to_string()]);
        }
        AudioExtractFormat::M4a => {
            args.extend([
                "-c:a".to_string(),
                "aac".to_string(),
                "-b:a".to_string(),
                "192k".to_string(),
            ]);
        }
    }
    args.push(output.to_string_lossy().into_owned());
    args
}

pub fn build_gif_palette_args(
    input: &Path,
    palette: &Path,
    start_secs: f64,
    duration_secs: f64,
    fps: u32,
    width: u32,
) -> Vec<String> {
    vec![
        "-ss".to_string(),
        format!("{start_secs:.3}"),
        "-t".to_string(),
        format!("{duration_secs:.3}"),
        "-i".to_string(),
        input.to_string_lossy().into_owned(),
        "-vf".to_string(),
        format!("fps={fps},scale={width}:-1:flags=lanczos,palettegen"),
        palette.to_string_lossy().into_owned(),
    ]
}

pub fn build_gif_render_args(
    input: &Path,
    palette: &Path,
    output: &Path,
    start_secs: f64,
    duration_secs: f64,
    fps: u32,
    width: u32,
) -> Vec<String> {
    vec![
        "-ss".to_string(),
        format!("{start_secs:.3}"),
        "-t".to_string(),
        format!("{duration_secs:.3}"),
        "-i".to_string(),
        input.to_string_lossy().into_owned(),
        "-i".to_string(),
        palette.to_string_lossy().into_owned(),
        "-lavfi".to_string(),
        format!("fps={fps},scale={width}:-1:flags=lanczos[x];[x][1:v]paletteuse"),
        output.to_string_lossy().into_owned(),
    ]
}

pub fn build_compress_pass_args(
    input: &Path,
    output: &Path,
    pass_log: &Path,
    video_kbps: u32,
    audio_kbps: u32,
    pass: u8,
) -> Vec<String> {
    let mut args = vec![
        "-i".to_string(),
        input.to_string_lossy().into_owned(),
        "-c:v".to_string(),
        "libx264".to_string(),
        "-b:v".to_string(),
        format!("{video_kbps}k"),
        "-pass".to_string(),
        pass.to_string(),
        "-passlogfile".to_string(),
        pass_log.to_string_lossy().into_owned(),
    ];

    if pass == 1 {
        let null_sink = if cfg!(windows) { "NUL" } else { "/dev/null" };
        args.extend([
            "-an".to_string(),
            "-f".to_string(),
            "mp4".to_string(),
            null_sink.to_string(),
        ]);
    } else {
        args.extend([
            "-c:a".to_string(),
            "aac".to_string(),
            "-b:a".to_string(),
            format!("{audio_kbps}k"),
            "-movflags".to_string(),
            "+faststart".to_string(),
            output.to_string_lossy().into_owned(),
        ]);
    }
    args
}

pub fn build_sequence_mp4_args(
    frames_pattern: &Path,
    output: &Path,
    fps: u32,
    crf: u32,
) -> Vec<String> {
    vec![
        "-framerate".to_string(),
        fps.to_string(),
        "-i".to_string(),
        frames_pattern.to_string_lossy().into_owned(),
        "-c:v".to_string(),
        "libx264".to_string(),
        "-pix_fmt".to_string(),
        "yuv420p".to_string(),
        "-crf".to_string(),
        crf.to_string(),
        "-movflags".to_string(),
        "+faststart".to_string(),
        output.to_string_lossy().into_owned(),
    ]
}

pub async fn probe_duration_secs(input: &Path) -> Result<f64, AppError> {
    let fut = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(input)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .output();

    let output = tokio::time::timeout(Duration::from_secs(15), fut)
        .await
        .map_err(|_| AppError::External("ffprobe duration lookup timed out".to_string()))?
        .map_err(|err| AppError::External(format!("failed to start ffprobe: {err}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::External(format!(
            "ffprobe failed reading duration: {}",
            stderr.trim()
        )));
    }

    let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let duration = raw
        .parse::<f64>()
        .map_err(|_| AppError::External(format!("could not parse ffprobe duration '{raw}'")))?;
    if !duration.is_finite() || duration <= 0.0 {
        return Err(AppError::Validation(
            "media file has zero or unknown duration".to_string(),
        ));
    }
    Ok(duration)
}

async fn run_ffmpeg_step(
    ctx: &JobContext,
    args: &[String],
    expected_duration_secs: Option<f64>,
    pct_start: u8,
    pct_end: u8,
    stage: &str,
) -> Result<bool, AppError> {
    ctx.report_progress(pct_start, stage).await?;

    let mut full_args = vec![
        "-y".to_string(),
        "-nostats".to_string(),
        "-progress".to_string(),
        "pipe:1".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
    ];
    full_args.extend(args.iter().cloned());

    let mut child = Command::new("ffmpeg")
        .args(&full_args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| AppError::External(format!("failed to start ffmpeg: {err}")))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| AppError::Internal("ffmpeg stdout pipe missing".to_string()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| AppError::Internal("ffmpeg stderr pipe missing".to_string()))?;

    let stderr_task = tokio::spawn(async move {
        let mut buf = String::new();
        let mut reader = BufReader::new(stderr).take(16 * 1024);
        let _ = reader.read_to_string(&mut buf).await;
        buf
    });

    let mut lines = BufReader::new(stdout).lines();
    let mut last_pct = pct_start;

    loop {
        tokio::select! {
            _ = ctx.cancel_token.cancelled() => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                return Ok(false);
            }
            next_line = lines.next_line() => {
                match next_line {
                    Ok(Some(line)) => {
                        if let (Some(out_us), Some(total_secs)) =
                            (parse_ffmpeg_progress_us(&line), expected_duration_secs)
                        {
                            if total_secs > 0.0 {
                                let ratio = ((out_us as f64) / (total_secs * 1_000_000.0)).clamp(0.0, 1.0);
                                let span = f64::from(pct_end.saturating_sub(pct_start));
                                let mapped = pct_start + (ratio * span).round() as u8;
                                if mapped > last_pct {
                                    last_pct = mapped;
                                    let _ = ctx.report_progress(mapped, stage).await;
                                }
                            }
                        }
                    }
                    Ok(None) => break,
                    Err(err) => {
                        let _ = child.kill().await;
                        return Err(AppError::External(format!("failed reading ffmpeg progress: {err}")));
                    }
                }
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|err| AppError::External(format!("failed waiting on ffmpeg: {err}")))?;
    let stderr_text = stderr_task.await.unwrap_or_default();

    if ctx.cancel_token.is_cancelled() {
        return Ok(false);
    }

    if !status.success() {
        let snippet: String = stderr_text.trim().chars().take(280).collect();
        return Err(AppError::External(format!(
            "ffmpeg exited with {}: {}",
            status,
            if snippet.is_empty() {
                "unknown error".to_string()
            } else {
                snippet
            }
        )));
    }

    Ok(true)
}

async fn write_job_input(work_dir: &Path, ext: &str, bytes: &[u8]) -> Result<PathBuf, AppError> {
    let input_path = work_dir.join(format!("input.{ext}"));
    tokio::fs::write(&input_path, bytes).await?;
    Ok(input_path)
}

async fn remove_if_exists(path: &Path) {
    let _ = tokio::fs::remove_file(path).await;
}

pub async fn run_trim_job(
    ctx: JobContext,
    original_name: String,
    input_ext: &'static str,
    input_bytes: Vec<u8>,
    start_secs: f64,
    end_secs: f64,
    precise: bool,
) -> Result<Option<JobOutput>, AppError> {
    let input_path = write_job_input(&ctx.work_dir, input_ext, &input_bytes).await?;
    drop(input_bytes);

    let out_ext = if precise { "mp4" } else { input_ext };
    let out_path = ctx.work_dir.join(format!("trimmed.{out_ext}"));
    let args = build_trim_args(&input_path, &out_path, start_secs, end_secs, precise);
    let expected = (end_secs - start_secs).max(0.5);

    if !run_ffmpeg_step(&ctx, &args, Some(expected), 5, 95, "Trimming media...").await? {
        return Ok(None);
    }
    remove_if_exists(&input_path).await;

    let stem = sanitize_stem(&original_name, "trimmed");
    let mime = if out_ext == "mp4" {
        "video/mp4"
    } else {
        "application/octet-stream"
    };
    Ok(Some(JobOutput {
        path: out_path,
        filename: format!("{stem}-trimmed.{out_ext}"),
        mime: mime.to_string(),
    }))
}

pub async fn run_extract_audio_job(
    ctx: JobContext,
    original_name: String,
    input_ext: &'static str,
    input_bytes: Vec<u8>,
    format: AudioExtractFormat,
) -> Result<Option<JobOutput>, AppError> {
    let input_path = write_job_input(&ctx.work_dir, input_ext, &input_bytes).await?;
    drop(input_bytes);

    let duration = probe_duration_secs(&input_path).await.ok();
    let out_path = ctx.work_dir.join(format!("audio.{}", format.ext()));
    let args = build_extract_audio_args(&input_path, &out_path, format);

    if !run_ffmpeg_step(&ctx, &args, duration, 5, 95, "Extracting audio track...").await? {
        return Ok(None);
    }
    remove_if_exists(&input_path).await;

    let stem = sanitize_stem(&original_name, "audio");
    Ok(Some(JobOutput {
        path: out_path,
        filename: format!("{stem}.{}", format.ext()),
        mime: format.mime().to_string(),
    }))
}

#[allow(clippy::too_many_arguments)]
pub async fn run_to_gif_job(
    ctx: JobContext,
    original_name: String,
    input_ext: &'static str,
    input_bytes: Vec<u8>,
    start_secs: f64,
    duration_secs: f64,
    fps: u32,
    width: u32,
) -> Result<Option<JobOutput>, AppError> {
    let input_path = write_job_input(&ctx.work_dir, input_ext, &input_bytes).await?;
    drop(input_bytes);

    let palette_path = ctx.work_dir.join("palette.png");
    let out_path = ctx.work_dir.join("clip.gif");

    let palette_args = build_gif_palette_args(
        &input_path,
        &palette_path,
        start_secs,
        duration_secs,
        fps,
        width,
    );
    if !run_ffmpeg_step(
        &ctx,
        &palette_args,
        Some(duration_secs),
        5,
        45,
        "Generating optimized GIF palette...",
    )
    .await?
    {
        return Ok(None);
    }

    let render_args = build_gif_render_args(
        &input_path,
        &palette_path,
        &out_path,
        start_secs,
        duration_secs,
        fps,
        width,
    );
    if !run_ffmpeg_step(
        &ctx,
        &render_args,
        Some(duration_secs),
        46,
        96,
        "Encoding GIF with palette...",
    )
    .await?
    {
        return Ok(None);
    }

    remove_if_exists(&input_path).await;
    remove_if_exists(&palette_path).await;

    let stem = sanitize_stem(&original_name, "clip");
    Ok(Some(JobOutput {
        path: out_path,
        filename: format!("{stem}.gif"),
        mime: "image/gif".to_string(),
    }))
}

pub async fn run_compress_job(
    ctx: JobContext,
    original_name: String,
    input_ext: &'static str,
    input_bytes: Vec<u8>,
    target_mb: f64,
) -> Result<Option<JobOutput>, AppError> {
    let input_path = write_job_input(&ctx.work_dir, input_ext, &input_bytes).await?;
    drop(input_bytes);

    ctx.report_progress(3, "Inspecting duration via ffprobe...")
        .await?;
    let duration_secs = probe_duration_secs(&input_path).await?;
    let (video_kbps, audio_kbps) = calculate_target_video_bitrate_kbps(duration_secs, target_mb)?;

    let pass_log = ctx.work_dir.join("ffmpeg2pass");
    let out_path = ctx.work_dir.join("compressed.mp4");

    let pass1_args =
        build_compress_pass_args(&input_path, &out_path, &pass_log, video_kbps, audio_kbps, 1);
    if !run_ffmpeg_step(
        &ctx,
        &pass1_args,
        Some(duration_secs),
        5,
        48,
        &format!("Two-pass analysis (target {video_kbps} kbps video)..."),
    )
    .await?
    {
        return Ok(None);
    }

    let pass2_args =
        build_compress_pass_args(&input_path, &out_path, &pass_log, video_kbps, audio_kbps, 2);
    if !run_ffmpeg_step(
        &ctx,
        &pass2_args,
        Some(duration_secs),
        50,
        96,
        &format!("Two-pass final encode ({video_kbps} kbps)..."),
    )
    .await?
    {
        return Ok(None);
    }

    remove_if_exists(&input_path).await;

    let stem = sanitize_stem(&original_name, "compressed");
    Ok(Some(JobOutput {
        path: out_path,
        filename: format!("{stem}-compressed.mp4"),
        mime: "video/mp4".to_string(),
    }))
}

pub async fn run_sequence_to_mp4_job(
    ctx: JobContext,
    original_name: String,
    zip_bytes: Vec<u8>,
    fps: u32,
    crf: u32,
) -> Result<Option<JobOutput>, AppError> {
    ctx.report_progress(5, "Validating and extracting PNG frames...")
        .await?;

    let frames_dir = ctx.work_dir.join("frames");
    let frames_dir_clone = frames_dir.clone();
    let frame_count = tokio::task::spawn_blocking(move || {
        extract_png_sequence_zip(&zip_bytes, &frames_dir_clone)
    })
    .await
    .map_err(|err| AppError::Internal(format!("zip extraction task panicked: {err}")))??;

    let pattern = frames_dir.join("frame_%06d.png");
    let out_path = ctx.work_dir.join("sequence.mp4");
    let expected_secs = (frame_count as f64) / f64::from(fps.max(1));
    let args = build_sequence_mp4_args(&pattern, &out_path, fps, crf);

    if !run_ffmpeg_step(
        &ctx,
        &args,
        Some(expected_secs),
        20,
        96,
        &format!("Rendering {frame_count} PNG frames at {fps} fps..."),
    )
    .await?
    {
        return Ok(None);
    }

    let _ = tokio::fs::remove_dir_all(&frames_dir).await;

    let stem = sanitize_stem(&original_name, "sequence");
    Ok(Some(JobOutput {
        path: out_path,
        filename: format!("{stem}.mp4"),
        mime: "video/mp4".to_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    #[test]
    fn parse_timestamp_accepts_hms_ms_and_seconds_and_rejects_bad_inputs() {
        assert!((parse_timestamp_secs("12.5").expect("seconds") - 12.5).abs() < 1e-6);
        assert!((parse_timestamp_secs("01:30").expect("mm:ss") - 90.0).abs() < 1e-6);
        assert!((parse_timestamp_secs("01:02:03.500").expect("hh:mm:ss") - 3723.5).abs() < 1e-6);

        assert!(parse_timestamp_secs("").is_err());
        assert!(parse_timestamp_secs("-5").is_err());
        assert!(parse_timestamp_secs("01:75").is_err());
        assert!(parse_timestamp_secs("1:2:3:4").is_err());
        assert!(parse_timestamp_secs("abc").is_err());
    }

    #[test]
    fn calculate_target_video_bitrate_handles_normal_and_impossible_targets() {
        let (v, a) = calculate_target_video_bitrate_kbps(60.0, 10.0).expect("10MB for 60s");
        assert!(v > 1000 && a == 128);

        let too_tiny = calculate_target_video_bitrate_kbps(3600.0, 1.0);
        assert!(matches!(too_tiny, Err(AppError::Validation(_))));
    }

    #[test]
    fn parse_ffmpeg_progress_extracts_microseconds() {
        assert_eq!(
            parse_ffmpeg_progress_us("out_time_us=12500000"),
            Some(12_500_000)
        );
        assert_eq!(parse_ffmpeg_progress_us("out_time_us=N/A"), None);
        assert_eq!(parse_ffmpeg_progress_us("frame=42"), None);
    }

    #[test]
    fn extract_png_sequence_validates_zip_and_rejects_non_png_or_traversal() {
        let tmp = tempfile::tempdir().expect("tempdir");

        // Build valid 2-frame PNG zip
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut zw = ZipWriter::new(&mut cursor);
            let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
            zw.start_file("frame_002.png", opts).expect("entry 1");
            zw.write_all(PNG_MAGIC).expect("magic 1");
            zw.start_file("frame_001.png", opts).expect("entry 2");
            zw.write_all(PNG_MAGIC).expect("magic 2");
            zw.finish().expect("finish zip");
        }

        let count = extract_png_sequence_zip(&cursor.into_inner(), &tmp.path().join("frames"))
            .expect("valid png sequence zip");
        assert_eq!(count, 2);
        assert!(tmp.path().join("frames").join("frame_000001.png").is_file());
        assert!(tmp.path().join("frames").join("frame_000002.png").is_file());

        // Reject spoofed non-PNG payload inside ZIP
        let mut bad_cursor = Cursor::new(Vec::new());
        {
            let mut zw = ZipWriter::new(&mut bad_cursor);
            let opts = SimpleFileOptions::default();
            zw.start_file("frame_001.png", opts).expect("bad entry");
            zw.write_all(b"not actually png bytes").expect("bad data");
            zw.finish().expect("finish bad zip");
        }
        let err = extract_png_sequence_zip(&bad_cursor.into_inner(), &tmp.path().join("bad"));
        assert!(matches!(err, Err(AppError::Validation(_))));
    }

    #[test]
    fn ffmpeg_arg_builders_are_strictly_numeric_and_safe() {
        let in_p = Path::new("in.mp4");
        let out_p = Path::new("out.mp4");
        let trim = build_trim_args(in_p, out_p, 2.0, 7.5, false);
        assert!(trim.contains(&"copy".to_string()));
        assert!(trim.contains(&"5.500".to_string()));

        let pass2 = build_compress_pass_args(in_p, out_p, Path::new("log"), 900, 128, 2);
        assert!(pass2.contains(&"900k".to_string()));
        assert!(pass2.contains(&"128k".to_string()));
        assert!(pass2.contains(&"2".to_string()));
    }
}
