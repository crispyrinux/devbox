use std::str::FromStr;
use std::time::Instant;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use hmac::{Hmac, Mac};
use md5::Md5;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha512};

use crate::error::AppError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HashAlgorithm {
    Md5,
    Sha256,
    Sha512,
    Blake3,
}

impl HashAlgorithm {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Md5 => "md5",
            Self::Sha256 => "sha256",
            Self::Sha512 => "sha512",
            Self::Blake3 => "blake3",
        }
    }
}

impl FromStr for HashAlgorithm {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "md5" => Ok(Self::Md5),
            "sha256" | "sha-256" => Ok(Self::Sha256),
            "sha512" | "sha-512" => Ok(Self::Sha512),
            "blake3" => Ok(Self::Blake3),
            other => Err(format!("unsupported hash algorithm: {other}")),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct HashTextRequest {
    pub input: String,
    pub algorithms: Option<Vec<HashAlgorithm>>,
    pub hmac_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HashDigest {
    pub algorithm: HashAlgorithm,
    pub hex: String,
    pub base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HashResponse {
    pub mode: &'static str,
    pub byte_len: u64,
    pub elapsed_us: u128,
    pub filename: Option<String>,
    pub results: Vec<HashDigest>,
}

pub fn default_algorithms(has_hmac_key: bool) -> Vec<HashAlgorithm> {
    if has_hmac_key {
        vec![
            HashAlgorithm::Md5,
            HashAlgorithm::Sha256,
            HashAlgorithm::Sha512,
        ]
    } else {
        vec![
            HashAlgorithm::Md5,
            HashAlgorithm::Sha256,
            HashAlgorithm::Sha512,
            HashAlgorithm::Blake3,
        ]
    }
}

pub fn compute_text_hashes(
    input: &[u8],
    algorithms: &[HashAlgorithm],
    hmac_key: Option<&[u8]>,
) -> Result<HashResponse, AppError> {
    let selected = dedup_algorithms(algorithms);
    if selected.is_empty() {
        return Err(AppError::Validation(
            "Select at least one hash algorithm.".to_string(),
        ));
    }

    let started = Instant::now();
    let active_key = hmac_key.filter(|k| !k.is_empty());

    let (mode, results) = match active_key {
        Some(key) => {
            let hmac_algos: Vec<HashAlgorithm> = selected
                .into_iter()
                .filter(|alg| *alg != HashAlgorithm::Blake3)
                .collect();

            if hmac_algos.is_empty() {
                return Err(AppError::Validation(
                    "RFC 2104 HMAC supports MD5, SHA-256, and SHA-512. Clear the HMAC key to compute BLAKE3.".to_string(),
                ));
            }

            let mut out = Vec::with_capacity(hmac_algos.len());
            for alg in hmac_algos {
                let bytes = match alg {
                    HashAlgorithm::Md5 => compute_hmac::<Hmac<Md5>>(key, input)?,
                    HashAlgorithm::Sha256 => compute_hmac::<Hmac<Sha256>>(key, input)?,
                    HashAlgorithm::Sha512 => compute_hmac::<Hmac<Sha512>>(key, input)?,
                    HashAlgorithm::Blake3 => unreachable!("filtered above"),
                };
                out.push(format_digest(alg, &bytes));
            }
            ("hmac", out)
        }
        None => {
            let mut out = Vec::with_capacity(selected.len());
            for alg in selected {
                let bytes = match alg {
                    HashAlgorithm::Md5 => Md5::digest(input).to_vec(),
                    HashAlgorithm::Sha256 => Sha256::digest(input).to_vec(),
                    HashAlgorithm::Sha512 => Sha512::digest(input).to_vec(),
                    HashAlgorithm::Blake3 => blake3::hash(input).as_bytes().to_vec(),
                };
                out.push(format_digest(alg, &bytes));
            }
            ("digest", out)
        }
    };

    Ok(HashResponse {
        mode,
        byte_len: input.len() as u64,
        elapsed_us: started.elapsed().as_micros(),
        filename: None,
        results,
    })
}

// Stream uploaded chunks into selected hashers so large files keep O(1) memory footprint.
pub struct StreamingFileHasher {
    order: Vec<HashAlgorithm>,
    md5: Option<Md5>,
    sha256: Option<Sha256>,
    sha512: Option<Sha512>,
    blake3: Option<blake3::Hasher>,
    byte_len: u64,
    started: Instant,
}

impl StreamingFileHasher {
    pub fn new(algorithms: &[HashAlgorithm]) -> Result<Self, AppError> {
        let order = dedup_algorithms(algorithms);
        if order.is_empty() {
            return Err(AppError::Validation(
                "Select at least one hash algorithm.".to_string(),
            ));
        }

        let mut md5 = None;
        let mut sha256 = None;
        let mut sha512 = None;
        let mut blake3_hasher = None;

        for alg in &order {
            match alg {
                HashAlgorithm::Md5 => md5 = Some(Md5::new()),
                HashAlgorithm::Sha256 => sha256 = Some(Sha256::new()),
                HashAlgorithm::Sha512 => sha512 = Some(Sha512::new()),
                HashAlgorithm::Blake3 => blake3_hasher = Some(blake3::Hasher::new()),
            }
        }

        Ok(Self {
            order,
            md5,
            sha256,
            sha512,
            blake3: blake3_hasher,
            byte_len: 0,
            started: Instant::now(),
        })
    }

    pub fn update(&mut self, chunk: &[u8]) {
        self.byte_len = self.byte_len.saturating_add(chunk.len() as u64);
        if let Some(h) = &mut self.md5 {
            h.update(chunk);
        }
        if let Some(h) = &mut self.sha256 {
            h.update(chunk);
        }
        if let Some(h) = &mut self.sha512 {
            h.update(chunk);
        }
        if let Some(h) = &mut self.blake3 {
            h.update(chunk);
        }
    }

    pub fn byte_len(&self) -> u64 {
        self.byte_len
    }

    pub fn finalize(mut self, filename: Option<String>) -> HashResponse {
        let mut results = Vec::with_capacity(self.order.len());
        for alg in self.order {
            match alg {
                HashAlgorithm::Md5 => {
                    if let Some(h) = self.md5.take() {
                        results.push(format_digest(alg, &h.finalize()));
                    }
                }
                HashAlgorithm::Sha256 => {
                    if let Some(h) = self.sha256.take() {
                        results.push(format_digest(alg, &h.finalize()));
                    }
                }
                HashAlgorithm::Sha512 => {
                    if let Some(h) = self.sha512.take() {
                        results.push(format_digest(alg, &h.finalize()));
                    }
                }
                HashAlgorithm::Blake3 => {
                    if let Some(h) = self.blake3.take() {
                        results.push(format_digest(alg, h.finalize().as_bytes()));
                    }
                }
            }
        }

        HashResponse {
            mode: "digest",
            byte_len: self.byte_len,
            elapsed_us: self.started.elapsed().as_micros(),
            filename,
            results,
        }
    }
}

fn compute_hmac<M: Mac + hmac::digest::KeyInit>(
    key: &[u8],
    data: &[u8],
) -> Result<Vec<u8>, AppError> {
    let mut mac = <M as Mac>::new_from_slice(key)
        .map_err(|err| AppError::Internal(format!("HMAC initialization failed: {err}")))?;
    mac.update(data);
    Ok(mac.finalize().into_bytes().to_vec())
}

fn format_digest(algorithm: HashAlgorithm, bytes: &[u8]) -> HashDigest {
    HashDigest {
        algorithm,
        hex: hex::encode(bytes),
        base64: BASE64_STANDARD.encode(bytes),
    }
}

fn dedup_algorithms(algorithms: &[HashAlgorithm]) -> Vec<HashAlgorithm> {
    let mut unique = Vec::with_capacity(algorithms.len());
    for alg in algorithms {
        if !unique.contains(alg) {
            unique.push(*alg);
        }
    }
    unique
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_standard_test_vectors_for_abc() {
        let res = compute_text_hashes(
            b"abc",
            &[
                HashAlgorithm::Md5,
                HashAlgorithm::Sha256,
                HashAlgorithm::Blake3,
            ],
            None,
        )
        .expect("compute hashes");

        assert_eq!(res.mode, "digest");
        assert_eq!(res.byte_len, 3);
        assert_eq!(res.results[0].hex, "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            res.results[1].hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            res.results[2].hex,
            "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"
        );
    }

    #[test]
    fn matches_rfc4231_hmac_sha256_vector() {
        let key = hex::decode("0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b0b").expect("key");
        let res = compute_text_hashes(b"Hi There", &[HashAlgorithm::Sha256], Some(&key))
            .expect("compute hmac");

        assert_eq!(res.mode, "hmac");
        assert_eq!(
            res.results[0].hex,
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn rejects_blake3_only_with_hmac_key() {
        let err = compute_text_hashes(b"abc", &[HashAlgorithm::Blake3], Some(b"secret"))
            .expect_err("should reject blake3-only hmac");
        assert!(matches!(err, AppError::Validation(_)));
    }

    #[test]
    fn streaming_hasher_matches_single_shot() {
        let single = compute_text_hashes(
            b"hello world from devbox",
            &[
                HashAlgorithm::Md5,
                HashAlgorithm::Sha256,
                HashAlgorithm::Sha512,
                HashAlgorithm::Blake3,
            ],
            None,
        )
        .expect("single shot");

        let mut streamer = StreamingFileHasher::new(&[
            HashAlgorithm::Md5,
            HashAlgorithm::Sha256,
            HashAlgorithm::Sha512,
            HashAlgorithm::Blake3,
        ])
        .expect("init streamer");

        streamer.update(b"hello ");
        streamer.update(b"world from ");
        streamer.update(b"devbox");
        let streamed = streamer.finalize(Some("sample.txt".to_string()));

        assert_eq!(streamed.byte_len, single.byte_len);
        assert_eq!(streamed.filename.as_deref(), Some("sample.txt"));
        for (a, b) in streamed.results.iter().zip(single.results.iter()) {
            assert_eq!(a.hex, b.hex);
            assert_eq!(a.base64, b.base64);
        }
    }
}
