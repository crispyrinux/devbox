use serde::{Deserialize, Serialize};
use serde_json::ser::PrettyFormatter;
use serde_json::{Serializer, Value};

use crate::error::AppError;

const MAX_INPUT_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StructuredFormat {
    Json,
    Yaml,
    Toml,
}

#[derive(Debug, Deserialize)]
pub struct StructuredRequest {
    pub input: String,
    pub input_format: StructuredFormat,
    pub output_format: StructuredFormat,
    pub indent: Option<u8>,
    pub minify: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct StructuredResponse {
    pub output: String,
    pub valid: bool,
    pub input_bytes: usize,
    pub output_bytes: usize,
}

pub fn format_or_convert(req: &StructuredRequest) -> Result<StructuredResponse, AppError> {
    let trimmed = req.input.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation("Input cannot be empty.".to_string()));
    }
    if req.input.len() > MAX_INPUT_BYTES {
        return Err(AppError::Validation(
            "Input exceeds the 512 KiB limit.".to_string(),
        ));
    }

    let indent_spaces = req.indent.unwrap_or(2);
    if indent_spaces != 2 && indent_spaces != 4 {
        return Err(AppError::Validation(
            "Indent must be 2 or 4 spaces.".to_string(),
        ));
    }

    let value = parse_value(trimmed, req.input_format)?;
    let output = emit_value(
        &value,
        req.output_format,
        indent_spaces,
        req.minify.unwrap_or(false),
    )?;

    Ok(StructuredResponse {
        input_bytes: req.input.len(),
        output_bytes: output.len(),
        valid: true,
        output,
    })
}

fn parse_value(raw: &str, format: StructuredFormat) -> Result<Value, AppError> {
    match format {
        StructuredFormat::Json => serde_json::from_str::<Value>(raw).map_err(|err| {
            AppError::Validation(format!(
                "Invalid JSON at line {}, column {}: {}",
                err.line(),
                err.column(),
                err
            ))
        }),
        StructuredFormat::Yaml => serde_yaml_ng::from_str::<Value>(raw)
            .map_err(|err| AppError::Validation(format!("Invalid YAML: {err}"))),
        StructuredFormat::Toml => toml::from_str::<Value>(raw)
            .map_err(|err| AppError::Validation(format!("Invalid TOML: {err}"))),
    }
}

fn emit_value(
    value: &Value,
    format: StructuredFormat,
    indent_spaces: u8,
    minify: bool,
) -> Result<String, AppError> {
    match format {
        StructuredFormat::Json => {
            if minify {
                serde_json::to_string(value)
                    .map_err(|err| AppError::Internal(format!("JSON serialization failed: {err}")))
            } else {
                let indent_bytes: &[u8] = if indent_spaces == 4 { b"    " } else { b"  " };
                let mut buf = Vec::new();
                let formatter = PrettyFormatter::with_indent(indent_bytes);
                let mut serializer = Serializer::with_formatter(&mut buf, formatter);
                value
                    .serialize(&mut serializer)
                    .map_err(|err| AppError::Internal(format!("JSON formatting failed: {err}")))?;
                String::from_utf8(buf)
                    .map_err(|err| AppError::Internal(format!("UTF-8 error: {err}")))
            }
        }
        StructuredFormat::Yaml => serde_yaml_ng::to_string(value)
            .map_err(|err| AppError::Validation(format!("YAML conversion failed: {err}"))),
        StructuredFormat::Toml => {
            if !value.is_object() {
                return Err(AppError::Validation(
                    "TOML output requires an object/table at the root.".to_string(),
                ));
            }
            toml::to_string_pretty(value)
                .map_err(|err| AppError::Validation(format!("TOML conversion failed: {err}")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_between_json_yaml_and_toml() {
        let json_in = r#"{"name":"devbox","port":3000,"tags":["rust","axum"]}"#;
        let yaml_res = format_or_convert(&StructuredRequest {
            input: json_in.to_string(),
            input_format: StructuredFormat::Json,
            output_format: StructuredFormat::Yaml,
            indent: None,
            minify: None,
        })
        .expect("json to yaml");
        assert!(yaml_res.output.contains("name: devbox"));

        let toml_res = format_or_convert(&StructuredRequest {
            input: yaml_res.output,
            input_format: StructuredFormat::Yaml,
            output_format: StructuredFormat::Toml,
            indent: None,
            minify: None,
        })
        .expect("yaml to toml");
        assert!(toml_res.output.contains("port = 3000"));

        let json_min = format_or_convert(&StructuredRequest {
            input: toml_res.output,
            input_format: StructuredFormat::Toml,
            output_format: StructuredFormat::Json,
            indent: None,
            minify: Some(true),
        })
        .expect("toml to minified json");
        assert!(json_min.output.contains("\"name\":\"devbox\""));
    }

    #[test]
    fn rejects_invalid_json_and_array_to_toml() {
        let bad_json = format_or_convert(&StructuredRequest {
            input: "{ \"broken\": }".to_string(),
            input_format: StructuredFormat::Json,
            output_format: StructuredFormat::Json,
            indent: None,
            minify: None,
        })
        .expect_err("invalid json");
        assert!(matches!(bad_json, AppError::Validation(_)));

        let arr_toml = format_or_convert(&StructuredRequest {
            input: "[1, 2, 3]".to_string(),
            input_format: StructuredFormat::Json,
            output_format: StructuredFormat::Toml,
            indent: None,
            minify: None,
        })
        .expect_err("array cannot become toml root");
        assert!(matches!(arr_toml, AppError::Validation(_)));
    }
}
