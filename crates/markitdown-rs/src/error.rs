use thiserror::Error;

#[derive(Debug, Error)]
pub enum MarkitdownError {
    #[error("unsupported or unrecognized document format: {0}")]
    UnsupportedFormat(String),

    #[error("invalid archive or container: {0}")]
    InvalidArchive(String),

    #[error("failed to parse document: {0}")]
    ParseFailed(String),

    #[error("limit exceeded: {0}")]
    LimitExceeded(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
