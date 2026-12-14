use axum::Json;

use crate::error::AppError;

use super::certs::{
    generate_self_signed_cert, inspect_pem_certificates, InspectCertRequest, InspectCertResponse,
    SelfSignedCertRequest, SelfSignedCertResponse,
};
use super::keys::{generate_keypair, GenerateKeypairRequest, GenerateKeypairResponse};

pub async fn inspect_cert_handler(
    Json(req): Json<InspectCertRequest>,
) -> Result<Json<InspectCertResponse>, AppError> {
    let result = tokio::task::spawn_blocking(move || inspect_pem_certificates(&req.pem))
        .await
        .map_err(|err| AppError::Internal(format!("Certificate inspector panicked: {err}")))??;
    Ok(Json(result))
}

pub async fn self_signed_cert_handler(
    Json(req): Json<SelfSignedCertRequest>,
) -> Result<Json<SelfSignedCertResponse>, AppError> {
    let result = tokio::task::spawn_blocking(move || generate_self_signed_cert(&req))
        .await
        .map_err(|err| AppError::Internal(format!("Certificate generator panicked: {err}")))??;
    Ok(Json(result))
}

pub async fn generate_keypair_handler(
    Json(req): Json<GenerateKeypairRequest>,
) -> Result<Json<GenerateKeypairResponse>, AppError> {
    let result = tokio::task::spawn_blocking(move || generate_keypair(req.algorithm))
        .await
        .map_err(|err| AppError::Internal(format!("Keypair generator panicked: {err}")))??;
    Ok(Json(result))
}
