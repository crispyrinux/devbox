use std::collections::HashSet;
use std::str::FromStr;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{DateTime, Utc};
use jsonwebtoken::{decode, Algorithm, DecodingKey, Validation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::AppError;

#[derive(Debug, Deserialize)]
pub struct JwtInspectRequest {
    pub token: String,
    pub secret_or_pem: Option<String>,
    pub algorithm: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtTimingInfo {
    pub iat: Option<String>,
    pub nbf: Option<String>,
    pub exp: Option<String>,
    pub status: &'static str,
    pub expires_in_secs: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtInspectResponse {
    pub algorithm: String,
    pub header: Value,
    pub claims: Value,
    pub timing: JwtTimingInfo,
    pub verification_status: &'static str,
    pub verification_detail: String,
}

pub fn inspect_jwt(req: &JwtInspectRequest) -> Result<JwtInspectResponse, AppError> {
    let token = req.token.trim();
    if token.is_empty() {
        return Err(AppError::Validation(
            "JWT token cannot be empty.".to_string(),
        ));
    }

    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return Err(AppError::Validation(
            "JWT must contain 3 dot-separated segments (header.payload.signature).".to_string(),
        ));
    }

    let header = decode_segment_json(parts[0], "header")?;
    let claims = decode_segment_json(parts[1], "payload")?;

    let header_alg = header
        .get("alg")
        .and_then(Value::as_str)
        .unwrap_or("unknown")
        .to_string();

    let timing = evaluate_timing(&claims, Utc::now());

    let provided_key = req
        .secret_or_pem
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());

    let (verification_status, verification_detail) = match provided_key {
        None => (
            "unverified",
            "No secret or public key provided. Showing decoded header and claims only.".to_string(),
        ),
        Some(key_material) => {
            let requested_alg = req
                .algorithm
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .unwrap_or(header_alg.as_str());

            verify_signature(token, key_material, requested_alg, timing.status)
        }
    };

    Ok(JwtInspectResponse {
        algorithm: header_alg,
        header,
        claims,
        timing,
        verification_status,
        verification_detail,
    })
}

fn decode_segment_json(segment: &str, label: &str) -> Result<Value, AppError> {
    let trimmed = segment.trim_end_matches('=');
    let bytes = URL_SAFE_NO_PAD
        .decode(trimmed)
        .map_err(|err| AppError::Validation(format!("Invalid Base64URL in JWT {label}: {err}")))?;

    serde_json::from_slice(&bytes)
        .map_err(|err| AppError::Validation(format!("Invalid JSON in JWT {label}: {err}")))
}

fn evaluate_timing(claims: &Value, now: DateTime<Utc>) -> JwtTimingInfo {
    let iat_ts = extract_timestamp(claims, "iat");
    let nbf_ts = extract_timestamp(claims, "nbf");
    let exp_ts = extract_timestamp(claims, "exp");

    let now_ts = now.timestamp();
    let expires_in_secs = exp_ts.map(|exp| exp - now_ts);

    let status = if let Some(nbf) = nbf_ts {
        if now_ts < nbf {
            "not_yet_valid"
        } else if let Some(exp) = exp_ts {
            if now_ts >= exp {
                "expired"
            } else {
                "active"
            }
        } else {
            "no_expiry"
        }
    } else if let Some(exp) = exp_ts {
        if now_ts >= exp {
            "expired"
        } else {
            "active"
        }
    } else {
        "no_expiry"
    };

    JwtTimingInfo {
        iat: iat_ts.and_then(format_unix_ts),
        nbf: nbf_ts.and_then(format_unix_ts),
        exp: exp_ts.and_then(format_unix_ts),
        status,
        expires_in_secs,
    }
}

fn extract_timestamp(claims: &Value, field: &str) -> Option<i64> {
    let raw = claims.get(field)?;
    if let Some(val) = raw.as_i64() {
        return Some(val);
    }
    raw.as_f64().map(|val| val as i64)
}

fn format_unix_ts(ts: i64) -> Option<String> {
    DateTime::<Utc>::from_timestamp(ts, 0).map(|dt| dt.to_rfc3339())
}

fn verify_signature(
    token: &str,
    key_material: &str,
    alg_name: &str,
    timing_status: &str,
) -> (&'static str, String) {
    if alg_name.eq_ignore_ascii_case("none") {
        return (
            "invalid",
            "Unsigned 'none' algorithm cannot be verified.".to_string(),
        );
    }

    let Ok(algorithm) = Algorithm::from_str(alg_name) else {
        return (
            "invalid",
            format!("Unsupported JWT algorithm '{alg_name}'."),
        );
    };

    let decoding_key = match build_decoding_key(algorithm, key_material) {
        Ok(key) => key,
        Err(detail) => return ("invalid", detail),
    };

    // Disable exp/nbf/aud rejection here so signature validity is reported independently of expiry.
    let mut validation = Validation::new(algorithm);
    validation.validate_exp = false;
    validation.validate_nbf = false;
    validation.validate_aud = false;
    validation.required_spec_claims = HashSet::new();

    match decode::<Value>(token, &decoding_key, &validation) {
        Ok(_) => {
            let note = match timing_status {
                "expired" => format!("Signature verified ({alg_name}), but token is expired."),
                "not_yet_valid" => {
                    format!("Signature verified ({alg_name}), but token nbf is in the future.")
                }
                _ => format!("Signature verified ({alg_name})."),
            };
            ("valid", note)
        }
        Err(err) => ("invalid", format!("Signature verification failed: {err}")),
    }
}

fn build_decoding_key(algorithm: Algorithm, key_material: &str) -> Result<DecodingKey, String> {
    match algorithm {
        Algorithm::HS256 | Algorithm::HS384 | Algorithm::HS512 => {
            Ok(DecodingKey::from_secret(key_material.as_bytes()))
        }
        Algorithm::RS256
        | Algorithm::RS384
        | Algorithm::RS512
        | Algorithm::PS256
        | Algorithm::PS384
        | Algorithm::PS512 => DecodingKey::from_rsa_pem(key_material.as_bytes())
            .map_err(|err| format!("Invalid RSA public key PEM: {err}")),
        Algorithm::ES256 | Algorithm::ES384 => DecodingKey::from_ec_pem(key_material.as_bytes())
            .map_err(|err| format!("Invalid EC public key PEM: {err}")),
        Algorithm::EdDSA => DecodingKey::from_ed_pem(key_material.as_bytes())
            .map_err(|err| format!("Invalid EdDSA public key PEM: {err}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonwebtoken::{encode, EncodingKey, Header};
    use serde_json::json;

    fn sign_hs256(claims: Value, secret: &str) -> String {
        encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &EncodingKey::from_secret(secret.as_bytes()),
        )
        .expect("sign hs256 token")
    }

    #[test]
    fn verifies_valid_and_invalid_hs256_tokens() {
        let exp = Utc::now().timestamp() + 3600;
        let token = sign_hs256(
            json!({ "sub": "user-1", "role": "admin", "exp": exp }),
            "dev-secret",
        );

        let valid = inspect_jwt(&JwtInspectRequest {
            token: token.clone(),
            secret_or_pem: Some("dev-secret".to_string()),
            algorithm: None,
        })
        .expect("inspect valid");
        assert_eq!(valid.verification_status, "valid");
        assert_eq!(valid.timing.status, "active");
        assert_eq!(valid.claims["role"], "admin");

        let invalid = inspect_jwt(&JwtInspectRequest {
            token: token.clone(),
            secret_or_pem: Some("wrong-secret".to_string()),
            algorithm: None,
        })
        .expect("inspect invalid");
        assert_eq!(invalid.verification_status, "invalid");

        let unverified = inspect_jwt(&JwtInspectRequest {
            token,
            secret_or_pem: None,
            algorithm: None,
        })
        .expect("inspect unverified");
        assert_eq!(unverified.verification_status, "unverified");
    }

    #[test]
    fn verifies_expired_signature_independently_from_expiry_status() {
        let exp = Utc::now().timestamp() - 120;
        let token = sign_hs256(json!({ "sub": "user-2", "exp": exp }), "my-secret");

        let res = inspect_jwt(&JwtInspectRequest {
            token,
            secret_or_pem: Some("my-secret".to_string()),
            algorithm: None,
        })
        .expect("inspect expired");

        assert_eq!(res.verification_status, "valid");
        assert_eq!(res.timing.status, "expired");
    }

    #[test]
    fn rejects_malformed_jwt_segments() {
        let err = inspect_jwt(&JwtInspectRequest {
            token: "only.two".to_string(),
            secret_or_pem: None,
            algorithm: None,
        })
        .expect_err("should fail");
        assert!(matches!(err, AppError::Validation(_)));
    }
}
