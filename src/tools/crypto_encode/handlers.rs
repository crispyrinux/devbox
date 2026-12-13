use std::str::FromStr;

use axum::extract::Multipart;
use axum::Json;

use crate::error::AppError;
use crate::tools::crypto_encode::encoding::{transform, EncodeRequest, EncodeResponse};
use crate::tools::crypto_encode::hash::{
    compute_text_hashes, default_algorithms, HashAlgorithm, HashResponse, HashTextRequest,
    StreamingFileHasher,
};
use crate::tools::crypto_encode::ids::{generate_ids, GenerateIdsRequest, GenerateIdsResponse};

const MAX_FILE_HASH_BYTES: u64 = 100 * 1024 * 1024;

pub async fn hash_text(
    Json(payload): Json<HashTextRequest>,
) -> Result<Json<HashResponse>, AppError> {
    let hmac_bytes = payload
        .hmac_key
        .as_deref()
        .filter(|k| !k.is_empty())
        .map(str::as_bytes);

    let algorithms = match payload.algorithms {
        Some(list) if !list.is_empty() => list,
        Some(_) => {
            return Err(AppError::Validation(
                "Select at least one hash algorithm.".to_string(),
            ));
        }
        None => default_algorithms(hmac_bytes.is_some()),
    };

    let response = compute_text_hashes(payload.input.as_bytes(), &algorithms, hmac_bytes)?;
    Ok(Json(response))
}

pub async fn hash_file(mut multipart: Multipart) -> Result<Json<HashResponse>, AppError> {
    let mut selected_algorithms = default_algorithms(false);
    let mut result: Option<HashResponse> = None;

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|err| AppError::Validation(format!("Invalid multipart payload: {err}")))?
    {
        match field.name() {
            Some("algorithms") => {
                let raw = field.text().await.map_err(|err| {
                    AppError::Validation(format!("Invalid algorithms field: {err}"))
                })?;
                let parsed = parse_algorithm_list(&raw)?;
                if !parsed.is_empty() {
                    selected_algorithms = parsed;
                }
            }
            Some("file") => {
                let filename = field
                    .file_name()
                    .map(|name| name.trim().to_string())
                    .filter(|name| !name.is_empty());

                let mut hasher = StreamingFileHasher::new(&selected_algorithms)?;
                while let Some(chunk) = field.chunk().await.map_err(|err| {
                    AppError::Validation(format!("Failed reading uploaded file stream: {err}"))
                })? {
                    let next_total = hasher.byte_len().saturating_add(chunk.len() as u64);
                    if next_total > MAX_FILE_HASH_BYTES {
                        return Err(AppError::Validation(
                            "File exceeds the 100 MiB checksum limit.".to_string(),
                        ));
                    }
                    hasher.update(&chunk);
                }

                result = Some(hasher.finalize(filename));
                break;
            }
            _ => {}
        }
    }

    match result {
        Some(response) => Ok(Json(response)),
        None => Err(AppError::Validation(
            "Please attach a 'file' field to compute its checksum.".to_string(),
        )),
    }
}

pub async fn transform_encoding(
    Json(payload): Json<EncodeRequest>,
) -> Result<Json<EncodeResponse>, AppError> {
    let response = transform(&payload)?;
    Ok(Json(response))
}

pub async fn create_ids(
    Json(payload): Json<GenerateIdsRequest>,
) -> Result<Json<GenerateIdsResponse>, AppError> {
    let response = generate_ids(&payload)?;
    Ok(Json(response))
}

fn parse_algorithm_list(raw: &str) -> Result<Vec<HashAlgorithm>, AppError> {
    let mut algorithms = Vec::new();
    for part in raw.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let alg = HashAlgorithm::from_str(part).map_err(AppError::Validation)?;
        algorithms.push(alg);
    }
    Ok(algorithms)
}
