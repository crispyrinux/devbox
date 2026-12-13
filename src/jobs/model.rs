use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobStatus {
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl JobStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn from_db_str(raw: &str) -> Result<Self, AppError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "queued" => Ok(Self::Queued),
            "running" => Ok(Self::Running),
            "completed" => Ok(Self::Completed),
            "failed" => Ok(Self::Failed),
            "cancelled" => Ok(Self::Cancelled),
            other => Err(AppError::Internal(format!("unknown job status '{other}'"))),
        }
    }

    pub fn from_filter_str(raw: &str) -> Result<Self, AppError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "queued" => Ok(Self::Queued),
            "running" => Ok(Self::Running),
            "completed" => Ok(Self::Completed),
            "failed" => Ok(Self::Failed),
            "cancelled" => Ok(Self::Cancelled),
            other => Err(AppError::Validation(format!(
                "invalid job status filter '{other}'"
            ))),
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobRecord {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub status: JobStatus,
    pub progress_pct: u8,
    pub stage_message: String,
    pub input_summary: serde_json::Value,
    pub has_output: bool,
    pub output_filename: Option<String>,
    pub output_mime: Option<String>,
    pub error_message: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobEvent {
    pub job: JobRecord,
}

#[derive(Debug, Clone)]
pub struct JobOutput {
    pub path: PathBuf,
    pub filename: String,
    pub mime: String,
}

#[derive(Debug, Clone)]
pub struct NewJob {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub input_summary_json: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateDemoJobRequest {
    pub steps: Option<u8>,
    pub step_delay_ms: Option<u64>,
    pub should_fail: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct ClearHistoryResponse {
    pub removed: u64,
}
