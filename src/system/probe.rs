use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use sqlx::SqlitePool;
use tokio::task::JoinSet;

use super::cli_paths::{resolve_cli, ResolvedCommand};

#[derive(Debug, Clone, Serialize)]
pub struct CliProbeResult {
    pub name: &'static str,
    pub binary: &'static str,
    pub role: &'static str,
    pub available: bool,
    pub version: Option<String>,
    pub custom_path: Option<String>,
    pub resolved_path: String,
    pub source: &'static str,
}

struct CliSpec {
    name: &'static str,
    binary: &'static str,
    args: &'static [&'static str],
    role: &'static str,
}

const CLI_SPECS: &[CliSpec] = &[
    CliSpec {
        name: "yt-dlp",
        binary: "yt-dlp",
        args: &["--version"],
        role: "Media download & video metadata extraction",
    },
    CliSpec {
        name: "MarkItDown (Python)",
        binary: "markitdown",
        args: &["--version"],
        role: "Optional Python document-to-Markdown engine (PPTX, DOCX, PDF, etc.)",
    },
    CliSpec {
        name: "ffmpeg",
        binary: "ffmpeg",
        args: &["-version"],
        role: "Audio/video transcoding, trim, compression, image sequence",
    },
    CliSpec {
        name: "LibreOffice",
        binary: "soffice",
        args: &["--version"],
        role: "PDF to DOCX layout conversion",
    },
    CliSpec {
        name: "Pandoc",
        binary: "pandoc",
        args: &["--version"],
        role: "Cross-format document & Markdown conversion",
    },
    CliSpec {
        name: "Typst",
        binary: "typst",
        args: &["--version"],
        role: "Markdown/report to PDF typesetting",
    },
    CliSpec {
        name: "Tesseract OCR",
        binary: "tesseract",
        args: &["--version"],
        role: "Local screenshot & document OCR text extraction",
    },
    CliSpec {
        name: "Real-ESRGAN",
        binary: "realesrgan-ncnn-vulkan",
        args: &["-h"],
        role: "Local GPU AI image super-resolution (2x-4x HD upscaling)",
    },
    CliSpec {
        name: "Antigravity CLI",
        binary: "agy",
        args: &["--version"],
        role: "Headless AI agent backend",
    },
];

pub async fn probe_resolved_version(resolved: &ResolvedCommand, args: &[&str]) -> Option<String> {
    let mut cmd = resolved.to_tokio_command();
    let future = cmd
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .output();

    let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(4), future).await else {
        return None;
    };
    if !output.status.success() {
        // realesrgan-ncnn-vulkan -h prints usage to stderr and exits non-zero on some builds
        let stderr_text = String::from_utf8_lossy(&output.stderr);
        let stdout_text = String::from_utf8_lossy(&output.stdout);
        if resolved.program.contains("realesrgan")
            && (stderr_text.contains("realesrgan-ncnn-vulkan")
                || stdout_text.contains("realesrgan-ncnn-vulkan"))
        {
            return Some("ncnn-vulkan ready".to_string());
        }
        return None;
    }

    first_non_empty_line(&output.stdout).or_else(|| first_non_empty_line(&output.stderr))
}

pub async fn probe_all_clis(db: &SqlitePool) -> Vec<CliProbeResult> {
    let mut set = JoinSet::new();

    for (idx, spec) in CLI_SPECS.iter().enumerate() {
        let pool = db.clone();
        set.spawn(async move { (idx, probe_one(&pool, spec).await) });
    }

    let mut ordered: Vec<Option<CliProbeResult>> = vec![None; CLI_SPECS.len()];
    while let Some(joined) = set.join_next().await {
        if let Ok((idx, result)) = joined {
            if let Some(slot) = ordered.get_mut(idx) {
                *slot = Some(result);
            }
        }
    }

    ordered.into_iter().flatten().collect()
}

async fn probe_one(db: &SqlitePool, spec: &CliSpec) -> CliProbeResult {
    let resolved = resolve_cli(db, spec.binary).await;
    let version = probe_resolved_version(&resolved, spec.args).await;

    CliProbeResult {
        name: spec.name,
        binary: spec.binary,
        role: spec.role,
        available: version.is_some(),
        version,
        custom_path: resolved.custom_path,
        resolved_path: resolved.display_path,
        source: resolved.source,
    }
}

fn first_non_empty_line(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_owned)
}
