use std::process::Stdio;
use std::time::Duration;

use serde::Serialize;
use tokio::process::Command;
use tokio::task::JoinSet;

#[derive(Debug, Clone, Serialize)]
pub struct CliProbeResult {
    pub name: &'static str,
    pub binary: &'static str,
    pub role: &'static str,
    pub available: bool,
    pub version: Option<String>,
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
        name: "Antigravity CLI",
        binary: "agy",
        args: &["--version"],
        role: "Headless AI agent backend",
    },
];

pub async fn probe_all_clis() -> Vec<CliProbeResult> {
    let mut set = JoinSet::new();

    for (idx, spec) in CLI_SPECS.iter().enumerate() {
        set.spawn(async move { (idx, probe_one(spec).await) });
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

async fn probe_one(spec: &CliSpec) -> CliProbeResult {
    let future = Command::new(spec.binary)
        .args(spec.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();

    let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(3), future).await else {
        return CliProbeResult {
            name: spec.name,
            binary: spec.binary,
            role: spec.role,
            available: false,
            version: None,
        };
    };

    if !output.status.success() {
        return CliProbeResult {
            name: spec.name,
            binary: spec.binary,
            role: spec.role,
            available: false,
            version: None,
        };
    }

    let stdout_line = first_non_empty_line(&output.stdout);
    let version = stdout_line.or_else(|| first_non_empty_line(&output.stderr));

    CliProbeResult {
        name: spec.name,
        binary: spec.binary,
        role: spec.role,
        available: true,
        version,
    }
}

fn first_non_empty_line(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(bytes);
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(str::to_owned)
}
