use axum::Json;

use crate::error::AppError;
use crate::tools::dev_text::diff::{compute_diff, DiffRequest, DiffResponse};
use crate::tools::dev_text::jq::{run_query, JqRequest, JqResponse};
use crate::tools::dev_text::regex_tool::{test_regex, RegexTestRequest, RegexTestResponse};
use crate::tools::dev_text::sql::{format_sql, SqlFormatRequest, SqlFormatResponse};
use crate::tools::dev_text::structured::{
    format_or_convert, StructuredRequest, StructuredResponse,
};
use crate::tools::dev_text::time_cron::{
    convert_timestamp, explain_cron, CronExplainRequest, CronExplainResponse, TimeConvertRequest,
    TimeConvertResponse,
};

pub async fn structured_handler(
    Json(payload): Json<StructuredRequest>,
) -> Result<Json<StructuredResponse>, AppError> {
    Ok(Json(format_or_convert(&payload)?))
}

pub async fn jq_handler(Json(payload): Json<JqRequest>) -> Result<Json<JqResponse>, AppError> {
    Ok(Json(run_query(&payload)?))
}

pub async fn sql_handler(
    Json(payload): Json<SqlFormatRequest>,
) -> Result<Json<SqlFormatResponse>, AppError> {
    Ok(Json(format_sql(&payload)?))
}

pub async fn regex_handler(
    Json(payload): Json<RegexTestRequest>,
) -> Result<Json<RegexTestResponse>, AppError> {
    Ok(Json(test_regex(&payload)?))
}

pub async fn diff_handler(
    Json(payload): Json<DiffRequest>,
) -> Result<Json<DiffResponse>, AppError> {
    Ok(Json(compute_diff(&payload)?))
}

pub async fn time_handler(
    Json(payload): Json<TimeConvertRequest>,
) -> Result<Json<TimeConvertResponse>, AppError> {
    Ok(Json(convert_timestamp(&payload)?))
}

pub async fn cron_handler(
    Json(payload): Json<CronExplainRequest>,
) -> Result<Json<CronExplainResponse>, AppError> {
    Ok(Json(explain_cron(&payload)?))
}
