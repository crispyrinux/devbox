use std::path::PathBuf;

use axum::extract::Multipart;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

use crate::error::AppError;
use crate::temp_manager::TempManager;

const SNIFF_LIMIT_BYTES: usize = 8192;

#[derive(Debug)]
pub struct ScopedUpload {
    pub original_name: String,
    pub detected_mime: String,
    pub extension: String,
    pub size_bytes: u64,
    pub file_path: PathBuf,
    pub scoped_dir: PathBuf,
}

impl ScopedUpload {
    pub async fn cleanup(&self) {
        if let Err(err) = tokio::fs::remove_dir_all(&self.scoped_dir).await {
            tracing::warn!(
                dir = %self.scoped_dir.display(),
                error = %err,
                "failed to remove scoped upload directory"
            );
        }
    }
}

pub fn validate_magic_bytes(
    bytes: &[u8],
    allowed_mimes: &[&str],
) -> Result<(&'static str, &'static str), AppError> {
    if bytes.is_empty() {
        return Err(AppError::Validation("Uploaded file is empty.".to_string()));
    }

    let Some(kind) = infer::get(bytes) else {
        return Err(AppError::Validation(format!(
            "Unrecognized file signature. Allowed types: {}.",
            allowed_mimes.join(", ")
        )));
    };

    let mime = kind.mime_type();
    if !allowed_mimes.contains(&mime) {
        return Err(AppError::Validation(format!(
            "Unsupported file type '{mime}'. Allowed types: {}.",
            allowed_mimes.join(", ")
        )));
    }

    Ok((mime, kind.extension()))
}

// Stream multipart field to a UUID-scoped directory after validating magic bytes and size limits.
pub async fn save_multipart_file_scoped(
    multipart: &mut Multipart,
    temp: &TempManager,
    field_name: &str,
    max_bytes: u64,
    allowed_mimes: &[&str],
) -> Result<ScopedUpload, AppError> {
    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::Validation(format!("Invalid multipart payload: {err}")))?
    {
        if field.name() != Some(field_name) {
            continue;
        }

        let original_name = sanitize_display_name(field.file_name());
        let mut sniff_buf: Vec<u8> = Vec::with_capacity(SNIFF_LIMIT_BYTES);
        let mut total_bytes: u64 = 0;

        let mut scoped_dir: Option<PathBuf> = None;
        let mut file_path: Option<PathBuf> = None;
        let mut file: Option<tokio::fs::File> = None;
        let mut detected_mime: &'static str = "";
        let mut detected_ext: &'static str = "";

        while let Some(chunk) = field.chunk().await.map_err(|err| {
            AppError::Validation(format!("Failed reading uploaded file stream: {err}"))
        })? {
            total_bytes = total_bytes.saturating_add(chunk.len() as u64);
            if total_bytes > max_bytes {
                cleanup_partial(file.take(), scoped_dir.take()).await;
                return Err(AppError::Validation(format!(
                    "Uploaded file exceeds the {} MiB limit.",
                    max_bytes / (1024 * 1024)
                )));
            }

            if let Some(open_file) = file.as_mut() {
                if let Err(err) = open_file.write_all(&chunk).await {
                    cleanup_partial(file.take(), scoped_dir.take()).await;
                    return Err(AppError::Io(err));
                }
                continue;
            }

            sniff_buf.extend_from_slice(&chunk);
            if sniff_buf.len() >= SNIFF_LIMIT_BYTES {
                let (mime, ext) = validate_magic_bytes(&sniff_buf, allowed_mimes)?;
                detected_mime = mime;
                detected_ext = ext;

                let (dir, path, mut created) =
                    create_scoped_target(temp, detected_ext, &sniff_buf).await?;
                if let Err(err) = created.flush().await {
                    cleanup_partial(Some(created), Some(dir)).await;
                    return Err(AppError::Io(err));
                }
                scoped_dir = Some(dir);
                file_path = Some(path);
                file = Some(created);
                sniff_buf.clear();
            }
        }

        // Small files (< SNIFF_LIMIT_BYTES) reach EOF before opening the disk file.
        if file.is_none() {
            let (mime, ext) = validate_magic_bytes(&sniff_buf, allowed_mimes)?;
            detected_mime = mime;
            detected_ext = ext;

            let (dir, path, mut created) =
                create_scoped_target(temp, detected_ext, &sniff_buf).await?;
            if let Err(err) = created.flush().await {
                cleanup_partial(Some(created), Some(dir)).await;
                return Err(AppError::Io(err));
            }
            scoped_dir = Some(dir);
            file_path = Some(path);
            drop(created);
        } else if let Some(mut open_file) = file.take() {
            if let Err(err) = open_file.flush().await {
                cleanup_partial(Some(open_file), scoped_dir.take()).await;
                return Err(AppError::Io(err));
            }
        }

        if let (Some(dir), Some(path)) = (scoped_dir, file_path) {
            return Ok(ScopedUpload {
                original_name,
                detected_mime: detected_mime.to_string(),
                extension: detected_ext.to_string(),
                size_bytes: total_bytes,
                file_path: path,
                scoped_dir: dir,
            });
        }
    }

    Err(AppError::Validation(format!(
        "Please attach a '{field_name}' field."
    )))
}

async fn create_scoped_target(
    temp: &TempManager,
    extension: &str,
    initial_bytes: &[u8],
) -> Result<(PathBuf, PathBuf, tokio::fs::File), AppError> {
    let dir = temp.create_scoped_dir().await?;
    let path = dir.join(format!("{}.{}", Uuid::new_v4(), extension));

    let mut created = match tokio::fs::File::create(&path).await {
        Ok(f) => f,
        Err(err) => {
            let _ = tokio::fs::remove_dir_all(&dir).await;
            return Err(AppError::Io(err));
        }
    };

    if let Err(err) = created.write_all(initial_bytes).await {
        drop(created);
        let _ = tokio::fs::remove_dir_all(&dir).await;
        return Err(AppError::Io(err));
    }

    Ok((dir, path, created))
}

async fn cleanup_partial(file: Option<tokio::fs::File>, dir: Option<PathBuf>) {
    drop(file);
    if let Some(path) = dir {
        let _ = tokio::fs::remove_dir_all(path).await;
    }
}

fn sanitize_display_name(raw: Option<&str>) -> String {
    let base = raw
        .unwrap_or("upload")
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("upload")
        .trim();

    if base.is_empty() {
        "upload".to_string()
    } else {
        base.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_magic_bytes_and_rejects_spoofed_text() {
        let png_header = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let (mime, ext) = validate_magic_bytes(&png_header, &["image/png", "image/jpeg"])
            .expect("png should pass");
        assert_eq!(mime, "image/png");
        assert_eq!(ext, "png");

        let spoofed = b"not really a png file";
        let err = validate_magic_bytes(spoofed, &["image/png"]).expect_err("text must fail");
        assert!(matches!(err, AppError::Validation(_)));

        let empty_err = validate_magic_bytes(&[], &["image/png"]).expect_err("empty must fail");
        assert!(matches!(empty_err, AppError::Validation(_)));
    }
}
