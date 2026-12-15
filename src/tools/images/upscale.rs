use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, BufReader};

use crate::error::AppError;
use crate::jobs::model::JobOutput;
use crate::jobs::runner::JobContext;
use crate::system::cli_paths::ResolvedCommand;
use crate::tools::docs::pdf_to_docx::sanitize_doc_stem;

pub const REALESRGAN_INSTALL_HINT: &str =
    "Download realesrgan-ncnn-vulkan-20220424-windows.zip (43 MB, includes models/) from https://github.com/xinntao/Real-ESRGAN/releases/tag/v0.2.5.0, extract it, then set the folder in System & Tools -> Real-ESRGAN";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UpscaleModel {
    #[default]
    #[serde(rename = "realesrgan-x4plus-anime")]
    RealesrganX4PlusAnime,
    #[serde(rename = "realesrgan-x4plus")]
    RealesrganX4Plus,
    #[serde(rename = "realesr-animevideov3")]
    RealesrAnimeVideoV3,
}

impl UpscaleModel {
    pub fn from_form_str(raw: &str) -> Result<Self, AppError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "realesrgan-x4plus-anime" | "anime" => Ok(Self::RealesrganX4PlusAnime),
            "realesrgan-x4plus" | "photo" | "general" => Ok(Self::RealesrganX4Plus),
            "realesr-animevideov3" | "fast" => Ok(Self::RealesrAnimeVideoV3),
            other => Err(AppError::Validation(format!(
                "unsupported Real-ESRGAN model '{other}'; expected realesrgan-x4plus-anime, realesrgan-x4plus, or realesr-animevideov3"
            ))),
        }
    }

    pub fn as_cli_name(self) -> &'static str {
        match self {
            Self::RealesrganX4PlusAnime => "realesrgan-x4plus-anime",
            Self::RealesrganX4Plus => "realesrgan-x4plus",
            Self::RealesrAnimeVideoV3 => "realesr-animevideov3",
        }
    }

    pub fn model_file_stem(self, scale: u8) -> String {
        match self {
            Self::RealesrganX4PlusAnime => "realesrgan-x4plus-anime".to_string(),
            Self::RealesrganX4Plus => "realesrgan-x4plus".to_string(),
            Self::RealesrAnimeVideoV3 => format!("realesr-animevideov3-x{scale}"),
        }
    }

    pub fn validate_scale(self, scale: u8) -> Result<u8, AppError> {
        match self {
            Self::RealesrganX4Plus | Self::RealesrganX4PlusAnime => {
                if scale != 4 {
                    return Err(AppError::Validation(format!(
                        "Model '{}' only supports native 4x scaling (use 'realesr-animevideov3' for 2x or 3x).",
                        self.as_cli_name()
                    )));
                }
                Ok(4)
            }
            Self::RealesrAnimeVideoV3 => {
                if !matches!(scale, 2..=4) {
                    return Err(AppError::Validation(
                        "Scale must be 2, 3, or 4.".to_string(),
                    ));
                }
                Ok(scale)
            }
        }
    }
}

pub fn discover_models_dir(resolved: &ResolvedCommand) -> Option<PathBuf> {
    if let Some(custom) = resolved.custom_path.as_deref() {
        let p = PathBuf::from(custom);
        let dir = if p.is_dir() {
            p
        } else {
            p.parent().map(Path::to_path_buf)?
        };
        let models = dir.join("models");
        if models.is_dir() {
            return Some(models);
        }
    }

    let prog_path = Path::new(&resolved.program);
    if let Some(parent) = prog_path.parent() {
        let models = parent.join("models");
        if models.is_dir() {
            return Some(models);
        }
    }
    None
}

pub fn list_available_models(models_dir: Option<&Path>) -> Vec<String> {
    let Some(dir) = models_dir else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("param") {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                let bin_sibling = dir.join(format!("{stem}.bin"));
                if bin_sibling.is_file() {
                    found.push(stem.to_string());
                }
            }
        }
    }
    found.sort();
    found
}

pub fn validate_model_files_present(
    models_dir: Option<&Path>,
    model: UpscaleModel,
    scale: u8,
) -> Result<(), AppError> {
    let model_name = model.as_cli_name();
    let expected_stem = model.model_file_stem(scale);
    let Some(dir) = models_dir else {
        return Err(AppError::External(format!(
            "Real-ESRGAN executable was found, but its 'models/' subfolder is missing. Download the full official Windows ZIP ({REALESRGAN_INSTALL_HINT}) and extract the entire archive including the 'models/' directory containing {expected_stem}.param and {expected_stem}.bin."
        )));
    };

    let has_pair = |stem: &str| {
        dir.join(format!("{stem}.param")).is_file() && dir.join(format!("{stem}.bin")).is_file()
    };
    if has_pair(&expected_stem) || has_pair(model_name) {
        return Ok(());
    }

    let available = list_available_models(Some(dir));
    if available.is_empty() {
        return Err(AppError::External(format!(
            "No Real-ESRGAN model files (.param + .bin) were found inside '{}'. Extract the full official Windows ZIP including all files inside 'models/' (needed {expected_stem}.param and {expected_stem}.bin).",
            dir.display()
        )));
    }

    Err(AppError::External(format!(
        "Model '{expected_stem}' ({expected_stem}.param/.bin) was not found inside '{}'. Detected models in that folder: {}.",
        dir.display(),
        available.join(", ")
    )))
}

pub fn build_realesrgan_args(
    input_path: &Path,
    output_path: &Path,
    model: UpscaleModel,
    scale: u8,
    models_dir: Option<&Path>,
) -> Vec<String> {
    let mut args = vec![
        "-i".to_string(),
        input_path.to_string_lossy().into_owned(),
        "-o".to_string(),
        output_path.to_string_lossy().into_owned(),
        "-n".to_string(),
        model.as_cli_name().to_string(),
        "-s".to_string(),
        scale.to_string(),
        "-f".to_string(),
        "png".to_string(),
    ];

    if let Some(dir) = models_dir {
        args.push("-m".to_string());
        args.push(dir.to_string_lossy().into_owned());
    }

    args
}

pub fn parse_realesrgan_progress(line: &str) -> Option<(u8, String)> {
    let trimmed = line.trim();
    if let Some(pct_raw) = trimmed.strip_suffix('%') {
        if let Ok(val) = pct_raw.trim().parse::<f32>() {
            let clamped = val.round().clamp(5.0, 96.0) as u8;
            return Some((clamped, format!("Upscaling image on GPU ({clamped}%)...")));
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub async fn run_upscale_job(
    ctx: JobContext,
    cmd_spec: ResolvedCommand,
    models_dir: Option<PathBuf>,
    original_name: String,
    input_ext: &'static str,
    bytes: Vec<u8>,
    model: UpscaleModel,
    scale: u8,
) -> Result<Option<JobOutput>, AppError> {
    ctx.report_progress(
        3,
        format!(
            "Starting Real-ESRGAN ({}, {scale}x)...",
            model.as_cli_name()
        ),
    )
    .await?;

    let input_path = ctx.work_dir.join(format!("input.{input_ext}"));
    let output_path = ctx.work_dir.join("output.png");
    tokio::fs::write(&input_path, &bytes).await?;

    let args = build_realesrgan_args(
        &input_path,
        &output_path,
        model,
        scale,
        models_dir.as_deref(),
    );
    let mut cmd = cmd_spec.to_tokio_command();
    let mut child = cmd
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| {
            AppError::External(format!("failed to start realesrgan-ncnn-vulkan: {err}"))
        })?;

    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| AppError::Internal("Real-ESRGAN stderr pipe missing".to_string()))?;

    let mut lines = BufReader::new(stderr).lines();
    let mut last_pct: u8 = 5;
    let mut stderr_tail = Vec::new();

    loop {
        tokio::select! {
            _ = ctx.cancel_token.cancelled() => {
                let _ = child.kill().await;
                let _ = child.wait().await;
                return Ok(None);
            }
            next = lines.next_line() => {
                match next {
                    Ok(Some(line)) => {
                        if let Some((pct, msg)) = parse_realesrgan_progress(&line) {
                            let monotonic = pct.max(last_pct);
                            last_pct = monotonic;
                            let _ = ctx.report_progress(monotonic, msg).await;
                        } else if !line.trim().is_empty() && stderr_tail.len() < 12 {
                            stderr_tail.push(line.trim().to_string());
                        }
                    }
                    Ok(None) => break,
                    Err(err) => {
                        let _ = child.kill().await;
                        return Err(AppError::External(format!("failed reading Real-ESRGAN stderr: {err}")));
                    }
                }
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|err| AppError::External(format!("failed waiting for Real-ESRGAN: {err}")))?;

    if !status.success() {
        let detail = if stderr_tail.is_empty() {
            format!("exit status {status}")
        } else {
            stderr_tail.join(" | ")
        };
        return Err(AppError::External(format!("Real-ESRGAN failed: {detail}")));
    }

    let meta = tokio::fs::metadata(&output_path).await.map_err(|_| {
        AppError::External("Real-ESRGAN completed without writing output.png.".to_string())
    })?;
    if meta.len() == 0 {
        return Err(AppError::External(
            "Real-ESRGAN produced an empty output file.".to_string(),
        ));
    }

    let stem = sanitize_doc_stem(&original_name, "image");
    let download_name = format!("{stem}-hd-{scale}x.png");

    Ok(Some(JobOutput {
        path: output_path,
        filename: download_name,
        mime: "image/png".to_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upscale_args_and_model_validation_work() {
        assert_eq!(
            UpscaleModel::RealesrganX4PlusAnime
                .validate_scale(4)
                .expect("4x ok"),
            4
        );
        assert!(UpscaleModel::RealesrganX4Plus.validate_scale(2).is_err());
        assert_eq!(
            UpscaleModel::RealesrAnimeVideoV3
                .validate_scale(2)
                .expect("2x ok"),
            2
        );

        let args = build_realesrgan_args(
            Path::new("in.png"),
            Path::new("out.png"),
            UpscaleModel::RealesrganX4PlusAnime,
            4,
            Some(Path::new("C:\\Tools\\realesrgan\\models")),
        );
        assert_eq!(
            args,
            vec![
                "-i",
                "in.png",
                "-o",
                "out.png",
                "-n",
                "realesrgan-x4plus-anime",
                "-s",
                "4",
                "-f",
                "png",
                "-m",
                "C:\\Tools\\realesrgan\\models"
            ]
        );

        assert_eq!(
            parse_realesrgan_progress(" 42.50% ").map(|(p, _)| p),
            Some(43)
        );
        assert!(
            validate_model_files_present(None, UpscaleModel::RealesrganX4PlusAnime, 4).is_err()
        );
        assert_eq!(
            UpscaleModel::RealesrAnimeVideoV3.model_file_stem(2),
            "realesr-animevideov3-x2"
        );
    }
}
