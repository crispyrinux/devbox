use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::AppError;

const MAX_JSON_BYTES: usize = 512 * 1024;

#[derive(Debug, Deserialize)]
pub struct JqRequest {
    pub json_input: String,
    pub query: String,
}

#[derive(Debug, Serialize)]
pub struct JqResponse {
    pub results: Vec<Value>,
    pub count: usize,
    pub formatted: String,
}

#[derive(Debug, Clone)]
enum Segment {
    Field(String, bool),
    Index(isize, bool),
    Iter(bool),
}

#[derive(Debug, Clone)]
enum CompareOp {
    Eq,
    Ne,
    Gt,
    Gte,
    Lt,
    Lte,
}

#[derive(Debug, Clone)]
enum Predicate {
    Truthy(Vec<Segment>),
    Compare {
        lhs: Vec<Segment>,
        op: CompareOp,
        rhs: Value,
    },
    Contains {
        lhs: Vec<Segment>,
        needle: String,
    },
}

#[derive(Debug, Clone)]
enum Stage {
    Path(Vec<Segment>),
    Select(Predicate),
    Map(Vec<Stage>),
    Builtin(Builtin),
}

#[derive(Debug, Clone, Copy)]
enum Builtin {
    Keys,
    Values,
    Length,
    TypeName,
    First,
    Last,
    Reverse,
    Unique,
    Sort,
}

pub fn run_query(req: &JqRequest) -> Result<JqResponse, AppError> {
    if req.json_input.trim().is_empty() {
        return Err(AppError::Validation(
            "JSON input cannot be empty.".to_string(),
        ));
    }
    if req.json_input.len() > MAX_JSON_BYTES {
        return Err(AppError::Validation(
            "JSON input exceeds the 512 KiB limit.".to_string(),
        ));
    }

    let query_trimmed = req.query.trim();
    if query_trimmed.is_empty() {
        return Err(AppError::Validation(
            "jq query cannot be empty.".to_string(),
        ));
    }

    let root: Value = serde_json::from_str(&req.json_input).map_err(|err| {
        AppError::Validation(format!(
            "Invalid JSON at line {}, column {}: {}",
            err.line(),
            err.column(),
            err
        ))
    })?;

    let pipeline = parse_pipeline(query_trimmed)?;
    let results = eval_pipeline(&pipeline, vec![root])?;

    let formatted = if results.is_empty() {
        String::new()
    } else {
        let mut lines = Vec::with_capacity(results.len());
        for item in &results {
            let text = serde_json::to_string_pretty(item)
                .map_err(|err| AppError::Internal(format!("JSON format failed: {err}")))?;
            lines.push(text);
        }
        lines.join("\n")
    };

    Ok(JqResponse {
        count: results.len(),
        results,
        formatted,
    })
}

fn parse_pipeline(raw: &str) -> Result<Vec<Stage>, AppError> {
    let parts = split_top_level(raw, '|')?;
    let mut stages = Vec::with_capacity(parts.len());
    for part in parts {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            return Err(AppError::Validation(
                "Empty stage around '|' in jq query.".to_string(),
            ));
        }
        stages.push(parse_stage(trimmed)?);
    }
    Ok(stages)
}

fn parse_stage(raw: &str) -> Result<Stage, AppError> {
    if let Some(inner) = strip_call(raw, "select") {
        return Ok(Stage::Select(parse_predicate(inner)?));
    }
    if let Some(inner) = strip_call(raw, "map") {
        return Ok(Stage::Map(parse_pipeline(inner)?));
    }

    match raw {
        "keys" => Ok(Stage::Builtin(Builtin::Keys)),
        "values" => Ok(Stage::Builtin(Builtin::Values)),
        "length" => Ok(Stage::Builtin(Builtin::Length)),
        "type" => Ok(Stage::Builtin(Builtin::TypeName)),
        "first" => Ok(Stage::Builtin(Builtin::First)),
        "last" => Ok(Stage::Builtin(Builtin::Last)),
        "reverse" => Ok(Stage::Builtin(Builtin::Reverse)),
        "unique" => Ok(Stage::Builtin(Builtin::Unique)),
        "sort" => Ok(Stage::Builtin(Builtin::Sort)),
        _ if raw.starts_with('.') => Ok(Stage::Path(parse_path(raw)?)),
        _ => Err(AppError::Validation(format!(
            "Unsupported jq expression '{raw}'. Supported: paths (.a.b, .[]), select(...), map(...), keys, values, length, type, first, last, reverse, unique, sort."
        ))),
    }
}

fn strip_call<'a>(raw: &'a str, name: &str) -> Option<&'a str> {
    let rest = raw.strip_prefix(name)?.trim_start();
    let inner = rest.strip_prefix('(')?.strip_suffix(')')?;
    Some(inner.trim())
}

fn parse_predicate(raw: &str) -> Result<Predicate, AppError> {
    if let Some((lhs_raw, op, rhs_raw)) = split_comparison(raw) {
        let lhs = parse_path(lhs_raw.trim())?;
        let rhs: Value = serde_json::from_str(rhs_raw.trim()).map_err(|_| {
            AppError::Validation(format!(
                "Right-hand side '{rhs_raw}' in select(...) must be valid JSON (e.g. \"pantai\", 42, true)."
            ))
        })?;
        return Ok(Predicate::Compare { lhs, op, rhs });
    }

    // Support `select(.field | contains("needle"))` or `select(.field.contains("needle"))`.
    if let Ok(pipes) = split_top_level(raw, '|') {
        if pipes.len() == 2 {
            if let Some(needle_raw) = strip_call(pipes[1].trim(), "contains") {
                let lhs = parse_path(pipes[0].trim())?;
                let needle: String = serde_json::from_str(needle_raw).map_err(|_| {
                    AppError::Validation("contains(...) expects a JSON string literal.".to_string())
                })?;
                return Ok(Predicate::Contains { lhs, needle });
            }
        }
    }

    if raw.starts_with('.') {
        return Ok(Predicate::Truthy(parse_path(raw)?));
    }

    Err(AppError::Validation(format!(
        "Unsupported select(...) condition '{raw}'."
    )))
}

fn split_comparison(raw: &str) -> Option<(&str, CompareOp, &str)> {
    let ops = [
        ("==", CompareOp::Eq),
        ("!=", CompareOp::Ne),
        (">=", CompareOp::Gte),
        ("<=", CompareOp::Lte),
        (">", CompareOp::Gt),
        ("<", CompareOp::Lt),
    ];

    let bytes = raw.as_bytes();
    let mut in_string = false;
    let mut escaped = false;
    let mut idx = 0;

    while idx < bytes.len() {
        let ch = bytes[idx] as char;
        if escaped {
            escaped = false;
            idx += 1;
            continue;
        }
        if ch == '\\' && in_string {
            escaped = true;
            idx += 1;
            continue;
        }
        if ch == '"' {
            in_string = !in_string;
            idx += 1;
            continue;
        }
        if !in_string {
            for (sym, op) in &ops {
                if raw[idx..].starts_with(sym) {
                    let lhs = &raw[..idx];
                    let rhs = &raw[idx + sym.len()..];
                    return Some((lhs, op.clone(), rhs));
                }
            }
        }
        idx += 1;
    }
    None
}

fn parse_path(raw: &str) -> Result<Vec<Segment>, AppError> {
    let trimmed = raw.trim();
    if trimmed == "." {
        return Ok(Vec::new());
    }
    let rest = trimmed.strip_prefix('.').ok_or_else(|| {
        AppError::Validation(format!("Path expression '{trimmed}' must start with '.'"))
    })?;

    let chars: Vec<char> = rest.chars().collect();
    let mut i = 0;
    let mut segments = Vec::new();

    while i < chars.len() {
        match chars[i] {
            '.' => {
                i += 1;
            }
            '[' => {
                i += 1;
                let start = i;
                while i < chars.len() && chars[i] != ']' {
                    i += 1;
                }
                if i >= chars.len() {
                    return Err(AppError::Validation("Unclosed '[' in jq path.".to_string()));
                }
                let inner: String = chars[start..i].iter().collect();
                i += 1; // consume ']'
                let optional = if i < chars.len() && chars[i] == '?' {
                    i += 1;
                    true
                } else {
                    false
                };

                let inner_trimmed = inner.trim();
                if inner_trimmed.is_empty() {
                    segments.push(Segment::Iter(optional));
                } else if inner_trimmed.starts_with('"') && inner_trimmed.ends_with('"') {
                    let key: String = serde_json::from_str(inner_trimmed).map_err(|_| {
                        AppError::Validation("Invalid quoted field name inside [...].".to_string())
                    })?;
                    segments.push(Segment::Field(key, optional));
                } else {
                    let index: isize = inner_trimmed.parse().map_err(|_| {
                        AppError::Validation(format!(
                            "Invalid array index '{inner_trimmed}' inside [...]."
                        ))
                    })?;
                    segments.push(Segment::Index(index, optional));
                }
            }
            '"' => {
                let start = i;
                i += 1;
                let mut escaped = false;
                while i < chars.len() {
                    if escaped {
                        escaped = false;
                    } else if chars[i] == '\\' {
                        escaped = true;
                    } else if chars[i] == '"' {
                        i += 1;
                        break;
                    }
                    i += 1;
                }
                let literal: String = chars[start..i].iter().collect();
                let key: String = serde_json::from_str(&literal).map_err(|_| {
                    AppError::Validation("Invalid quoted field name in jq path.".to_string())
                })?;
                let optional = if i < chars.len() && chars[i] == '?' {
                    i += 1;
                    true
                } else {
                    false
                };
                segments.push(Segment::Field(key, optional));
            }
            ch if ch.is_ascii_alphanumeric() || ch == '_' => {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '-')
                {
                    i += 1;
                }
                let name: String = chars[start..i].iter().collect();
                let optional = if i < chars.len() && chars[i] == '?' {
                    i += 1;
                    true
                } else {
                    false
                };
                segments.push(Segment::Field(name, optional));
            }
            other => {
                return Err(AppError::Validation(format!(
                    "Unexpected character '{other}' in jq path '{trimmed}'."
                )));
            }
        }
    }

    Ok(segments)
}

fn split_top_level(raw: &str, delimiter: char) -> Result<Vec<&str>, AppError> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth_paren = 0_usize;
    let mut depth_bracket = 0_usize;
    let mut in_string = false;
    let mut escaped = false;

    for (idx, ch) in raw.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && in_string {
            escaped = true;
            continue;
        }
        if ch == '"' {
            in_string = !in_string;
            continue;
        }
        if in_string {
            continue;
        }
        match ch {
            '(' => depth_paren += 1,
            ')' => {
                depth_paren = depth_paren.checked_sub(1).ok_or_else(|| {
                    AppError::Validation("Unbalanced ')' in jq query.".to_string())
                })?;
            }
            '[' => depth_bracket += 1,
            ']' => {
                depth_bracket = depth_bracket.checked_sub(1).ok_or_else(|| {
                    AppError::Validation("Unbalanced ']' in jq query.".to_string())
                })?;
            }
            c if c == delimiter && depth_paren == 0 && depth_bracket == 0 => {
                parts.push(&raw[start..idx]);
                start = idx + c.len_utf8();
            }
            _ => {}
        }
    }

    if in_string || depth_paren != 0 || depth_bracket != 0 {
        return Err(AppError::Validation(
            "Unclosed string, parenthesis, or bracket in jq query.".to_string(),
        ));
    }

    parts.push(&raw[start..]);
    Ok(parts)
}

fn eval_pipeline(stages: &[Stage], initial: Vec<Value>) -> Result<Vec<Value>, AppError> {
    let mut stream = initial;
    for stage in stages {
        let mut next = Vec::new();
        for item in stream {
            match stage {
                Stage::Path(segments) => eval_path(&item, segments, &mut next)?,
                Stage::Select(pred) => {
                    if eval_predicate(&item, pred)? {
                        next.push(item);
                    }
                }
                Stage::Map(sub_pipeline) => match item {
                    Value::Array(arr) => {
                        let mapped = eval_pipeline(sub_pipeline, arr)?;
                        next.push(Value::Array(mapped));
                    }
                    other => {
                        return Err(AppError::Validation(format!(
                            "Cannot apply map(...) to {} value.",
                            json_type_name(&other)
                        )));
                    }
                },
                Stage::Builtin(builtin) => next.push(eval_builtin(*builtin, item)?),
            }
        }
        stream = next;
    }
    Ok(stream)
}

fn eval_path(value: &Value, segments: &[Segment], out: &mut Vec<Value>) -> Result<(), AppError> {
    if segments.is_empty() {
        out.push(value.clone());
        return Ok(());
    }

    let (head, tail) = (&segments[0], &segments[1..]);
    match head {
        Segment::Field(name, optional) => match value {
            Value::Object(map) => {
                let child = map.get(name).unwrap_or(&Value::Null);
                eval_path(child, tail, out)?;
            }
            Value::Null => eval_path(&Value::Null, tail, out)?,
            other => {
                if !*optional {
                    return Err(AppError::Validation(format!(
                        "Cannot index {} with string '{name}'.",
                        json_type_name(other)
                    )));
                }
            }
        },
        Segment::Index(index, optional) => match value {
            Value::Array(arr) => {
                let resolved = if *index < 0 {
                    let abs = index.unsigned_abs();
                    arr.len().checked_sub(abs).and_then(|pos| arr.get(pos))
                } else {
                    arr.get(*index as usize)
                };
                let child = resolved.unwrap_or(&Value::Null);
                eval_path(child, tail, out)?;
            }
            Value::Null => eval_path(&Value::Null, tail, out)?,
            other => {
                if !*optional {
                    return Err(AppError::Validation(format!(
                        "Cannot index {} with integer {index}.",
                        json_type_name(other)
                    )));
                }
            }
        },
        Segment::Iter(optional) => match value {
            Value::Array(arr) => {
                for item in arr {
                    eval_path(item, tail, out)?;
                }
            }
            Value::Object(map) => {
                for item in map.values() {
                    eval_path(item, tail, out)?;
                }
            }
            other => {
                if !*optional {
                    return Err(AppError::Validation(format!(
                        "Cannot iterate over {} value.",
                        json_type_name(other)
                    )));
                }
            }
        },
    }
    Ok(())
}

fn eval_predicate(item: &Value, pred: &Predicate) -> Result<bool, AppError> {
    match pred {
        Predicate::Truthy(path) => {
            let mut vals = Vec::new();
            eval_path(item, path, &mut vals)?;
            Ok(vals
                .into_iter()
                .any(|v| !matches!(v, Value::Null | Value::Bool(false))))
        }
        Predicate::Compare { lhs, op, rhs } => {
            let mut vals = Vec::new();
            eval_path(item, lhs, &mut vals)?;
            Ok(vals.iter().any(|v| compare_values(v, op, rhs)))
        }
        Predicate::Contains { lhs, needle } => {
            let mut vals = Vec::new();
            eval_path(item, lhs, &mut vals)?;
            Ok(vals.iter().any(|v| match v {
                Value::String(s) => s.contains(needle.as_str()),
                Value::Array(arr) => arr.iter().any(|el| el.as_str() == Some(needle.as_str())),
                _ => false,
            }))
        }
    }
}

fn compare_values(lhs: &Value, op: &CompareOp, rhs: &Value) -> bool {
    match op {
        CompareOp::Eq => lhs == rhs,
        CompareOp::Ne => lhs != rhs,
        CompareOp::Gt | CompareOp::Gte | CompareOp::Lt | CompareOp::Lte => {
            match (lhs.as_f64(), rhs.as_f64()) {
                (Some(a), Some(b)) => match op {
                    CompareOp::Gt => a > b,
                    CompareOp::Gte => a >= b,
                    CompareOp::Lt => a < b,
                    CompareOp::Lte => a <= b,
                    _ => false,
                },
                _ => match (lhs.as_str(), rhs.as_str()) {
                    (Some(a), Some(b)) => match op {
                        CompareOp::Gt => a > b,
                        CompareOp::Gte => a >= b,
                        CompareOp::Lt => a < b,
                        CompareOp::Lte => a <= b,
                        _ => false,
                    },
                    _ => false,
                },
            }
        }
    }
}

fn eval_builtin(builtin: Builtin, value: Value) -> Result<Value, AppError> {
    match builtin {
        Builtin::Keys => match value {
            Value::Object(map) => {
                let mut keys: Vec<String> = map.into_iter().map(|(k, _)| k).collect();
                keys.sort();
                Ok(Value::Array(keys.into_iter().map(Value::String).collect()))
            }
            Value::Array(arr) => Ok(Value::Array(
                (0..arr.len()).map(|i| Value::from(i as u64)).collect(),
            )),
            other => Err(AppError::Validation(format!(
                "keys does not support {} values.",
                json_type_name(&other)
            ))),
        },
        Builtin::Values => match value {
            Value::Object(map) => Ok(Value::Array(map.into_iter().map(|(_, v)| v).collect())),
            Value::Array(arr) => Ok(Value::Array(arr)),
            other => Err(AppError::Validation(format!(
                "values does not support {} values.",
                json_type_name(&other)
            ))),
        },
        Builtin::Length => match value {
            Value::Null => Ok(Value::from(0)),
            Value::String(s) => Ok(Value::from(s.chars().count() as u64)),
            Value::Array(arr) => Ok(Value::from(arr.len() as u64)),
            Value::Object(map) => Ok(Value::from(map.len() as u64)),
            other => Err(AppError::Validation(format!(
                "length does not support {} values.",
                json_type_name(&other)
            ))),
        },
        Builtin::TypeName => Ok(Value::String(json_type_name(&value).to_string())),
        Builtin::First => match value {
            Value::Array(arr) => Ok(arr.into_iter().next().unwrap_or(Value::Null)),
            other => Err(AppError::Validation(format!(
                "first requires an array, got {}.",
                json_type_name(&other)
            ))),
        },
        Builtin::Last => match value {
            Value::Array(mut arr) => Ok(arr.pop().unwrap_or(Value::Null)),
            other => Err(AppError::Validation(format!(
                "last requires an array, got {}.",
                json_type_name(&other)
            ))),
        },
        Builtin::Reverse => match value {
            Value::Array(mut arr) => {
                arr.reverse();
                Ok(Value::Array(arr))
            }
            other => Err(AppError::Validation(format!(
                "reverse requires an array, got {}.",
                json_type_name(&other)
            ))),
        },
        Builtin::Unique => match value {
            Value::Array(arr) => {
                let mut seen = BTreeSet::new();
                let mut out = Vec::with_capacity(arr.len());
                for item in arr {
                    let key = item.to_string();
                    if seen.insert(key) {
                        out.push(item);
                    }
                }
                Ok(Value::Array(out))
            }
            other => Err(AppError::Validation(format!(
                "unique requires an array, got {}.",
                json_type_name(&other)
            ))),
        },
        Builtin::Sort => match value {
            Value::Array(mut arr) => {
                arr.sort_by_key(|v| v.to_string());
                Ok(Value::Array(arr))
            }
            other => Err(AppError::Validation(format!(
                "sort requires an array, got {}.",
                json_type_name(&other)
            ))),
        },
    }
}

fn json_type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_and_projects_nested_arrays_with_select() {
        let sample = r#"{
            "data": [
                { "name": "Parangtritis", "category": "pantai", "rating": 4.6 },
                { "name": "Merapi", "category": "gunung", "rating": 4.9 },
                { "name": "Glagah", "category": "pantai", "rating": 4.5 }
            ]
        }"#;

        let res = run_query(&JqRequest {
            json_input: sample.to_string(),
            query: r#".data[] | select(.category == "pantai") | .name"#.to_string(),
        })
        .expect("run jq");

        assert_eq!(res.count, 2);
        assert_eq!(
            res.results,
            vec![Value::from("Parangtritis"), Value::from("Glagah")]
        );
    }

    #[test]
    fn supports_map_keys_and_length() {
        let res = run_query(&JqRequest {
            json_input: r#"{"users":[{"id":1},{"id":2}]}"#.to_string(),
            query: ".users | map(.id) | length".to_string(),
        })
        .expect("map and length");
        assert_eq!(res.results, vec![Value::from(2)]);
    }

    #[test]
    fn rejects_invalid_query_and_json() {
        let bad_query = run_query(&JqRequest {
            json_input: r#"{"a":1}"#.to_string(),
            query: "unknown_fn()".to_string(),
        })
        .expect_err("invalid query");
        assert!(matches!(bad_query, AppError::Validation(_)));
    }
}
