use axum::Json;

use crate::error::AppError;
use crate::tools::auth_tools::jwt::{inspect_jwt, JwtInspectRequest, JwtInspectResponse};
use crate::tools::auth_tools::password_hash::{
    hash_password_sync, verify_password_sync, PasswordHashRequest, PasswordHashResponse,
    PasswordVerifyRequest, PasswordVerifyResponse,
};

pub async fn inspect_jwt_handler(
    Json(payload): Json<JwtInspectRequest>,
) -> Result<Json<JwtInspectResponse>, AppError> {
    let response = inspect_jwt(&payload)?;
    Ok(Json(response))
}

pub async fn hash_password_handler(
    Json(payload): Json<PasswordHashRequest>,
) -> Result<Json<PasswordHashResponse>, AppError> {
    let response = tokio::task::spawn_blocking(move || hash_password_sync(payload))
        .await
        .map_err(|err| AppError::Internal(format!("password hashing worker failed: {err}")))??;
    Ok(Json(response))
}

pub async fn verify_password_handler(
    Json(payload): Json<PasswordVerifyRequest>,
) -> Result<Json<PasswordVerifyResponse>, AppError> {
    let response = tokio::task::spawn_blocking(move || verify_password_sync(payload))
        .await
        .map_err(|err| {
            AppError::Internal(format!("password verification worker failed: {err}"))
        })??;
    Ok(Json(response))
}
