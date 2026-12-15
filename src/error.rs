use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    Validation(String),

    #[error("{0}")]
    NotFound(String),

    #[error("{0}")]
    Conflict(String),

    #[error("External service request failed: {0}")]
    External(String),

    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("Filesystem error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Internal server error: {0}")]
    Internal(String),
}

#[derive(Serialize)]
struct ErrorEnvelope<'a> {
    error: ErrorBody<'a>,
}

#[derive(Serialize)]
struct ErrorBody<'a> {
    code: &'a str,
    message: &'a str,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code, public_message) = match &self {
            AppError::Validation(msg) => {
                tracing::warn!(code = "VALIDATION_ERROR", detail = %msg, "validation error");
                (StatusCode::BAD_REQUEST, "VALIDATION_ERROR", msg.as_str())
            }
            AppError::NotFound(msg) => {
                tracing::warn!(code = "NOT_FOUND", detail = %msg, "resource not found");
                (StatusCode::NOT_FOUND, "NOT_FOUND", msg.as_str())
            }
            AppError::Conflict(msg) => {
                tracing::warn!(code = "CONFLICT", detail = %msg, "conflict error");
                (StatusCode::CONFLICT, "CONFLICT", msg.as_str())
            }
            AppError::External(msg) => {
                tracing::error!(code = "EXTERNAL_ERROR", detail = %msg, "external tool error");
                (StatusCode::BAD_GATEWAY, "EXTERNAL_ERROR", msg.as_str())
            }
            AppError::Database(err) => {
                tracing::error!(error = %err, "database operation failed");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "DATABASE_ERROR",
                    "Database operation failed.",
                )
            }
            AppError::Io(err) => {
                tracing::error!(error = %err, "filesystem operation failed");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "IO_ERROR",
                    "Local storage operation failed.",
                )
            }
            AppError::Internal(err) => {
                tracing::error!(error = %err, "internal error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "INTERNAL_ERROR",
                    "Unexpected internal server error.",
                )
            }
        };

        let body = ErrorEnvelope {
            error: ErrorBody {
                code,
                message: public_message,
            },
        };

        (status, Json(body)).into_response()
    }
}
