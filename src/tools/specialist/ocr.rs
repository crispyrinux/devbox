use std::io::ErrorKind;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde::Serialize;
use sqlx::SqlitePool;
use tokio::process::Command;

use crate::ai;
use crate::error::AppError;
use crate::system::cli_paths::resolve_cli;
use crate::system::probe::probe_resolved_version;

pub const MAX_OCR_UPLOAD_BYTES: usize = 20 * 1024 * 1024;
pub const TESSERACT_INSTALL_HINT: &str = "winget install UB-Mannheim.TesseractOCR";

#[derive(Debug, Clone, Serialize)]
pub struct SpecialistCapabilities {
    pub tesseract_available: bool,
    pub tesseract_version: Option<String>,
    pub gltf_transform_available: bool,
    pub ai_backend: String,
    pub tesseract_install_hint: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct OcrResultResponse {
    pub filename: String,
    pub lang: String,
    pub text: String,
    pub char_count: usize,
    pub word_count: usize,
    pub duration_ms: u64,
}

pub fn validate_tesseract_lang(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok("eng".to_string());
    }
    if trimmed.len() > 32 {
        return Err(AppError::Validation(
            "OCR language code exceeds 32 characters.".to_string(),
        ));
    }
    let valid = trimmed.split('+').all(|part| {
        (2..=8).contains(&part.len()) && part.chars().all(|c| c.is_ascii_lowercase() || c == '_')
    });
    if !valid {
        return Err(AppError::Validation(
            "Invalid Tesseract language code (expected lowercase ISO codes like 'eng' or 'eng+ind')."
                .to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn build_tesseract_args(input_path: &Path, lang: &str) -> Vec<String> {
    vec![
        input_path.to_string_lossy().into_owned(),
        "stdout".to_string(),
        "-l".to_string(),
        lang.to_string(),
    ]
}

async fn probe_cli(bin: &str, args: &[&str]) -> Option<String> {
    let fut = Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .output();

    let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(3), fut).await else {
        return None;
    };
    if !output.status.success() {
        return None;
    }

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub async fn probe_specialist_capabilities(db: &SqlitePool) -> SpecialistCapabilities {
    let tess_cmd = resolve_cli(db, "tesseract").await;
    let ((tess_ver, gltf_ver), ai_res) = tokio::join!(
        async {
            tokio::join!(
                probe_resolved_version(&tess_cmd, &["--version"]),
                probe_cli("gltf-transform", &["--version"]),
            )
        },
        ai::repo::get_settings(db)
    );

    let ai_backend = ai_res
        .map(|s| s.active_backend.as_str().to_string())
        .unwrap_or_else(|_| "none".to_string());

    SpecialistCapabilities {
        tesseract_available: tess_ver.is_some(),
        tesseract_version: tess_ver,
        gltf_transform_available: gltf_ver.is_some(),
        ai_backend,
        tesseract_install_hint: TESSERACT_INSTALL_HINT,
    }
}

pub async fn run_tesseract_ocr(
    db: &SqlitePool,
    input_path: &Path,
    filename: &str,
    lang: &str,
) -> Result<OcrResultResponse, AppError> {
    let started = Instant::now();
    let args = build_tesseract_args(input_path, lang);
    let tess_cmd = resolve_cli(db, "tesseract").await;

    let mut cmd = tess_cmd.to_tokio_command();
    let fut = cmd
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .output();

    let output = match tokio::time::timeout(Duration::from_secs(60), fut).await {
        Ok(Ok(out)) => out,
        Ok(Err(err)) if err.kind() == ErrorKind::NotFound => {
            return Err(AppError::External(format!(
                "Tesseract OCR is not installed on PATH. Install with: {TESSERACT_INSTALL_HINT}"
            )));
        }
        Ok(Err(err)) => {
            return Err(AppError::External(format!(
                "Failed to start tesseract: {err}"
            )));
        }
        Err(_) => {
            return Err(AppError::External(
                "Tesseract OCR timed out after 60s.".to_string(),
            ));
        }
    };

    if !output.status.success() {
        let stderr_snip: String = String::from_utf8_lossy(&output.stderr)
            .lines()
            .take(3)
            .collect::<Vec<_>>()
            .join(" | ");
        return Err(AppError::External(format!(
            "tesseract exited with {}: {}",
            output.status,
            if stderr_snip.is_empty() {
                "no stderr details"
            } else {
                &stderr_snip
            }
        )));
    }

    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let char_count = text.chars().count();
    let word_count = text.split_whitespace().count();

    Ok(OcrResultResponse {
        filename: filename.to_string(),
        lang: lang.to_string(),
        text,
        char_count,
        word_count,
        duration_ms: started.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tesseract_lang_validation_blocks_injection() {
        assert_eq!(validate_tesseract_lang("eng+ind").expect("ok"), "eng+ind");
        assert!(matches!(
            validate_tesseract_lang("eng; rm -rf /"),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            validate_tesseract_lang("--psm 6"),
            Err(AppError::Validation(_))
        ));
    }
}
