use std::path::{Component, Path, PathBuf};

use crate::error::AppError;

const PROTECTED_WINDOWS_ROOTS: &[&str] = &[
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
    "system volume information",
    "$recycle.bin",
    "recovery",
    "perflogs",
];

const PROTECTED_UNIX_ROOTS: &[&str] = &[
    "/bin", "/boot", "/dev", "/etc", "/lib", "/lib64", "/proc", "/root", "/sbin", "/sys", "/usr",
    "/var",
];

pub fn display_clean_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        stripped.to_string()
    } else {
        raw.into_owned()
    }
}

pub fn validate_local_directory(raw_path: &str) -> Result<PathBuf, AppError> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(
            "Target directory path is required.".to_string(),
        ));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(AppError::Validation(
            "Directory path contains invalid control characters.".to_string(),
        ));
    }
    if trimmed.starts_with(r"\\") {
        return Err(AppError::Validation(
            "UNC network shares and raw Windows device paths are not allowed.".to_string(),
        ));
    }

    let path = Path::new(trimmed);
    if !path.is_absolute() {
        return Err(AppError::Validation(
            "Enter an absolute local directory path (for example C:\\Users\\name\\Downloads)."
                .to_string(),
        ));
    }

    let canonical = std::fs::canonicalize(path).map_err(|_| {
        AppError::Validation(format!(
            "Directory does not exist or cannot be accessed: {trimmed}"
        ))
    })?;

    if !canonical.is_dir() {
        return Err(AppError::Validation(format!(
            "Path is not a directory: {}",
            display_clean_path(&canonical)
        )));
    }

    reject_protected_directory(&canonical)?;
    Ok(canonical)
}

pub fn validate_contained_file(root: &Path, candidate: &str) -> Result<PathBuf, AppError> {
    let trimmed = candidate.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control()) {
        return Err(AppError::Validation(
            "File path is empty or contains invalid characters.".to_string(),
        ));
    }

    let canonical = std::fs::canonicalize(Path::new(trimmed))
        .map_err(|_| AppError::Validation(format!("File does not exist: {trimmed}")))?;

    if !canonical.is_file() {
        return Err(AppError::Validation(format!(
            "Path is not a regular file: {}",
            display_clean_path(&canonical)
        )));
    }

    if !canonical.starts_with(root) {
        return Err(AppError::Validation(
            "Target file is outside the authorized root directory.".to_string(),
        ));
    }

    Ok(canonical)
}

fn reject_protected_directory(canonical: &Path) -> Result<(), AppError> {
    let raw = canonical.to_string_lossy();
    if raw.to_ascii_uppercase().starts_with(r"\\?\UNC\") {
        return Err(AppError::Validation(
            "UNC network paths are blocked by safety guardrails.".to_string(),
        ));
    }

    let clean = display_clean_path(canonical);
    let clean_path = Path::new(&clean);

    // Reject drive roots (e.g. C:\ or /)
    let normal_segments: Vec<String> = clean_path
        .components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().to_ascii_lowercase()),
            _ => None,
        })
        .collect();

    if normal_segments.is_empty() {
        return Err(AppError::Validation(
            "Scanning or modifying a filesystem or drive root (such as C:\\ or /) is blocked for safety."
                .to_string(),
        ));
    }

    // Windows system folder guardrails
    if let Some(first) = normal_segments.first() {
        if PROTECTED_WINDOWS_ROOTS.contains(&first.as_str()) {
            return Err(AppError::Validation(format!(
                "System directory '{}' is protected and cannot be scanned or modified.",
                clean
            )));
        }
        // Protect bare C:\Users (require at least a subfolder inside Users)
        if first == "users" && normal_segments.len() <= 2 {
            return Err(AppError::Validation(
                "Pick a specific subfolder inside your user directory rather than the top-level Users profile folder."
                    .to_string(),
            ));
        }
    }

    // Unix system folder guardrails
    let unix_norm = clean.replace('\\', "/").to_ascii_lowercase();
    for protected in PROTECTED_UNIX_ROOTS {
        if unix_norm == *protected || unix_norm.starts_with(&format!("{protected}/")) {
            return Err(AppError::Validation(format!(
                "System directory '{clean}' is protected and cannot be scanned or modified."
            )));
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_rejects_drive_roots_system_dirs_and_relative_paths() {
        assert!(matches!(
            validate_local_directory("relative/path"),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            validate_local_directory(r"\\server\share"),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            validate_local_directory(r"C:\"),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            validate_local_directory(r"C:\Windows"),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            validate_local_directory(r"C:\Program Files"),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn guard_allows_safe_temp_subfolder_and_checks_containment() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let root = validate_local_directory(&tmp.path().to_string_lossy()).expect("safe tempdir");

        let child = tmp.path().join("sample.txt");
        std::fs::write(&child, b"hello").expect("write child");
        assert!(validate_contained_file(&root, &child.to_string_lossy()).is_ok());

        let outside = tempfile::tempdir().expect("outside");
        let outside_file = outside.path().join("other.txt");
        std::fs::write(&outside_file, b"nope").expect("write outside");
        assert!(matches!(
            validate_contained_file(&root, &outside_file.to_string_lossy()),
            Err(AppError::Validation(_))
        ));
    }
}
