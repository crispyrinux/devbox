use std::net::IpAddr;

use chrono::{Datelike, Duration, Utc};
use ed25519_dalek::{Signer, SigningKey as EdSigningKey};
use p256::ecdsa::{DerSignature, SigningKey as P256SigningKey};
use pkcs8::{EncodePrivateKey, LineEnding};
use rand::rngs::OsRng;
use rand::RngCore;
use rcgen::{
    date_time_ymd, BasicConstraints, CertificateParams, DistinguishedName, DnType,
    ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose, RemoteKeyPair, SanType, SerialNumber,
    SignatureAlgorithm, PKCS_ECDSA_P256_SHA256, PKCS_ED25519, PKCS_RSA_SHA256,
};
use rsa::pkcs1::EncodeRsaPublicKey;
use rsa::pkcs1v15::SigningKey as RsaSigningKey;
use rsa::signature::SignatureEncoding;
use rsa::{RsaPrivateKey, RsaPublicKey};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use x509_parser::extensions::{GeneralName, ParsedExtension};
use x509_parser::pem::Pem;
use x509_parser::prelude::{FromDer, X509Certificate};
use x509_parser::public_key::PublicKey;

use crate::error::AppError;

use super::keys::{format_colon_hex, sha256_colon_fingerprint, EPHEMERAL_KEY_NOTICE};

pub const MAX_PEM_BYTES: usize = 256 * 1024;
const MAX_CERTS_IN_CHAIN: usize = 10;
const MAX_SAN_ENTRIES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CertKeyType {
    #[default]
    EcdsaP256,
    Ed25519,
    #[serde(rename = "rsa_2048")]
    Rsa2048,
}

impl CertKeyType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EcdsaP256 => "ecdsa_p256",
            Self::Ed25519 => "ed25519",
            Self::Rsa2048 => "rsa_2048",
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct InspectCertRequest {
    pub pem: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct InspectedCertificate {
    pub index: usize,
    pub version: String,
    pub subject: String,
    pub issuer: String,
    pub serial_hex: String,
    pub signature_algorithm: String,
    pub public_key_algorithm: String,
    pub public_key_bits: Option<usize>,
    pub not_before: String,
    pub not_after: String,
    pub is_expired: bool,
    pub days_remaining: i64,
    pub is_ca: bool,
    pub san_dns: Vec<String>,
    pub san_ips: Vec<String>,
    pub san_uris: Vec<String>,
    pub san_emails: Vec<String>,
    pub sha256_fingerprint: String,
    pub blake3_fingerprint: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct InspectCertResponse {
    pub count: usize,
    pub certificates: Vec<InspectedCertificate>,
}

#[derive(Debug, Deserialize)]
pub struct SelfSignedCertRequest {
    pub common_name: String,
    #[serde(default)]
    pub organization: Option<String>,
    #[serde(default)]
    pub san_entries: Vec<String>,
    #[serde(default)]
    pub validity_days: Option<u32>,
    #[serde(default)]
    pub is_ca: Option<bool>,
    #[serde(default)]
    pub key_type: CertKeyType,
}

#[derive(Debug, Clone, Serialize)]
pub struct SelfSignedCertResponse {
    pub certificate_pem: String,
    pub private_key_pem: String,
    pub key_type: String,
    pub inspected: InspectedCertificate,
    pub ephemeral_notice: &'static str,
}

struct PureEd25519Signer {
    signing: EdSigningKey,
    pub_raw: [u8; 32],
}

impl RemoteKeyPair for PureEd25519Signer {
    fn public_key(&self) -> &[u8] {
        &self.pub_raw
    }

    fn sign(&self, msg: &[u8]) -> Result<Vec<u8>, rcgen::Error> {
        Ok(self.signing.sign(msg).to_bytes().to_vec())
    }

    fn algorithm(&self) -> &'static SignatureAlgorithm {
        &PKCS_ED25519
    }
}

struct PureP256Signer {
    signing: P256SigningKey,
    pub_raw: Vec<u8>,
}

impl RemoteKeyPair for PureP256Signer {
    fn public_key(&self) -> &[u8] {
        &self.pub_raw
    }

    fn sign(&self, msg: &[u8]) -> Result<Vec<u8>, rcgen::Error> {
        let sig: DerSignature = self.signing.sign(msg);
        Ok(sig.as_bytes().to_vec())
    }

    fn algorithm(&self) -> &'static SignatureAlgorithm {
        &PKCS_ECDSA_P256_SHA256
    }
}

struct PureRsaSigner {
    signing: RsaSigningKey<Sha256>,
    pub_der: Vec<u8>,
}

impl RemoteKeyPair for PureRsaSigner {
    fn public_key(&self) -> &[u8] {
        &self.pub_der
    }

    fn sign(&self, msg: &[u8]) -> Result<Vec<u8>, rcgen::Error> {
        Ok(self.signing.sign(msg).to_vec())
    }

    fn algorithm(&self) -> &'static SignatureAlgorithm {
        &PKCS_RSA_SHA256
    }
}

fn describe_public_key(cert: &X509Certificate<'_>) -> (String, Option<usize>) {
    match cert.public_key().parsed() {
        Ok(PublicKey::RSA(rsa_pk)) => ("RSA".to_string(), Some(rsa_pk.key_size())),
        Ok(PublicKey::EC(ec_pk)) => ("ECDSA".to_string(), Some(ec_pk.key_size())),
        Ok(PublicKey::DSA(_)) => ("DSA".to_string(), None),
        Ok(PublicKey::GostR3410(_)) | Ok(PublicKey::GostR3410_2012(_)) => {
            ("GOST".to_string(), None)
        }
        Ok(PublicKey::Unknown(_)) | Err(_) => {
            let oid = cert.public_key().algorithm.algorithm.to_id_string();
            if oid == "1.3.101.112" {
                ("Ed25519".to_string(), Some(256))
            } else if oid == "1.3.101.110" {
                ("X25519".to_string(), Some(256))
            } else {
                (oid, None)
            }
        }
    }
}

fn describe_sig_alg(oid: &str) -> String {
    match oid {
        "1.2.840.113549.1.1.11" => "sha256WithRSAEncryption".to_string(),
        "1.2.840.113549.1.1.12" => "sha384WithRSAEncryption".to_string(),
        "1.2.840.113549.1.1.13" => "sha512WithRSAEncryption".to_string(),
        "1.2.840.10045.4.3.2" => "ecdsa-with-SHA256".to_string(),
        "1.2.840.10045.4.3.3" => "ecdsa-with-SHA384".to_string(),
        "1.3.101.112" => "Ed25519".to_string(),
        other => other.to_string(),
    }
}

fn inspect_single_der(index: usize, der: &[u8]) -> Result<InspectedCertificate, AppError> {
    let (_, cert) = X509Certificate::from_der(der)
        .map_err(|err| AppError::Validation(format!("Failed parsing X.509 certificate: {err}")))?;

    let version = format!("v{}", cert.version().0 + 1);
    let subject = cert.subject().to_string();
    let issuer = cert.issuer().to_string();
    let serial_hex = format_colon_hex(cert.raw_serial());
    let signature_algorithm = describe_sig_alg(&cert.signature_algorithm.algorithm.to_id_string());
    let (public_key_algorithm, public_key_bits) = describe_public_key(&cert);

    let validity = cert.validity();
    let not_before = validity
        .not_before
        .to_rfc2822()
        .unwrap_or_else(|_| validity.not_before.timestamp().to_string());
    let not_after = validity
        .not_after
        .to_rfc2822()
        .unwrap_or_else(|_| validity.not_after.timestamp().to_string());

    let now_ts = Utc::now().timestamp();
    let end_ts = validity.not_after.timestamp();
    let start_ts = validity.not_before.timestamp();
    let is_expired = now_ts > end_ts || now_ts < start_ts;
    let days_remaining = (end_ts - now_ts) / 86_400;

    let mut is_ca = false;
    let mut san_dns = Vec::new();
    let mut san_ips = Vec::new();
    let mut san_uris = Vec::new();
    let mut san_emails = Vec::new();

    for ext in cert.extensions() {
        match ext.parsed_extension() {
            ParsedExtension::BasicConstraints(bc) => {
                is_ca = bc.ca;
            }
            ParsedExtension::SubjectAlternativeName(san) => {
                for name in &san.general_names {
                    match name {
                        GeneralName::DNSName(dns) => san_dns.push((*dns).to_string()),
                        GeneralName::IPAddress(raw_ip) => {
                            if raw_ip.len() == 4 {
                                let ip = std::net::Ipv4Addr::new(
                                    raw_ip[0], raw_ip[1], raw_ip[2], raw_ip[3],
                                );
                                san_ips.push(ip.to_string());
                            } else if raw_ip.len() == 16 {
                                let mut arr = [0u8; 16];
                                arr.copy_from_slice(raw_ip);
                                san_ips.push(std::net::Ipv6Addr::from(arr).to_string());
                            }
                        }
                        GeneralName::URI(uri) => san_uris.push((*uri).to_string()),
                        GeneralName::RFC822Name(mail) => san_emails.push((*mail).to_string()),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    let sha256_fingerprint = sha256_colon_fingerprint(der);
    let blake3_hash = blake3::hash(der);
    let blake3_fingerprint = format_colon_hex(&blake3_hash.as_bytes()[..16]);

    Ok(InspectedCertificate {
        index,
        version,
        subject,
        issuer,
        serial_hex,
        signature_algorithm,
        public_key_algorithm,
        public_key_bits,
        not_before,
        not_after,
        is_expired,
        days_remaining,
        is_ca,
        san_dns,
        san_ips,
        san_uris,
        san_emails,
        sha256_fingerprint,
        blake3_fingerprint,
    })
}

pub fn inspect_pem_certificates(raw_pem: &str) -> Result<InspectCertResponse, AppError> {
    let trimmed = raw_pem.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(
            "Paste at least one X.509 PEM certificate (-----BEGIN CERTIFICATE-----).".to_string(),
        ));
    }
    if trimmed.len() > MAX_PEM_BYTES {
        return Err(AppError::Validation(format!(
            "PEM payload exceeds {} KiB limit.",
            MAX_PEM_BYTES / 1024
        )));
    }

    let mut certificates = Vec::new();
    for item in Pem::iter_from_buffer(trimmed.as_bytes()) {
        let pem_block =
            item.map_err(|err| AppError::Validation(format!("Invalid PEM structure: {err}")))?;
        if pem_block.label != "CERTIFICATE" {
            continue;
        }
        if certificates.len() >= MAX_CERTS_IN_CHAIN {
            break;
        }
        let inspected = inspect_single_der(certificates.len() + 1, &pem_block.contents)?;
        certificates.push(inspected);
    }

    if certificates.is_empty() {
        return Err(AppError::Validation(
            "No valid -----BEGIN CERTIFICATE----- blocks found in input.".to_string(),
        ));
    }

    Ok(InspectCertResponse {
        count: certificates.len(),
        certificates,
    })
}

pub fn generate_self_signed_cert(
    req: &SelfSignedCertRequest,
) -> Result<SelfSignedCertResponse, AppError> {
    let cn = req.common_name.trim();
    if cn.is_empty() || cn.len() > 128 || cn.chars().any(|c| c.is_control()) {
        return Err(AppError::Validation(
            "Common Name must be 1 to 128 printable characters (example: localhost).".to_string(),
        ));
    }

    let validity_days = req.validity_days.unwrap_or(365);
    if !(1..=825).contains(&validity_days) {
        return Err(AppError::Validation(
            "Validity days must be between 1 and 825 days.".to_string(),
        ));
    }

    if req.san_entries.len() > MAX_SAN_ENTRIES {
        return Err(AppError::Validation(format!(
            "Provide at most {MAX_SAN_ENTRIES} SAN entries."
        )));
    }

    let mut params = CertificateParams::default();
    let mut serial_bytes = [0u8; 16];
    OsRng.fill_bytes(&mut serial_bytes);
    // Keep serial strictly positive and non-zero per RFC 5280
    serial_bytes[0] = (serial_bytes[0] & 0x7F) | 0x01;
    params.serial_number = Some(SerialNumber::from_slice(&serial_bytes));
    params.use_authority_key_identifier_extension = false;
    let mut dn = DistinguishedName::new();
    dn.push(DnType::CommonName, cn);
    if let Some(org) = req
        .organization
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if org.len() <= 128 && !org.chars().any(|c| c.is_control()) {
            dn.push(DnType::OrganizationName, org);
        }
    }
    params.distinguished_name = dn;

    let now = Utc::now();
    let end = now + Duration::days(i64::from(validity_days));
    params.not_before = date_time_ymd(now.year(), now.month() as u8, now.day() as u8);
    params.not_after = date_time_ymd(end.year(), end.month() as u8, end.day() as u8);

    let mut raw_sans = req.san_entries.clone();
    if raw_sans.is_empty() {
        raw_sans.push(cn.to_string());
    }

    let mut parsed_sans = Vec::new();
    for raw in raw_sans {
        let entry = raw.trim();
        if entry.is_empty() {
            continue;
        }
        if let Ok(ip) = entry.parse::<IpAddr>() {
            parsed_sans.push(SanType::IpAddress(ip));
        } else {
            let dns = entry.try_into().map_err(|_| {
                AppError::Validation(format!("Invalid DNS name or IP in SAN: '{entry}'"))
            })?;
            parsed_sans.push(SanType::DnsName(dns));
        }
    }
    params.subject_alt_names = parsed_sans;

    if req.is_ca.unwrap_or(false) {
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.key_usages = vec![
            KeyUsagePurpose::KeyCertSign,
            KeyUsagePurpose::CrlSign,
            KeyUsagePurpose::DigitalSignature,
        ];
    } else {
        params.is_ca = IsCa::NoCa;
        params.key_usages = vec![
            KeyUsagePurpose::DigitalSignature,
            KeyUsagePurpose::KeyEncipherment,
        ];
        params.extended_key_usages = vec![
            ExtendedKeyUsagePurpose::ServerAuth,
            ExtendedKeyUsagePurpose::ClientAuth,
        ];
    }

    let (rcgen_kp, private_key_pem) = match req.key_type {
        CertKeyType::Ed25519 => {
            let signing = EdSigningKey::generate(&mut OsRng);
            let pub_raw = signing.verifying_key().to_bytes();
            let pem_str = signing
                .to_pkcs8_pem(LineEnding::LF)
                .map_err(|err| AppError::Internal(format!("Failed encoding Ed25519 PEM: {err}")))?
                .to_string();
            let kp = KeyPair::from_remote(Box::new(PureEd25519Signer { signing, pub_raw }))
                .map_err(|err| AppError::Internal(format!("rcgen Ed25519 init failed: {err}")))?;
            (kp, pem_str)
        }
        CertKeyType::EcdsaP256 => {
            let signing = P256SigningKey::random(&mut OsRng);
            let pub_raw = signing
                .verifying_key()
                .to_encoded_point(false)
                .as_bytes()
                .to_vec();
            let pem_str = signing
                .to_pkcs8_pem(LineEnding::LF)
                .map_err(|err| AppError::Internal(format!("Failed encoding P-256 PEM: {err}")))?
                .to_string();
            let kp = KeyPair::from_remote(Box::new(PureP256Signer { signing, pub_raw }))
                .map_err(|err| AppError::Internal(format!("rcgen P-256 init failed: {err}")))?;
            (kp, pem_str)
        }
        CertKeyType::Rsa2048 => {
            let priv_key = RsaPrivateKey::new(&mut OsRng, 2048)
                .map_err(|err| AppError::Internal(format!("RSA-2048 generation failed: {err}")))?;
            let pub_key = RsaPublicKey::from(&priv_key);
            let pub_der = pub_key
                .to_pkcs1_der()
                .map_err(|err| AppError::Internal(format!("RSA PKCS#1 encode failed: {err}")))?
                .as_bytes()
                .to_vec();
            let pem_str = priv_key
                .to_pkcs8_pem(LineEnding::LF)
                .map_err(|err| AppError::Internal(format!("Failed encoding RSA PEM: {err}")))?
                .to_string();
            let signing = RsaSigningKey::<Sha256>::new(priv_key);
            let kp = KeyPair::from_remote(Box::new(PureRsaSigner { signing, pub_der }))
                .map_err(|err| AppError::Internal(format!("rcgen RSA init failed: {err}")))?;
            (kp, pem_str)
        }
    };

    let cert = params
        .self_signed(&rcgen_kp)
        .map_err(|err| AppError::Internal(format!("Failed signing certificate: {err}")))?;
    let certificate_pem = cert.pem();
    let inspected = inspect_single_der(1, cert.der().as_ref())?;

    Ok(SelfSignedCertResponse {
        certificate_pem,
        private_key_pem,
        key_type: req.key_type.as_str().to_string(),
        inspected,
        ephemeral_notice: EPHEMERAL_KEY_NOTICE,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn self_signed_cert_round_trips_through_x509_inspector_for_all_key_types() {
        for key_type in [
            CertKeyType::EcdsaP256,
            CertKeyType::Ed25519,
            CertKeyType::Rsa2048,
        ] {
            let gen = generate_self_signed_cert(&SelfSignedCertRequest {
                common_name: "localhost".to_string(),
                organization: Some("DevBox Local".to_string()),
                san_entries: vec!["localhost".to_string(), "127.0.0.1".to_string()],
                validity_days: Some(90),
                is_ca: Some(false),
                key_type,
            })
            .expect("generate self-signed cert");

            assert!(gen.certificate_pem.contains("BEGIN CERTIFICATE"));
            assert!(gen.private_key_pem.contains("BEGIN PRIVATE KEY"));

            let inspected = inspect_pem_certificates(&gen.certificate_pem).expect("inspect cert");
            assert_eq!(inspected.count, 1);
            let c = &inspected.certificates[0];
            assert!(c.subject.contains("localhost"));
            assert!(c.san_dns.contains(&"localhost".to_string()));
            assert!(c.san_ips.contains(&"127.0.0.1".to_string()));
            assert!(!c.is_expired);
            assert!(!c.is_ca);
        }
    }

    #[test]
    fn cert_inspector_rejects_empty_and_invalid_pem() {
        assert!(matches!(
            inspect_pem_certificates("   "),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            inspect_pem_certificates("not a certificate"),
            Err(AppError::Validation(_))
        ));
    }
}
