use serde::{Deserialize, Serialize};
use tiny_keccak::{Hasher, Keccak};

use crate::error::AppError;

const GWEI_DECIMALS: usize = 9;
const ETH_DECIMALS: usize = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EvmUnit {
    Wei,
    Gwei,
    Ether,
}

#[derive(Debug, Deserialize)]
pub struct EvmUnitsRequest {
    pub amount: String,
    pub unit: EvmUnit,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvmUnitsResponse {
    pub wei: String,
    pub gwei: String,
    pub ether: String,
    pub wei_hex: String,
}

#[derive(Debug, Deserialize)]
pub struct EvmAddressRequest {
    pub address: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvmAddressResponse {
    pub input: String,
    pub checksummed: String,
    pub lowercase: String,
    pub input_matches_checksum: bool,
}

#[derive(Debug, Deserialize)]
pub struct EvmKeccakRequest {
    pub input: String,
    #[serde(default)]
    pub is_hex: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvmKeccakResponse {
    pub keccak256: String,
    pub selector_4byte: String,
    pub byte_length: usize,
}

#[derive(Debug, Deserialize)]
pub struct EvmCalldataRequest {
    pub calldata: String,
    #[serde(default)]
    pub signature: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalldataWord {
    pub index: usize,
    pub byte_offset: usize,
    pub raw_hex: String,
    pub as_address: Option<String>,
    pub as_uint_dec: Option<String>,
    pub ascii_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvmCalldataResponse {
    pub selector: String,
    pub signature_matches: Option<bool>,
    pub expected_selector: Option<String>,
    pub payload_bytes: usize,
    pub word_count: usize,
    pub trailing_hex: Option<String>,
    pub words: Vec<CalldataWord>,
}

pub fn keccak256_bytes(input: &[u8]) -> [u8; 32] {
    let mut hasher = Keccak::v256();
    let mut out = [0u8; 32];
    hasher.update(input);
    hasher.finalize(&mut out);
    out
}

pub fn convert_evm_units(req: &EvmUnitsRequest) -> Result<EvmUnitsResponse, AppError> {
    let raw = req.amount.trim().replace('_', "");
    if raw.is_empty() {
        return Err(AppError::Validation("Amount cannot be empty.".to_string()));
    }
    if raw.starts_with('-') {
        return Err(AppError::Validation(
            "Negative EVM amounts are not supported.".to_string(),
        ));
    }

    let decimals = match req.unit {
        EvmUnit::Wei => 0,
        EvmUnit::Gwei => GWEI_DECIMALS,
        EvmUnit::Ether => ETH_DECIMALS,
    };

    let wei = parse_scaled_u128(&raw, decimals)?;
    let gwei = format_scaled_u128(wei, GWEI_DECIMALS);
    let ether = format_scaled_u128(wei, ETH_DECIMALS);

    Ok(EvmUnitsResponse {
        wei: wei.to_string(),
        gwei,
        ether,
        wei_hex: format!("0x{wei:x}"),
    })
}

fn parse_scaled_u128(raw: &str, decimals: usize) -> Result<u128, AppError> {
    let parts: Vec<&str> = raw.split('.').collect();
    if parts.len() > 2 {
        return Err(AppError::Validation("Invalid decimal number.".to_string()));
    }

    let whole_str = if parts[0].is_empty() { "0" } else { parts[0] };
    let frac_str = if parts.len() == 2 { parts[1] } else { "" };

    if !whole_str.chars().all(|c| c.is_ascii_digit())
        || !frac_str.chars().all(|c| c.is_ascii_digit())
    {
        return Err(AppError::Validation(
            "Amount must contain only decimal digits and at most one dot.".to_string(),
        ));
    }
    if frac_str.len() > decimals {
        return Err(AppError::Validation(format!(
            "Too many fractional digits (max {decimals} decimals for selected unit)."
        )));
    }

    let mut padded_frac = String::with_capacity(decimals);
    padded_frac.push_str(frac_str);
    for _ in frac_str.len()..decimals {
        padded_frac.push('0');
    }

    let combined = format!("{whole_str}{padded_frac}");
    combined.parse::<u128>().map_err(|_| {
        AppError::Validation("Amount exceeds supported 128-bit wei precision.".to_string())
    })
}

fn format_scaled_u128(val: u128, decimals: usize) -> String {
    if decimals == 0 {
        return val.to_string();
    }
    let scale = 10_u128.pow(decimals as u32);
    let whole = val / scale;
    let frac = val % scale;
    if frac == 0 {
        return whole.to_string();
    }
    let frac_str = format!("{frac:0decimals$}");
    let trimmed = frac_str.trim_end_matches('0');
    format!("{whole}.{trimmed}")
}

pub fn checksum_eip55_address(raw: &str) -> Result<EvmAddressResponse, AppError> {
    let trimmed = raw.trim();
    let hex_part = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
        .unwrap_or(trimmed);

    if hex_part.len() != 40 || !hex_part.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::Validation(
            "EVM address must be 40 hex characters (with optional 0x prefix).".to_string(),
        ));
    }

    let lower = hex_part.to_ascii_lowercase();
    let hash_hex = hex::encode(keccak256_bytes(lower.as_bytes()));

    let mut checksummed = String::with_capacity(42);
    checksummed.push_str("0x");
    for (ch, hash_ch) in lower.chars().zip(hash_hex.chars()) {
        if ch.is_ascii_alphabetic() && hash_ch.to_digit(16).unwrap_or(0) >= 8 {
            checksummed.push(ch.to_ascii_uppercase());
        } else {
            checksummed.push(ch);
        }
    }

    let normalized_input = format!("0x{hex_part}");
    Ok(EvmAddressResponse {
        input: trimmed.to_string(),
        input_matches_checksum: normalized_input == checksummed,
        checksummed,
        lowercase: format!("0x{lower}"),
    })
}

pub fn compute_keccak(req: &EvmKeccakRequest) -> Result<EvmKeccakResponse, AppError> {
    let bytes = if req.is_hex {
        let stripped = req
            .input
            .trim()
            .strip_prefix("0x")
            .or_else(|| req.input.trim().strip_prefix("0X"))
            .unwrap_or(req.input.trim());
        hex::decode(stripped)
            .map_err(|err| AppError::Validation(format!("Invalid hex input: {err}")))?
    } else {
        req.input.as_bytes().to_vec()
    };

    let digest = keccak256_bytes(&bytes);
    let hex_digest = hex::encode(digest);
    let selector = format!("0x{}", &hex_digest[..8]);

    Ok(EvmKeccakResponse {
        keccak256: format!("0x{hex_digest}"),
        selector_4byte: selector,
        byte_length: bytes.len(),
    })
}

pub fn decode_calldata(req: &EvmCalldataRequest) -> Result<EvmCalldataResponse, AppError> {
    let compact: String = req
        .calldata
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let stripped = compact
        .strip_prefix("0x")
        .or_else(|| compact.strip_prefix("0X"))
        .unwrap_or(&compact);

    if stripped.len() < 8 {
        return Err(AppError::Validation(
            "Calldata must be at least 4 bytes (8 hex characters) for the function selector."
                .to_string(),
        ));
    }

    let bytes = hex::decode(stripped)
        .map_err(|err| AppError::Validation(format!("Invalid hex calldata: {err}")))?;

    let selector = format!("0x{}", hex::encode(&bytes[..4]));
    let (expected_selector, signature_matches) = match req
        .signature
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(sig) => {
            let digest = keccak256_bytes(sig.as_bytes());
            let exp = format!("0x{}", hex::encode(&digest[..4]));
            let matched = exp.eq_ignore_ascii_case(&selector);
            (Some(exp), Some(matched))
        }
        None => (None, None),
    };

    let payload = &bytes[4..];
    let mut words = Vec::new();
    let (chunks, remainder) = payload.as_chunks::<32>();

    for (idx, chunk) in chunks.iter().enumerate() {
        let raw_hex = format!("0x{}", hex::encode(chunk));

        // If leading 12 bytes are zero and remaining 20 bytes are non-zero, surface EIP-55 address hint
        let as_address =
            if chunk[..12].iter().all(|&b| b == 0) && chunk[12..].iter().any(|&b| b != 0) {
                checksum_eip55_address(&hex::encode(&chunk[12..]))
                    .ok()
                    .map(|a| a.checksummed)
            } else {
                None
            };

        // If leading 16 bytes are zero, format exact decimal u128
        let as_uint_dec = if chunk[..16].iter().all(|&b| b == 0) {
            let mut arr = [0u8; 16];
            arr.copy_from_slice(&chunk[16..]);
            Some(u128::from_be_bytes(arr).to_string())
        } else {
            None
        };

        let trimmed_zero: Vec<u8> = chunk.iter().copied().filter(|&b| b != 0).collect();
        let ascii_hint = if !trimmed_zero.is_empty()
            && trimmed_zero.iter().all(|&b| (0x20..=0x7e).contains(&b))
        {
            String::from_utf8(trimmed_zero).ok()
        } else {
            None
        };

        words.push(CalldataWord {
            index: idx,
            byte_offset: 4 + idx * 32,
            raw_hex,
            as_address,
            as_uint_dec,
            ascii_hint,
        });
    }

    let trailing_hex = if remainder.is_empty() {
        None
    } else {
        Some(format!("0x{}", hex::encode(remainder)))
    };

    Ok(EvmCalldataResponse {
        selector,
        signature_matches,
        expected_selector,
        payload_bytes: payload.len(),
        word_count: words.len(),
        trailing_hex,
        words,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evm_unit_converter_is_exact() {
        let res = convert_evm_units(&EvmUnitsRequest {
            amount: "1.5".to_string(),
            unit: EvmUnit::Ether,
        })
        .expect("convert");
        assert_eq!(res.wei, "1500000000000000000");
        assert_eq!(res.gwei, "1500000000");
        assert_eq!(res.ether, "1.5");
    }

    #[test]
    fn eip55_checksum_and_keccak_match_known_ethereum_vectors() {
        let addr =
            checksum_eip55_address("0x5aaeb6053f3e94c9b9a09f33669435e7ef1beaed").expect("eip55");
        assert_eq!(
            addr.checksummed,
            "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed"
        );
        assert!(!addr.input_matches_checksum);

        let transfer = compute_keccak(&EvmKeccakRequest {
            input: "transfer(address,uint256)".to_string(),
            is_hex: false,
        })
        .expect("keccak");
        assert_eq!(transfer.selector_4byte, "0xa9059cbb");
    }

    #[test]
    fn calldata_decoder_extracts_selector_address_and_uint() {
        let calldata = concat!(
            "0xa9059cbb",
            "0000000000000000000000005aaeb6053f3e94c9b9a09f33669435e7ef1beaed",
            "00000000000000000000000000000000000000000000000000000000000003e8"
        );
        let res = decode_calldata(&EvmCalldataRequest {
            calldata: calldata.to_string(),
            signature: Some("transfer(address,uint256)".to_string()),
        })
        .expect("decode");
        assert_eq!(res.selector, "0xa9059cbb");
        assert_eq!(res.signature_matches, Some(true));
        assert_eq!(res.word_count, 2);
        assert_eq!(
            res.words[0].as_address.as_deref(),
            Some("0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed")
        );
        assert_eq!(res.words[1].as_uint_dec.as_deref(), Some("1000"));
    }
}
