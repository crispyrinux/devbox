use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;
use url::Url;

use crate::error::AppError;
use crate::jobs::model::JobOutput;
use crate::jobs::runner::JobContext;
use crate::system::cli_paths::{resolve_cli, ResolvedCommand};
use crate::system::probe::probe_resolved_version;

const INSTALL_HINT: &str = "winget install yt-dlp.yt-dlp Gyan.FFmpeg";
const ALLOWED_YOUTUBE_HOSTS: &[&str] = &[
    "youtube.com",
    "www.youtube.com",
    "m.youtube.com",
    "music.youtube.com",
    "youtu.be",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum YoutubeDownloadMode {
    Mp4Best,
    #[serde(rename = "mp4_1080")]
    Mp41080,
    #[serde(rename = "mp4_720")]
    Mp4720,
    Mp3Audio,
}

impl YoutubeDownloadMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mp4Best => "MP4 Best Quality",
            Self::Mp41080 => "MP4 1080p",
            Self::Mp4720 => "MP4 720p",
            Self::Mp3Audio => "MP3 Audio",
        }
    }

    pub fn expected_ext(self) -> &'static str {
        match self {
            Self::Mp3Audio => "mp3",
            Self::Mp4Best | Self::Mp41080 | Self::Mp4720 => "mp4",
        }
    }

    pub fn expected_mime(self) -> &'static str {
        match self {
            Self::Mp3Audio => "audio/mpeg",
            Self::Mp4Best | Self::Mp41080 | Self::Mp4720 => "video/mp4",
        }
    }

    pub fn requires_ffmpeg(self) -> bool {
        true
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct MediaCapabilities {
    pub yt_dlp_available: bool,
    pub yt_dlp_version: Option<String>,
    pub ffmpeg_available: bool,
    pub ffmpeg_version: Option<String>,
    pub ffprobe_available: bool,
    pub install_hint: &'static str,
}

#[derive(Debug, Deserialize)]
pub struct YoutubeInfoRequest {
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct YoutubeVideoInfo {
    pub id: String,
    pub title: String,
    pub uploader: Option<String>,
    pub duration_secs: Option<u64>,
    pub thumbnail_url: Option<String>,
    pub webpage_url: String,
}

#[derive(Debug, Deserialize)]
pub struct YoutubeDownloadRequest {
    pub url: String,
    pub mode: YoutubeDownloadMode,
    pub title_hint: Option<String>,
}

pub fn validate_youtube_url(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(
            "YouTube URL cannot be empty.".to_string(),
        ));
    }
    if trimmed.len() > 512 || trimmed.chars().any(char::is_control) {
        return Err(AppError::Validation(
            "YouTube URL exceeds length limit or contains control characters.".to_string(),
        ));
    }

    let parsed =
        Url::parse(trimmed).map_err(|err| AppError::Validation(format!("invalid URL: {err}")))?;

    if parsed.scheme() != "https" {
        return Err(AppError::Validation(
            "only https:// YouTube URLs are allowed.".to_string(),
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::Validation(
            "URLs with embedded credentials are not allowed.".to_string(),
        ));
    }

    let host = parsed
        .host_str()
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| AppError::Validation("URL must include a valid host.".to_string()))?;

    if !ALLOWED_YOUTUBE_HOSTS.contains(&host.as_str()) {
        return Err(AppError::Validation(format!(
            "unsupported host '{host}'; only youtube.com and youtu.be URLs are allowed."
        )));
    }

    let path = parsed.path().trim_end_matches('/');
    let valid_path = if host == "youtu.be" {
        let seg = path.trim_start_matches('/');
        !seg.is_empty() && !seg.contains('/')
    } else if path == "/watch" {
        parsed
            .query_pairs()
            .any(|(k, v)| k == "v" && !v.trim().is_empty())
    } else {
        path.starts_with("/shorts/") || path.starts_with("/live/") || path.starts_with("/embed/")
    };

    if !valid_path {
        return Err(AppError::Validation(
            "URL must point to a valid YouTube video (/watch?v=..., /shorts/..., /live/..., or youtu.be/...)."
                .to_string(),
        ));
    }

    Ok(trimmed.to_string())
}

pub fn build_info_args(url: &str) -> Vec<String> {
    vec![
        "--dump-json".to_string(),
        "--no-playlist".to_string(),
        "--no-warnings".to_string(),
        "--".to_string(),
        url.to_string(),
    ]
}

pub fn build_download_args(
    url: &str,
    mode: YoutubeDownloadMode,
    output_template: &str,
) -> Vec<String> {
    let mut args = vec![
        "--no-playlist".to_string(),
        "--no-warnings".to_string(),
        "--newline".to_string(),
        "--progress-template".to_string(),
        "download:DEVBOX_PROGRESS:%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s"
            .to_string(),
    ];

    match mode {
        YoutubeDownloadMode::Mp4Best => {
            args.extend([
                "-f".to_string(),
                "bv*[ext=mp4]+ba[ext=m4a]/b[ext=mp4]/bv*+ba/b".to_string(),
                "--merge-output-format".to_string(),
                "mp4".to_string(),
            ]);
        }
        YoutubeDownloadMode::Mp41080 => {
            args.extend([
                "-f".to_string(),
                "bv*[height<=1080][ext=mp4]+ba[ext=m4a]/b[height<=1080][ext=mp4]/bv*[height<=1080]+ba/b"
                    .to_string(),
                "--merge-output-format".to_string(),
                "mp4".to_string(),
            ]);
        }
        YoutubeDownloadMode::Mp4720 => {
            args.extend([
                "-f".to_string(),
                "bv*[height<=720][ext=mp4]+ba[ext=m4a]/b[height<=720][ext=mp4]/bv*[height<=720]+ba/b"
                    .to_string(),
                "--merge-output-format".to_string(),
                "mp4".to_string(),
            ]);
        }
        YoutubeDownloadMode::Mp3Audio => {
            args.extend([
                "-x".to_string(),
                "--audio-format".to_string(),
                "mp3".to_string(),
                "--audio-quality".to_string(),
                "0".to_string(),
            ]);
        }
    }

    args.extend([
        "-o".to_string(),
        output_template.to_string(),
        "--".to_string(),
        url.to_string(),
    ]);

    args
}

pub fn parse_yt_dlp_progress(line: &str) -> Option<(u8, String)> {
    let trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix("DEVBOX_PROGRESS:") {
        let mut parts = rest.split('|');
        let pct_str = parts.next()?.trim().trim_end_matches('%').trim();
        let pct_val = pct_str.parse::<f32>().ok()?;
        let clamped = pct_val.round().clamp(0.0, 95.0) as u8;
        let speed = parts.next().unwrap_or("").trim();
        let eta = parts.next().unwrap_or("").trim();

        let mut msg = format!("Downloading media ({clamped}%)");
        if !speed.is_empty() && speed != "NA" && !speed.eq_ignore_ascii_case("unknown") {
            msg.push_str(&format!(" | {speed}"));
        }
        if !eta.is_empty() && eta != "NA" && !eta.eq_ignore_ascii_case("unknown") {
            msg.push_str(&format!(" | ETA {eta}"));
        }
        return Some((clamped, msg));
    }

    if trimmed.contains("[Merger]")
        || trimmed.contains("[ExtractAudio]")
        || trimmed.contains("[VideoRemuxer]")
    {
        return Some((96, "Merging / transcoding media with ffmpeg...".to_string()));
    }

    if trimmed.starts_with("[download]") {
        for token in trimmed.split_whitespace() {
            if let Some(num_raw) = token.strip_suffix('%') {
                if let Ok(pct_val) = num_raw.parse::<f32>() {
                    let clamped = pct_val.round().clamp(0.0, 95.0) as u8;
                    return Some((clamped, format!("Downloading media ({clamped}%)")));
                }
            }
        }
    }

    None
}

pub fn sanitize_download_filename(title: &str, ext: &str) -> String {
    let mut clean = String::with_capacity(title.len().min(80));
    for ch in title.chars() {
        if clean.len() >= 80 {
            break;
        }
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | ' ') {
            clean.push(ch);
        } else if matches!(
            ch,
            '.' | '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
        ) && !clean.ends_with('_')
        {
            clean.push('_');
        }
    }

    let trimmed = clean.trim().trim_matches('_').trim();
    let stem = if trimmed.is_empty() {
        "youtube-media"
    } else {
        trimmed
    };
    format!("{stem}.{ext}")
}

pub async fn probe_media_capabilities(db: &SqlitePool) -> MediaCapabilities {
    let (yt_cmd, ff_cmd) = tokio::join!(resolve_cli(db, "yt-dlp"), resolve_cli(db, "ffmpeg"));
    let (yt_ver, ff_ver, fp_ver) = tokio::join!(
        probe_resolved_version(&yt_cmd, &["--version"]),
        probe_resolved_version(&ff_cmd, &["-version"]),
        probe_binary("ffprobe", &["-version"]),
    );

    MediaCapabilities {
        yt_dlp_available: yt_ver.is_some(),
        yt_dlp_version: yt_ver,
        ffmpeg_available: ff_ver.is_some(),
        ffmpeg_version: ff_ver,
        ffprobe_available: fp_ver.is_some(),
        install_hint: INSTALL_HINT,
    }
}

async fn probe_binary(bin: &str, args: &[&str]) -> Option<String> {
    let fut = Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();

    let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(3), fut).await else {
        return None;
    };
    if !output.status.success() {
        return None;
    }
    let first_line = String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    first_line
}

pub async fn fetch_youtube_info(db: &SqlitePool, url: &str) -> Result<YoutubeVideoInfo, AppError> {
    let clean_url = validate_youtube_url(url)?;
    let yt_cmd = resolve_cli(db, "yt-dlp").await;
    if probe_resolved_version(&yt_cmd, &["--version"])
        .await
        .is_none()
    {
        return Err(AppError::External(format!(
            "yt-dlp is not installed on this machine. Install it with: {INSTALL_HINT} or configure its local path in System & Tools."
        )));
    }

    let args = build_info_args(&clean_url);
    let mut cmd = yt_cmd.to_tokio_command();
    let fut = cmd
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .output();

    let output = tokio::time::timeout(Duration::from_secs(25), fut)
        .await
        .map_err(|_| AppError::External("yt-dlp metadata lookup timed out after 25s".to_string()))?
        .map_err(|err| AppError::External(format!("failed to execute yt-dlp: {err}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail: String = stderr.trim().chars().take(240).collect();
        return Err(AppError::External(format!(
            "yt-dlp metadata lookup failed: {detail}"
        )));
    }

    let parsed: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|err| AppError::External(format!("invalid JSON from yt-dlp: {err}")))?;

    let id = parsed
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();
    let title = parsed
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Untitled YouTube Video")
        .to_string();
    let uploader = parsed
        .get("uploader")
        .or_else(|| parsed.get("channel"))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let duration_secs = parsed.get("duration").and_then(|v| v.as_u64());
    let thumbnail_url = parsed
        .get("thumbnail")
        .and_then(|v| v.as_str())
        .filter(|s| s.starts_with("https://"))
        .map(str::to_string);
    let webpage_url = parsed
        .get("webpage_url")
        .and_then(|v| v.as_str())
        .filter(|s| s.starts_with("https://"))
        .unwrap_or(&clean_url)
        .to_string();

    Ok(YoutubeVideoInfo {
        id,
        title,
        uploader,
        duration_secs,
        thumbnail_url,
        webpage_url,
    })
}

pub async fn run_youtube_download_job(
    ctx: JobContext,
    yt_cmd: ResolvedCommand,
    url: String,
    mode: YoutubeDownloadMode,
    title_hint: Option<String>,
) -> Result<Option<JobOutput>, AppError> {
    ctx.report_progress(1, format!("Starting yt-dlp ({})...", mode.label()))
        .await?;

    let output_template = ctx.work_dir.join("output.%(ext)s");
    let template_str = output_template.to_string_lossy().into_owned();
    let args = build_download_args(&url, mode, &template_str);

    let mut cmd = yt_cmd.to_tokio_command();
    let mut child = cmd
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| AppError::External(format!("failed to start yt-dlp: {err}")))?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| AppError::Internal("yt-dlp stdout pipe missing".to_string()))?;
    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| AppError::Internal("yt-dlp stderr pipe missing".to_string()))?;

    let stderr_task = tokio::spawn(async move {
        let mut buf = String::new();
        let mut reader = BufReader::new(stderr).take(16 * 1024);
        let _ = reader.read_to_string(&mut buf).await;
        buf
    });

    let mut lines = BufReader::new(stdout).lines();
    let mut last_pct: u8 = 1;

    loop {
        tokio::select! {
            _ = ctx.cancel_token.cancelled() => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                return Ok(None);
            }
            next_line = lines.next_line() => {
                match next_line {
                    Ok(Some(line)) => {
                        if let Some((pct, msg)) = parse_yt_dlp_progress(&line) {
                            let monotonic_pct = pct.max(last_pct);
                            last_pct = monotonic_pct;
                            let _ = ctx.report_progress(monotonic_pct, msg).await;
                        }
                    }
                    Ok(None) => break,
                    Err(err) => {
                        let _ = child.kill().await;
                        return Err(AppError::External(format!("failed reading yt-dlp progress: {err}")));
                    }
                }
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|err| AppError::External(format!("failed waiting on yt-dlp: {err}")))?;
    let stderr_text = stderr_task.await.unwrap_or_default();

    if ctx.cancel_token.is_cancelled() {
        return Ok(None);
    }

    if !status.success() {
        let snippet: String = stderr_text.trim().chars().take(280).collect();
        return Err(AppError::External(format!(
            "yt-dlp exited with {}: {}",
            status,
            if snippet.is_empty() {
                "unknown error".to_string()
            } else {
                snippet
            }
        )));
    }

    let artifact_path = find_produced_artifact(&ctx.work_dir, mode.expected_ext()).await?;
    let download_name = sanitize_download_filename(
        title_hint.as_deref().unwrap_or("youtube-media"),
        mode.expected_ext(),
    );

    Ok(Some(JobOutput {
        path: artifact_path,
        filename: download_name,
        mime: mode.expected_mime().to_string(),
    }))
}

async fn find_produced_artifact(
    work_dir: &Path,
    expected_ext: &str,
) -> Result<std::path::PathBuf, AppError> {
    let exact = work_dir.join(format!("output.{expected_ext}"));
    if tokio::fs::try_exists(&exact).await.unwrap_or(false) {
        return Ok(exact);
    }

    let mut entries = tokio::fs::read_dir(work_dir).await?;
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if path.is_file() {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if name.starts_with("output.") && !name.ends_with(".part") {
                return Ok(path);
            }
        }
    }

    Err(AppError::External(
        "yt-dlp finished but no output media file was found".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_url_allowlist_validates_and_rejects_unsafe_inputs() {
        assert!(validate_youtube_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ").is_ok());
        assert!(validate_youtube_url("https://youtu.be/dQw4w9WgXcQ").is_ok());
        assert!(validate_youtube_url("https://youtube.com/shorts/abc123").is_ok());

        assert!(validate_youtube_url("http://www.youtube.com/watch?v=dQw4w9WgXcQ").is_err());
        assert!(validate_youtube_url("https://example.com/watch?v=dQw4w9WgXcQ").is_err());
        assert!(validate_youtube_url("https://www.youtube.com/watch").is_err());
        assert!(validate_youtube_url("https://user:pass@www.youtube.com/watch?v=abc").is_err());
        assert!(validate_youtube_url("file:///etc/passwd").is_err());
    }

    #[test]
    fn build_download_args_uses_double_dash_separator_and_strict_modes() {
        let url = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";
        let mp4_args = build_download_args(url, YoutubeDownloadMode::Mp4720, "out/output.%(ext)s");
        let dash_pos = mp4_args
            .iter()
            .position(|a| a == "--")
            .expect("-- separator");
        assert_eq!(mp4_args[dash_pos + 1], url);
        assert!(mp4_args.contains(&"mp4".to_string()));

        let mp3_args =
            build_download_args(url, YoutubeDownloadMode::Mp3Audio, "out/output.%(ext)s");
        assert!(mp3_args.contains(&"-x".to_string()));
        assert!(mp3_args.contains(&"mp3".to_string()));
    }

    #[test]
    fn parse_yt_dlp_progress_extracts_percentage_speed_and_postprocess_stages() {
        let (pct, msg) = parse_yt_dlp_progress("DEVBOX_PROGRESS: 42.6%| 3.20MiB/s|00:12")
            .expect("parsed progress template");
        assert_eq!(pct, 43);
        assert!(msg.contains("43%"));
        assert!(msg.contains("3.20MiB/s"));
        assert!(msg.contains("ETA 00:12"));

        let (post_pct, post_msg) =
            parse_yt_dlp_progress("[Merger] Merging formats into \"output.mp4\"")
                .expect("parsed merger stage");
        assert_eq!(post_pct, 96);
        assert!(post_msg.contains("ffmpeg"));
    }

    #[test]
    fn sanitize_download_filename_removes_unsafe_chars() {
        assert_eq!(
            sanitize_download_filename("../../evil:video*name?.mp4", "mp4"),
            "evil_video_name_mp4.mp4"
        );
        assert_eq!(
            sanitize_download_filename("...", "mp3"),
            "youtube-media.mp3"
        );
    }
}
