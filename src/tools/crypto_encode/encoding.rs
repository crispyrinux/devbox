use base64::engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine;
use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

// Follow RFC 3986 unreserved set: keep A-Z, a-z, 0-9, '-', '_', '.', '~' unencoded.
const URL_ENCODE_SET: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CodecKind {
    Base64,
    Base64Url,
    Hex,
    Url,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TransformMode {
    Encode,
    Decode,
}

#[derive(Debug, Deserialize)]
pub struct EncodeRequest {
    pub mode: TransformMode,
    pub codec: CodecKind,
    pub input: String,
}

#[derive(Debug, Serialize)]
pub struct EncodeResponse {
    pub output: String,
    pub input_bytes: usize,
    pub output_bytes: usize,
}

pub fn transform(req: &EncodeRequest) -> Result<EncodeResponse, AppError> {
    let input_bytes = req.input.len();
    let output = match (req.codec, req.mode) {
        (CodecKind::Base64, TransformMode::Encode) => STANDARD.encode(req.input.as_bytes()),
        (CodecKind::Base64, TransformMode::Decode) => {
            let trimmed: String = req.input.chars().filter(|ch| !ch.is_whitespace()).collect();
            let bytes = STANDARD
                .decode(&trimmed)
                .map_err(|err| AppError::Validation(format!("Invalid Base64 input: {err}")))?;
            bytes_to_utf8(bytes)?
        }
        (CodecKind::Base64Url, TransformMode::Encode) => {
            URL_SAFE_NO_PAD.encode(req.input.as_bytes())
        }
        (CodecKind::Base64Url, TransformMode::Decode) => {
            let trimmed: String = req.input.chars().filter(|ch| !ch.is_whitespace()).collect();
            let decoded = if trimmed.contains('=') {
                URL_SAFE.decode(&trimmed)
            } else {
                URL_SAFE_NO_PAD.decode(&trimmed)
            }
            .map_err(|err| AppError::Validation(format!("Invalid Base64URL input: {err}")))?;
            bytes_to_utf8(decoded)?
        }
        (CodecKind::Hex, TransformMode::Encode) => hex::encode(req.input.as_bytes()),
        (CodecKind::Hex, TransformMode::Decode) => {
            let trimmed: String = req.input.chars().filter(|ch| !ch.is_whitespace()).collect();
            let bytes = hex::decode(&trimmed)
                .map_err(|err| AppError::Validation(format!("Invalid Hex input: {err}")))?;
            bytes_to_utf8(bytes)?
        }
        (CodecKind::Url, TransformMode::Encode) => {
            utf8_percent_encode(&req.input, URL_ENCODE_SET).to_string()
        }
        (CodecKind::Url, TransformMode::Decode) => percent_decode_str(&req.input)
            .decode_utf8()
            .map_err(|_| {
                AppError::Validation("Decoded URL bytes are not valid UTF-8.".to_string())
            })?
            .into_owned(),
    };

    let output_bytes = output.len();
    Ok(EncodeResponse {
        output,
        input_bytes,
        output_bytes,
    })
}

fn bytes_to_utf8(bytes: Vec<u8>) -> Result<String, AppError> {
    String::from_utf8(bytes)
        .map_err(|_| AppError::Validation("Decoded bytes are not valid UTF-8.".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_all_codecs() {
        let sample = "hello devbox? a=1&b=2/3~";

        for codec in [
            CodecKind::Base64,
            CodecKind::Base64Url,
            CodecKind::Hex,
            CodecKind::Url,
        ] {
            let encoded = transform(&EncodeRequest {
                mode: TransformMode::Encode,
                codec,
                input: sample.to_string(),
            })
            .expect("encode");

            let decoded = transform(&EncodeRequest {
                mode: TransformMode::Decode,
                codec,
                input: encoded.output,
            })
            .expect("decode");

            assert_eq!(decoded.output, sample);
        }
    }

    #[test]
    fn rejects_invalid_hex_and_base64() {
        let hex_err = transform(&EncodeRequest {
            mode: TransformMode::Decode,
            codec: CodecKind::Hex,
            input: "xyz1".to_string(),
        })
        .expect_err("invalid hex");
        assert!(matches!(hex_err, AppError::Validation(_)));

        let b64_err = transform(&EncodeRequest {
            mode: TransformMode::Decode,
            codec: CodecKind::Base64,
            input: "@@@".to_string(),
        })
        .expect_err("invalid base64");
        assert!(matches!(b64_err, AppError::Validation(_)));
    }
}
