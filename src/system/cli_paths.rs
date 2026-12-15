use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::Utc;
use sqlx::{Row, SqlitePool};
use tokio::process::Command;

use crate::error::AppError;

pub const ALLOWED_CLI_KEYS: &[&str] = &[
    "yt-dlp",
    "markitdown",
    "ffmpeg",
    "soffice",
    "pandoc",
    "typst",
    "tesseract",
    "realesrgan-ncnn-vulkan",
    "agy",
];

#[derive(Debug, Clone)]
pub struct ResolvedCommand {
    pub program: String,
    pub prefix_args: Vec<String>,
    pub display_path: String,
    pub source: &'static str,
    pub custom_path: Option<String>,
}

impl ResolvedCommand {
    pub fn to_tokio_command(&self) -> Command {
        let mut cmd = Command::new(&self.program);
        if !self.prefix_args.is_empty() {
            cmd.args(&self.prefix_args);
        }
        cmd
    }
}

pub fn validate_cli_key(tool_key: &str) -> Result<&'static str, AppError> {
    ALLOWED_CLI_KEYS
        .iter()
        .copied()
        .find(|&k| k == tool_key)
        .ok_or_else(|| {
            AppError::Validation(format!(
                "Unsupported CLI key '{tool_key}'. Allowed: {}",
                ALLOWED_CLI_KEYS.join(", ")
            ))
        })
}

fn env_var_name(tool_key: &str) -> String {
    let normalized = tool_key.to_ascii_uppercase().replace('-', "_");
    format!("DEVBOX_CLI_{normalized}")
}

/// Resolves a user-supplied file or cloned repository directory into a safe executable + prefix args.
pub fn resolve_from_custom_path(
    tool_key: &str,
    raw_path: &str,
) -> Result<(String, Vec<String>, String), AppError> {
    let trimmed = raw_path.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Err(AppError::Validation(
            "CLI path cannot be empty.".to_string(),
        ));
    }
    if trimmed.len() > 512 || trimmed.chars().any(char::is_control) {
        return Err(AppError::Validation(
            "CLI path exceeds length limit or contains control characters.".to_string(),
        ));
    }

    let path = PathBuf::from(trimmed);
    if !path.exists() {
        return Err(AppError::Validation(format!(
            "Configured path does not exist: {}",
            path.display()
        )));
    }

    if path.is_file() {
        return resolve_file_target(&path);
    }

    if path.is_dir() {
        return resolve_directory_target(tool_key, &path);
    }

    Err(AppError::Validation(format!(
        "Configured path is neither a file nor a directory: {}",
        path.display()
    )))
}

fn resolve_file_target(path: &Path) -> Result<(String, Vec<String>, String), AppError> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    let path_str = path.to_string_lossy().into_owned();
    if ext == "py" {
        return Ok((
            "python".to_string(),
            vec![path_str.clone()],
            format!("python {path_str}"),
        ));
    }
    if ext == "cmd" || ext == "bat" {
        return Err(AppError::Validation(
            "Point directly to the repository folder or .exe/.py file instead of a .cmd/.bat wrapper."
                .to_string(),
        ));
    }

    Ok((path_str.clone(), Vec::new(), path_str))
}

fn resolve_directory_target(
    tool_key: &str,
    dir: &Path,
) -> Result<(String, Vec<String>, String), AppError> {
    if tool_key == "yt-dlp" {
        // Direct cloned yt-dlp repo (C:\...\yt-dlp\yt_dlp\__main__.py)
        let py_main = dir.join("yt_dlp").join("__main__.py");
        if py_main.is_file() {
            let script = py_main.to_string_lossy().into_owned();
            // Prefer repo-local venv python if present
            let venv_py = dir.join(".venv").join("Scripts").join("python.exe");
            let python_bin = if venv_py.is_file() {
                venv_py.to_string_lossy().into_owned()
            } else {
                "python".to_string()
            };
            return Ok((
                python_bin.clone(),
                vec![script.clone()],
                format!("{python_bin} {script}"),
            ));
        }
    }

    if tool_key == "markitdown" {
        let candidates = [
            dir.join(".venv").join("Scripts").join("markitdown.exe"),
            dir.join(".venv").join("bin").join("markitdown"),
            dir.join("venv").join("Scripts").join("markitdown.exe"),
            dir.join("markitdown.exe"),
        ];
        for cand in candidates {
            if cand.is_file() {
                let s = cand.to_string_lossy().into_owned();
                return Ok((s.clone(), Vec::new(), s));
            }
        }
        let py_main = dir
            .join("packages")
            .join("markitdown")
            .join("src")
            .join("markitdown")
            .join("__main__.py");
        if py_main.is_file() {
            let script = py_main.to_string_lossy().into_owned();
            return Ok((
                "python".to_string(),
                vec![script.clone()],
                format!("python {script}"),
            ));
        }
    }

    // Generic executable lookup inside user-supplied folder
    let exe_name = if cfg!(windows) {
        format!("{tool_key}.exe")
    } else {
        tool_key.to_string()
    };

    let candidates = [
        dir.join(&exe_name),
        dir.join("bin").join(&exe_name),
        dir.join("program").join(&exe_name),
        dir.join(".venv").join("Scripts").join(&exe_name),
        dir.join(".venv").join("bin").join(tool_key),
    ];

    for cand in candidates {
        if cand.is_file() {
            let s = cand.to_string_lossy().into_owned();
            return Ok((s.clone(), Vec::new(), s));
        }
    }

    Err(AppError::Validation(format!(
        "Could not find a runnable '{tool_key}' executable or Python entry point inside '{}'.",
        dir.display()
    )))
}

pub async fn list_overrides(db: &SqlitePool) -> Result<HashMap<String, String>, AppError> {
    let rows = sqlx::query("SELECT tool_key, custom_path FROM cli_overrides")
        .fetch_all(db)
        .await?;

    let mut map = HashMap::with_capacity(rows.len());
    for row in rows {
        let key: String = row.try_get("tool_key")?;
        let path: String = row.try_get("custom_path")?;
        map.insert(key, path);
    }
    Ok(map)
}

pub async fn set_override(
    db: &SqlitePool,
    tool_key: &str,
    raw_path: &str,
) -> Result<String, AppError> {
    let canonical_key = validate_cli_key(tool_key)?;
    let trimmed = raw_path.trim().trim_matches('"');
    // Validate that the path actually resolves to a runnable binary/script before saving
    let _ = resolve_from_custom_path(canonical_key, trimmed)?;
    let now = Utc::now().to_rfc3339();

    sqlx::query(
        "INSERT INTO cli_overrides (tool_key, custom_path, updated_at)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(tool_key) DO UPDATE SET
            custom_path = excluded.custom_path,
            updated_at = excluded.updated_at",
    )
    .bind(canonical_key)
    .bind(trimmed)
    .bind(now)
    .execute(db)
    .await?;

    Ok(trimmed.to_string())
}

pub async fn delete_override(db: &SqlitePool, tool_key: &str) -> Result<(), AppError> {
    let canonical_key = validate_cli_key(tool_key)?;
    sqlx::query("DELETE FROM cli_overrides WHERE tool_key = ?1")
        .bind(canonical_key)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn resolve_cli(db: &SqlitePool, tool_key: &str) -> ResolvedCommand {
    if let Ok(Some(saved)) =
        sqlx::query_scalar::<_, String>("SELECT custom_path FROM cli_overrides WHERE tool_key = ?1")
            .bind(tool_key)
            .fetch_optional(db)
            .await
    {
        if let Ok((program, prefix_args, display_path)) = resolve_from_custom_path(tool_key, &saved)
        {
            return ResolvedCommand {
                program,
                prefix_args,
                display_path,
                source: "override",
                custom_path: Some(saved),
            };
        }
    }

    let env_key = env_var_name(tool_key);
    if let Ok(env_val) = std::env::var(&env_key) {
        if let Ok((program, prefix_args, display_path)) =
            resolve_from_custom_path(tool_key, &env_val)
        {
            return ResolvedCommand {
                program,
                prefix_args,
                display_path,
                source: "env",
                custom_path: Some(env_val),
            };
        }
    }

    ResolvedCommand {
        program: tool_key.to_string(),
        prefix_args: Vec::new(),
        display_path: tool_key.to_string(),
        source: "path",
        custom_path: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_cloned_yt_dlp_and_markitdown_directories() {
        let tmp = tempfile::tempdir().expect("tempdir");

        // Simulated yt-dlp clone
        let yt_repo = tmp.path().join("yt-dlp");
        std::fs::create_dir_all(yt_repo.join("yt_dlp")).expect("mkdir yt_dlp");
        std::fs::write(yt_repo.join("yt_dlp").join("__main__.py"), "print('ok')").expect("write");

        let (prog, prefix, _) =
            resolve_from_custom_path("yt-dlp", &yt_repo.to_string_lossy()).expect("resolve yt-dlp");
        assert_eq!(prog, "python");
        assert_eq!(prefix.len(), 1);
        assert!(prefix[0].ends_with("__main__.py"));

        // Simulated markitdown venv clone
        let md_repo = tmp.path().join("markitdown");
        let scripts = md_repo.join(".venv").join("Scripts");
        std::fs::create_dir_all(&scripts).expect("mkdir scripts");
        std::fs::write(scripts.join("markitdown.exe"), b"stub").expect("write exe");

        let (md_prog, md_prefix, _) =
            resolve_from_custom_path("markitdown", &md_repo.to_string_lossy())
                .expect("resolve markitdown");
        assert!(md_prog.ends_with("markitdown.exe"));
        assert!(md_prefix.is_empty());

        // Rejects missing path and unknown key
        assert!(resolve_from_custom_path("yt-dlp", "Z:\\definitely\\missing\\path").is_err());
        assert!(validate_cli_key("rm -rf").is_err());
    }
}
