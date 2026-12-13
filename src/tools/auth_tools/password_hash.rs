use std::time::Instant;

use argon2::password_hash::{
    rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString,
};
use argon2::Argon2;
use serde::{Deserialize, Serialize};

use crate::error::AppError;

const DEFAULT_BCRYPT_COST: u32 = 10;
const MIN_BCRYPT_COST: u32 = 4;
const MAX_BCRYPT_COST: u32 = 14;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PasswordAlgorithm {
    Bcrypt,
    Argon2id,
}

#[derive(Debug, Deserialize)]
pub struct PasswordHashRequest {
    pub algorithm: PasswordAlgorithm,
    pub password: String,
    pub bcrypt_cost: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct PasswordHashResponse {
    pub algorithm: PasswordAlgorithm,
    pub hash: String,
    pub elapsed_ms: u128,
}

#[derive(Debug, Deserialize)]
pub struct PasswordVerifyRequest {
    pub password: String,
    pub hash: String,
}

#[derive(Debug, Serialize)]
pub struct PasswordVerifyResponse {
    pub matched: bool,
    pub detected_algorithm: &'static str,
    pub elapsed_ms: u128,
}

// Run synchronously inside spawn_blocking from handlers so CPU-heavy KDFs never stall Tokio workers.
pub fn hash_password_sync(req: PasswordHashRequest) -> Result<PasswordHashResponse, AppError> {
    if req.password.is_empty() {
        return Err(AppError::Validation(
            "Password cannot be empty.".to_string(),
        ));
    }

    let started = Instant::now();
    let hash = match req.algorithm {
        PasswordAlgorithm::Bcrypt => {
            let cost = req.bcrypt_cost.unwrap_or(DEFAULT_BCRYPT_COST);
            if !(MIN_BCRYPT_COST..=MAX_BCRYPT_COST).contains(&cost) {
                return Err(AppError::Validation(format!(
                    "Bcrypt cost must be between {MIN_BCRYPT_COST} and {MAX_BCRYPT_COST}."
                )));
            }
            bcrypt::hash(&req.password, cost)
                .map_err(|err| AppError::Validation(format!("Bcrypt hashing failed: {err}")))?
        }
        PasswordAlgorithm::Argon2id => {
            let salt = SaltString::generate(&mut OsRng);
            Argon2::default()
                .hash_password(req.password.as_bytes(), &salt)
                .map_err(|err| AppError::Internal(format!("Argon2 hashing failed: {err}")))?
                .to_string()
        }
    };

    Ok(PasswordHashResponse {
        algorithm: req.algorithm,
        hash,
        elapsed_ms: started.elapsed().as_millis(),
    })
}

pub fn verify_password_sync(
    req: PasswordVerifyRequest,
) -> Result<PasswordVerifyResponse, AppError> {
    if req.password.is_empty() {
        return Err(AppError::Validation(
            "Password cannot be empty.".to_string(),
        ));
    }

    let trimmed_hash = req.hash.trim();
    if trimmed_hash.is_empty() {
        return Err(AppError::Validation("Hash cannot be empty.".to_string()));
    }

    let started = Instant::now();
    if trimmed_hash.starts_with("$2a$")
        || trimmed_hash.starts_with("$2b$")
        || trimmed_hash.starts_with("$2y$")
    {
        let matched = bcrypt::verify(&req.password, trimmed_hash)
            .map_err(|err| AppError::Validation(format!("Invalid bcrypt hash: {err}")))?;
        return Ok(PasswordVerifyResponse {
            matched,
            detected_algorithm: "bcrypt",
            elapsed_ms: started.elapsed().as_millis(),
        });
    }

    if trimmed_hash.starts_with("$argon2") {
        let parsed = PasswordHash::new(trimmed_hash)
            .map_err(|err| AppError::Validation(format!("Invalid Argon2 PHC hash: {err}")))?;
        let matched = Argon2::default()
            .verify_password(req.password.as_bytes(), &parsed)
            .is_ok();
        return Ok(PasswordVerifyResponse {
            matched,
            detected_algorithm: "argon2",
            elapsed_ms: started.elapsed().as_millis(),
        });
    }

    Err(AppError::Validation(
        "Unrecognized hash format. Supported prefixes: $2a$, $2b$, $2y$ (bcrypt) and $argon2 (argon2)."
            .to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_and_verifies_bcrypt_and_argon2id() {
        let bcrypt_res = hash_password_sync(PasswordHashRequest {
            algorithm: PasswordAlgorithm::Bcrypt,
            password: "correct-horse-battery".to_string(),
            bcrypt_cost: Some(4),
        })
        .expect("bcrypt hash");
        assert!(bcrypt_res.hash.starts_with("$2"));

        let bcrypt_ok = verify_password_sync(PasswordVerifyRequest {
            password: "correct-horse-battery".to_string(),
            hash: bcrypt_res.hash.clone(),
        })
        .expect("bcrypt verify");
        assert!(bcrypt_ok.matched);
        assert_eq!(bcrypt_ok.detected_algorithm, "bcrypt");

        let bcrypt_bad = verify_password_sync(PasswordVerifyRequest {
            password: "wrong-password".to_string(),
            hash: bcrypt_res.hash,
        })
        .expect("bcrypt mismatch");
        assert!(!bcrypt_bad.matched);

        let argon_res = hash_password_sync(PasswordHashRequest {
            algorithm: PasswordAlgorithm::Argon2id,
            password: "devbox-password".to_string(),
            bcrypt_cost: None,
        })
        .expect("argon2 hash");
        assert!(argon_res.hash.starts_with("$argon2id$"));

        let argon_ok = verify_password_sync(PasswordVerifyRequest {
            password: "devbox-password".to_string(),
            hash: argon_res.hash,
        })
        .expect("argon2 verify");
        assert!(argon_ok.matched);
        assert_eq!(argon_ok.detected_algorithm, "argon2");
    }

    #[test]
    fn rejects_invalid_cost_and_unknown_hash_prefix() {
        let cost_err = hash_password_sync(PasswordHashRequest {
            algorithm: PasswordAlgorithm::Bcrypt,
            password: "pw".to_string(),
            bcrypt_cost: Some(3),
        })
        .expect_err("cost too low");
        assert!(matches!(cost_err, AppError::Validation(_)));

        let prefix_err = verify_password_sync(PasswordVerifyRequest {
            password: "pw".to_string(),
            hash: "not-a-valid-hash".to_string(),
        })
        .expect_err("unknown prefix");
        assert!(matches!(prefix_err, AppError::Validation(_)));
    }
}
