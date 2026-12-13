use std::str::FromStr;

use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;
use croner::Cron;
use serde::{Deserialize, Serialize};

use crate::error::AppError;

const DEFAULT_TIMEZONE: &str = "Asia/Jakarta";
const DEFAULT_CRON_COUNT: usize = 5;
const MAX_CRON_COUNT: usize = 20;

#[derive(Debug, Deserialize)]
pub struct TimeConvertRequest {
    pub input: Option<String>,
    pub timezone: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TimeConvertResponse {
    pub unix_seconds: i64,
    pub unix_millis: i64,
    pub utc_rfc3339: String,
    pub timezone: String,
    pub local_formatted: String,
    pub relative: String,
}

#[derive(Debug, Deserialize)]
pub struct CronExplainRequest {
    pub expression: String,
    pub timezone: Option<String>,
    pub count: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct CronOccurrence {
    pub local: String,
    pub utc: String,
}

#[derive(Debug, Serialize)]
pub struct CronExplainResponse {
    pub expression: String,
    pub timezone: String,
    pub description: String,
    pub next_runs: Vec<CronOccurrence>,
}

pub fn convert_timestamp(req: &TimeConvertRequest) -> Result<TimeConvertResponse, AppError> {
    let tz_name = req
        .timezone
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_TIMEZONE);

    let tz = Tz::from_str(tz_name).map_err(|_| {
        AppError::Validation(format!(
            "Unknown IANA timezone '{tz_name}' (example: Asia/Jakarta, UTC)."
        ))
    })?;

    let dt_utc = match req
        .input
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        None => Utc::now(),
        Some(raw) => parse_time_input(raw, tz)?,
    };

    let local_dt = dt_utc.with_timezone(&tz);
    let now_secs = Utc::now().timestamp();
    let delta = dt_utc.timestamp() - now_secs;

    Ok(TimeConvertResponse {
        unix_seconds: dt_utc.timestamp(),
        unix_millis: dt_utc.timestamp_millis(),
        utc_rfc3339: dt_utc.to_rfc3339(),
        timezone: tz_name.to_string(),
        local_formatted: local_dt.format("%Y-%m-%d %H:%M:%S %Z (%:z)").to_string(),
        relative: format_relative_delta(delta),
    })
}

pub fn explain_cron(req: &CronExplainRequest) -> Result<CronExplainResponse, AppError> {
    let expr = req.expression.trim();
    if expr.is_empty() {
        return Err(AppError::Validation(
            "Cron expression cannot be empty.".to_string(),
        ));
    }

    let tz_name = req
        .timezone
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_TIMEZONE);

    let tz = Tz::from_str(tz_name).map_err(|_| {
        AppError::Validation(format!(
            "Unknown IANA timezone '{tz_name}' (example: Asia/Jakarta, UTC)."
        ))
    })?;

    let count = req.count.unwrap_or(DEFAULT_CRON_COUNT);
    if !(1..=MAX_CRON_COUNT).contains(&count) {
        return Err(AppError::Validation(format!(
            "Run count must be between 1 and {MAX_CRON_COUNT}."
        )));
    }

    let fields: Vec<&str> = expr.split_whitespace().collect();
    if fields.len() != 5 {
        return Err(AppError::Validation(
            "Expected a standard 5-field cron expression (minute hour day-of-month month day-of-week)."
                .to_string(),
        ));
    }

    let cron = Cron::new(expr)
        .parse()
        .map_err(|err| AppError::Validation(format!("Invalid cron expression: {err}")))?;

    let now_local = Utc::now().with_timezone(&tz);
    let next_runs: Vec<CronOccurrence> = cron
        .iter_from(now_local)
        .take(count)
        .map(|occ| CronOccurrence {
            local: occ.format("%Y-%m-%d %H:%M:%S %Z (%:z)").to_string(),
            utc: occ.with_timezone(&Utc).to_rfc3339(),
        })
        .collect();

    let description = explain_cron_fields(&fields);

    Ok(CronExplainResponse {
        expression: expr.to_string(),
        timezone: tz_name.to_string(),
        description,
        next_runs,
    })
}

fn parse_time_input(raw: &str, tz: Tz) -> Result<DateTime<Utc>, AppError> {
    if let Ok(num) = raw.parse::<i64>() {
        // Treat >= 10 digits with magnitude >= 10^10 as milliseconds (around year 2286 in seconds).
        let dt = if num.abs() >= 10_000_000_000 {
            DateTime::<Utc>::from_timestamp_millis(num)
        } else {
            DateTime::<Utc>::from_timestamp(num, 0)
        };
        return dt.ok_or_else(|| {
            AppError::Validation("Unix timestamp is out of valid range.".to_string())
        });
    }

    if let Ok(parsed) = DateTime::parse_from_rfc3339(raw) {
        return Ok(parsed.with_timezone(&Utc));
    }

    for fmt in [
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y-%m-%d",
    ] {
        let candidate = if fmt == "%Y-%m-%d" {
            NaiveDateTime::parse_from_str(&format!("{raw} 00:00:00"), "%Y-%m-%d %H:%M:%S")
        } else {
            NaiveDateTime::parse_from_str(raw, fmt)
        };
        if let Ok(naive) = candidate {
            if let Some(local_dt) = tz.from_local_datetime(&naive).earliest() {
                return Ok(local_dt.with_timezone(&Utc));
            }
        }
    }

    Err(AppError::Validation(
        "Unrecognized timestamp. Provide Unix seconds/ms, RFC 3339, or YYYY-MM-DD HH:MM:SS."
            .to_string(),
    ))
}

fn format_relative_delta(secs: i64) -> String {
    if secs.abs() < 5 {
        return "just now".to_string();
    }
    let abs = secs.abs();
    let span = if abs >= 86400 {
        format!("{}d", abs / 86400)
    } else if abs >= 3600 {
        format!("{}h", abs / 3600)
    } else if abs >= 60 {
        format!("{}m", abs / 60)
    } else {
        format!("{abs}s")
    };

    if secs > 0 {
        format!("in {span}")
    } else {
        format!("{span} ago")
    }
}

fn explain_cron_fields(fields: &[&str]) -> String {
    let min = fields[0];
    let hour = fields[1];
    let dom = fields[2];
    let month = fields[3];
    let dow = fields[4];

    let time_part = match (min, hour) {
        ("*", "*") => "Every minute".to_string(),
        (m, "*") if m.starts_with("*/") => {
            format!("Every {} minutes", &m[2..])
        }
        ("0", h) if h.starts_with("*/") => {
            format!("Every {} hours at minute 00", &h[2..])
        }
        (m, h)
            if m.chars().all(|c| c.is_ascii_digit()) && h.chars().all(|c| c.is_ascii_digit()) =>
        {
            format!("At {h:0>2}:{m:0>2}")
        }
        _ => format!("At minute ({min}), hour ({hour})"),
    };

    let dom_part = if dom == "*" {
        None
    } else {
        Some(format!("on day-of-month {dom}"))
    };
    let month_part = if month == "*" {
        None
    } else {
        Some(format!("in month {month}"))
    };
    let dow_part = match dow {
        "*" => None,
        "1-5" => Some("on weekdays (Mon to Fri)".to_string()),
        "0,6" | "6,0" => Some("on weekends (Sat, Sun)".to_string()),
        other => Some(format!("on day-of-week {other}")),
    };

    let mut segments = vec![time_part];
    if let Some(p) = dom_part {
        segments.push(p);
    }
    if let Some(p) = month_part {
        segments.push(p);
    }
    if let Some(p) = dow_part {
        segments.push(p);
    }

    segments.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_epoch_seconds_and_millis_in_jakarta_tz() {
        let res = convert_timestamp(&TimeConvertRequest {
            input: Some("1765596000".to_string()),
            timezone: Some("Asia/Jakarta".to_string()),
        })
        .expect("convert epoch");

        assert_eq!(res.unix_seconds, 1_765_596_000);
        assert_eq!(res.unix_millis, 1_765_596_000_000);
        assert!(res.local_formatted.contains("+07:00"));
    }

    #[test]
    fn explains_weekday_cron_and_lists_next_runs() {
        let res = explain_cron(&CronExplainRequest {
            expression: "0 2 * * 1-5".to_string(),
            timezone: Some("Asia/Jakarta".to_string()),
            count: Some(5),
        })
        .expect("explain cron");

        assert_eq!(res.next_runs.len(), 5);
        assert!(res.description.contains("02:00"));
        assert!(res.description.contains("weekdays"));
    }

    #[test]
    fn rejects_invalid_timezone_and_cron() {
        let bad_tz = convert_timestamp(&TimeConvertRequest {
            input: None,
            timezone: Some("Mars/Olympus".to_string()),
        })
        .expect_err("bad tz");
        assert!(matches!(bad_tz, AppError::Validation(_)));

        let bad_cron = explain_cron(&CronExplainRequest {
            expression: "99 99 * * *".to_string(),
            timezone: None,
            count: None,
        })
        .expect_err("bad cron");
        assert!(matches!(bad_cron, AppError::Validation(_)));
    }
}
