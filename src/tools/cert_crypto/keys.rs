use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use ed25519_dalek::SigningKey as EdSigningKey;
use p256::ecdsa::SigningKey as P256SigningKey;
use pkcs8::{EncodePrivateKey, EncodePublicKey, LineEnding};
use rand::rngs::OsRng;
use rsa::traits::{PrivateKeyParts, PublicKeyParts};
use rsa::{RsaPrivateKey, RsaPublicKey};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret as X25519StaticSecret};

use crate::error::AppError;

pub const EPHEMERAL_KEY_NOTICE: &str =
    "Generated locally in memory only. DevBox never saves private keys to disk or SQLite.";

// RFC 8410 ASN.1 DER prefixes for X25519 (OID 1.3.101.110)
const X25519_PKCS8_PREFIX: &[u8] = &[
    0x30, 0x2e, 0x02, 0x01, 0x00, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x6e, 0x04, 0x22, 0x04, 0x20,
];
const X25519_SPKI_PREFIX: &[u8] = &[
    0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x6e, 0x03, 0x21, 0x00,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyAlgorithm {
    #[default]
    Ed25519,
    X25519,
    EcdsaP256,
    #[serde(rename = "rsa_2048")]
    Rsa2048,
    #[serde(rename = "rsa_4096")]
    Rsa4096,
}

impl KeyAlgorithm {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ed25519 => "ed25519",
            Self::X25519 => "x25519",
            Self::EcdsaP256 => "ecdsa_p256",
            Self::Rsa2048 => "rsa_2048",
            Self::Rsa4096 => "rsa_4096",
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct GenerateKeypairRequest {
    #[serde(default)]
    pub algorithm: KeyAlgorithm,
}

#[derive(Debug, Clone, Serialize)]
pub struct GenerateKeypairResponse {
    pub algorithm: String,
    pub key_bits: usize,
    pub private_key_pem: String,
    pub public_key_pem: String,
    pub public_jwk: Value,
    pub private_jwk: Value,
    pub fingerprint_sha256: String,
    pub ephemeral_notice: &'static str,
}

pub fn format_colon_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

pub fn sha256_colon_fingerprint(der: &[u8]) -> String {
    let digest = Sha256::digest(der);
    format_colon_hex(&digest)
}

fn b64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn encode_pem_block(label: &str, der: &[u8]) -> String {
    let b64 = STANDARD.encode(der);
    let mut out = String::with_capacity(b64.len() + label.len() * 2 + 40);
    out.push_str("-----BEGIN ");
    out.push_str(label);
    out.push_str("-----\n");
    for chunk in b64.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(chunk).unwrap_or_default());
        out.push('\n');
    }
    out.push_str("-----END ");
    out.push_str(label);
    out.push_str("-----\n");
    out
}

pub fn generate_keypair(alg: KeyAlgorithm) -> Result<GenerateKeypairResponse, AppError> {
    match alg {
        KeyAlgorithm::Ed25519 => generate_ed25519(),
        KeyAlgorithm::X25519 => generate_x25519(),
        KeyAlgorithm::EcdsaP256 => generate_p256(),
        KeyAlgorithm::Rsa2048 => generate_rsa(2048, alg),
        KeyAlgorithm::Rsa4096 => generate_rsa(4096, alg),
    }
}

fn generate_ed25519() -> Result<GenerateKeypairResponse, AppError> {
    let mut rng = OsRng;
    let signing = EdSigningKey::generate(&mut rng);
    let verifying = signing.verifying_key();

    let private_key_pem = signing
        .to_pkcs8_pem(LineEnding::LF)
        .map_err(|err| AppError::Internal(format!("Failed encoding Ed25519 PKCS#8 PEM: {err}")))?
        .to_string();
    let public_der = verifying
        .to_public_key_der()
        .map_err(|err| AppError::Internal(format!("Failed encoding Ed25519 SPKI DER: {err}")))?;
    let public_key_pem = verifying
        .to_public_key_pem(LineEnding::LF)
        .map_err(|err| AppError::Internal(format!("Failed encoding Ed25519 SPKI PEM: {err}")))?;

    let x = b64url(verifying.as_bytes());
    let d = b64url(signing.as_bytes());

    let public_jwk = json!({
        "kty": "OKP",
        "crv": "Ed25519",
        "use": "sig",
        "x": x,
    });
    let private_jwk = json!({
        "kty": "OKP",
        "crv": "Ed25519",
        "use": "sig",
        "x": x,
        "d": d,
    });

    Ok(GenerateKeypairResponse {
        algorithm: KeyAlgorithm::Ed25519.as_str().to_string(),
        key_bits: 256,
        private_key_pem,
        public_key_pem,
        public_jwk,
        private_jwk,
        fingerprint_sha256: sha256_colon_fingerprint(public_der.as_bytes()),
        ephemeral_notice: EPHEMERAL_KEY_NOTICE,
    })
}

fn generate_x25519() -> Result<GenerateKeypairResponse, AppError> {
    let secret = X25519StaticSecret::random_from_rng(OsRng);
    let public = X25519PublicKey::from(&secret);

    let mut pkcs8_der = Vec::with_capacity(X25519_PKCS8_PREFIX.len() + 32);
    pkcs8_der.extend_from_slice(X25519_PKCS8_PREFIX);
    pkcs8_der.extend_from_slice(secret.as_bytes());

    let mut spki_der = Vec::with_capacity(X25519_SPKI_PREFIX.len() + 32);
    spki_der.extend_from_slice(X25519_SPKI_PREFIX);
    spki_der.extend_from_slice(public.as_bytes());

    let private_key_pem = encode_pem_block("PRIVATE KEY", &pkcs8_der);
    let public_key_pem = encode_pem_block("PUBLIC KEY", &spki_der);

    let x = b64url(public.as_bytes());
    let d = b64url(secret.as_bytes());

    let public_jwk = json!({
        "kty": "OKP",
        "crv": "X25519",
        "use": "enc",
        "x": x,
    });
    let private_jwk = json!({
        "kty": "OKP",
        "crv": "X25519",
        "use": "enc",
        "x": x,
        "d": d,
    });

    Ok(GenerateKeypairResponse {
        algorithm: KeyAlgorithm::X25519.as_str().to_string(),
        key_bits: 256,
        private_key_pem,
        public_key_pem,
        public_jwk,
        private_jwk,
        fingerprint_sha256: sha256_colon_fingerprint(&spki_der),
        ephemeral_notice: EPHEMERAL_KEY_NOTICE,
    })
}

fn generate_p256() -> Result<GenerateKeypairResponse, AppError> {
    let signing = P256SigningKey::random(&mut OsRng);
    let verifying = signing.verifying_key();

    let private_key_pem = signing
        .to_pkcs8_pem(LineEnding::LF)
        .map_err(|err| AppError::Internal(format!("Failed encoding P-256 PKCS#8 PEM: {err}")))?
        .to_string();
    let public_der = verifying
        .to_public_key_der()
        .map_err(|err| AppError::Internal(format!("Failed encoding P-256 SPKI DER: {err}")))?;
    let public_key_pem = verifying
        .to_public_key_pem(LineEnding::LF)
        .map_err(|err| AppError::Internal(format!("Failed encoding P-256 SPKI PEM: {err}")))?;

    let encoded_pt = verifying.to_encoded_point(false);
    let x = encoded_pt
        .x()
        .map(|v| b64url(v.as_slice()))
        .ok_or_else(|| AppError::Internal("Missing P-256 X coordinate".to_string()))?;
    let y = encoded_pt
        .y()
        .map(|v| b64url(v.as_slice()))
        .ok_or_else(|| AppError::Internal("Missing P-256 Y coordinate".to_string()))?;
    let d = b64url(&signing.to_bytes());

    let public_jwk = json!({
        "kty": "EC",
        "crv": "P-256",
        "use": "sig",
        "x": x,
        "y": y,
    });
    let private_jwk = json!({
        "kty": "EC",
        "crv": "P-256",
        "use": "sig",
        "x": x,
        "y": y,
        "d": d,
    });

    Ok(GenerateKeypairResponse {
        algorithm: KeyAlgorithm::EcdsaP256.as_str().to_string(),
        key_bits: 256,
        private_key_pem,
        public_key_pem,
        public_jwk,
        private_jwk,
        fingerprint_sha256: sha256_colon_fingerprint(public_der.as_bytes()),
        ephemeral_notice: EPHEMERAL_KEY_NOTICE,
    })
}

fn generate_rsa(bits: usize, alg: KeyAlgorithm) -> Result<GenerateKeypairResponse, AppError> {
    let mut rng = OsRng;
    let priv_key = RsaPrivateKey::new(&mut rng, bits)
        .map_err(|err| AppError::Internal(format!("Failed generating RSA-{bits} key: {err}")))?;
    let pub_key = RsaPublicKey::from(&priv_key);

    let private_key_pem = priv_key
        .to_pkcs8_pem(LineEnding::LF)
        .map_err(|err| AppError::Internal(format!("Failed encoding RSA PKCS#8 PEM: {err}")))?
        .to_string();
    let public_der = pub_key
        .to_public_key_der()
        .map_err(|err| AppError::Internal(format!("Failed encoding RSA SPKI DER: {err}")))?;
    let public_key_pem = pub_key
        .to_public_key_pem(LineEnding::LF)
        .map_err(|err| AppError::Internal(format!("Failed encoding RSA SPKI PEM: {err}")))?;

    let n = b64url(&pub_key.n().to_bytes_be());
    let e = b64url(&pub_key.e().to_bytes_be());
    let d = b64url(&priv_key.d().to_bytes_be());

    let public_jwk = json!({
        "kty": "RSA",
        "use": "sig",
        "n": n,
        "e": e,
    });

    let primes = priv_key.primes();
    let private_jwk = if primes.len() >= 2 {
        json!({
            "kty": "RSA",
            "use": "sig",
            "n": n,
            "e": e,
            "d": d,
            "p": b64url(&primes[0].to_bytes_be()),
            "q": b64url(&primes[1].to_bytes_be()),
        })
    } else {
        json!({
            "kty": "RSA",
            "use": "sig",
            "n": n,
            "e": e,
            "d": d,
        })
    };

    Ok(GenerateKeypairResponse {
        algorithm: alg.as_str().to_string(),
        key_bits: bits,
        private_key_pem,
        public_key_pem,
        public_jwk,
        private_jwk,
        fingerprint_sha256: sha256_colon_fingerprint(public_der.as_bytes()),
        ephemeral_notice: EPHEMERAL_KEY_NOTICE,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_ed25519_x25519_p256_and_rsa2048_keypairs_with_pem_and_jwk() {
        for alg in [
            KeyAlgorithm::Ed25519,
            KeyAlgorithm::X25519,
            KeyAlgorithm::EcdsaP256,
            KeyAlgorithm::Rsa2048,
        ] {
            let kp = generate_keypair(alg).expect("generate keypair");
            assert!(kp.private_key_pem.contains("BEGIN PRIVATE KEY"));
            assert!(kp.public_key_pem.contains("BEGIN PUBLIC KEY"));
            assert!(!kp.fingerprint_sha256.is_empty());
            assert!(kp.public_jwk["kty"].is_string());
            assert!(kp.private_jwk["d"].is_string());
        }
    }
}
