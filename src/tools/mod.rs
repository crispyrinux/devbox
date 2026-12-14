pub mod auth_tools;
pub mod cert_crypto;
pub mod crypto_encode;
pub mod dev_text;
pub mod discovery_inbox;
pub mod docs;
pub mod file_utils;
pub mod images;
pub mod media;
pub mod network;
pub mod pdf_utils;
pub mod qr;
pub mod specialist;

use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;

use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
pub struct ToolMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub status: &'static str,
    pub summary: &'static str,
    pub route: Option<&'static str>,
}

pub fn tool_catalog() -> Vec<ToolMeta> {
    vec![
        ToolMeta {
            id: "discovery-inbox",
            name: "Discovery Inbox",
            category: "Knowledge Capture",
            status: "active",
            summary: "Save GitHub repos, AI skills, IG/TikTok links, and articles with yt-dlp caption + opt-in AI extraction and FTS5 search.",
            route: Some("/inbox"),
        },
        ToolMeta {
            id: "qr",
            name: "QR Generator & Scanner",
            category: "Developer Utilities",
            status: "active",
            summary: "Generate SVG/PNG QR codes with custom colors/margins and decode QR images via safe magic-byte upload.",
            route: Some("/qr"),
        },
        ToolMeta {
            id: "hash-encoding",
            name: "Hash, HMAC & Encoding",
            category: "Developer Utilities",
            status: "active",
            summary: "MD5, SHA-256, SHA-512, BLAKE3, HMAC, streaming file checksums, Base64/Hex/URL encoding, and UUID/ULID/NanoID generation.",
            route: Some("/crypto"),
        },
        ToolMeta {
            id: "jwt-inspector",
            name: "JWT & Password Hash",
            category: "Developer Utilities",
            status: "active",
            summary: "Inspect JWT headers/claims, verify HS/RS/ES/EdDSA signatures offline, and generate or verify Bcrypt and Argon2id hashes.",
            route: Some("/auth"),
        },
        ToolMeta {
            id: "cert-crypto",
            name: "X.509 Certificates & Keypair Generator",
            category: "Developer Utilities",
            status: "active",
            summary: "Inspect PEM certificate chains, generate self-signed dev certs (SAN/CA), and create ephemeral Ed25519/X25519/P-256/RSA keypairs.",
            route: Some("/auth/certs"),
        },
        ToolMeta {
            id: "formatters",
            name: "JSON / YAML / TOML & SQL Formatters",
            category: "Developer Utilities",
            status: "active",
            summary: "Format, validate, convert configs, run jq queries, format SQL, test regex, diff text, and explain cron or timestamps.",
            route: Some("/text"),
        },
        ToolMeta {
            id: "port-inspector",
            name: "Port Inspector & Process Killer",
            category: "Networking",
            status: "active",
            summary: "Find which local process holds a port and terminate it cleanly.",
            route: Some("/network"),
        },
        ToolMeta {
            id: "lan-drop",
            name: "LAN Drop",
            category: "Networking",
            status: "active",
            summary: "Opt-in Wi-Fi file transfer between laptop and phone using a one-time QR token.",
            route: Some("/network/lan-drop"),
        },
        ToolMeta {
            id: "image-tools",
            name: "Image Converter & EXIF Stripper",
            category: "Documents & Files",
            status: "active",
            summary: "Batch resize, convert PNG/JPG/WebP, and strip EXIF metadata using rayon.",
            route: Some("/images"),
        },
        ToolMeta {
            id: "youtube-media",
            name: "YouTube & FFmpeg Media Utilities",
            category: "Media & Creative",
            status: "active",
            summary: "Async job queue orchestrating yt-dlp and ffmpeg for downloads, compression, and PNG sequences.",
            route: Some("/media"),
        },
        ToolMeta {
            id: "pdf-docx",
            name: "PDF to DOCX (Layout & AI Structure)",
            category: "Documents & Files",
            status: "active",
            summary: "Convert PDFs via LibreOffice headless or structured vision-validated Markdown.",
            route: Some("/docs"),
        },
        ToolMeta {
            id: "md-to-pdf",
            name: "Markdown to PDF (Typst / Pandoc)",
            category: "Documents & Files",
            status: "active",
            summary: "Compile Markdown into styled PDF reports, academic papers, or minimal CVs via Typst or Pandoc.",
            route: Some("/docs"),
        },
        ToolMeta {
            id: "markitdown-rs",
            name: "Document to Markdown (markitdown-rs)",
            category: "Documents & Files",
            status: "active",
            summary: "Batch pure-Rust conversion from HTML, Excel, DOCX, PDF, CSV, and ZIP bundles to Markdown using rayon.",
            route: Some("/docs"),
        },
        ToolMeta {
            id: "pdf-utils",
            name: "PDF Utilities (Merge, Split, Rotate, Watermark)",
            category: "Documents & Files",
            status: "active",
            summary: "Pure-Rust lopdf toolkit to inspect, merge, split page ranges, rotate, watermark, and structurally compress PDFs.",
            route: Some("/docs/pdf-utils"),
        },
        ToolMeta {
            id: "file-utils",
            name: "Local File Utilities (Duplicates, Rename, Disk)",
            category: "Documents & Files",
            status: "active",
            summary: "BLAKE3 parallel duplicate finder with Recycle Bin trash, batch rename with preview & undo log, and disk usage analyzer.",
            route: Some("/files"),
        },
        ToolMeta {
            id: "specialist",
            name: "Specialist Tools (EVM, GLB, OCR, MD Q&A)",
            category: "Developer Utilities",
            status: "active",
            summary: "EVM unit/EIP-55/Keccak/calldata toolkit, pure-Rust GLB 3D inspector, Tesseract local OCR, and opt-in AI Markdown Q&A.",
            route: Some("/specialist"),
        },
        ToolMeta {
            id: "ai-settings",
            name: "AI Layer Settings",
            category: "AI & Knowledge",
            status: "active",
            summary: "Provider-agnostic OpenAI-compatible API key settings (Windows Credential Manager) and agy CLI backend.",
            route: Some("/ai"),
        },
    ]
}

pub fn json_router() -> Router<AppState> {
    Router::new()
        .route("/tools", get(list_tools))
        .nest("/tools/inbox", discovery_inbox::router())
        .nest("/tools/crypto", crypto_encode::json_router())
        .nest("/tools/auth", auth_tools::router())
        .nest("/tools/certs", cert_crypto::router())
        .nest("/tools/qr", qr::json_router())
        .nest("/tools/text", dev_text::router())
        .nest("/tools/images", images::json_router())
        .nest("/tools/media", media::json_router())
        .nest("/tools/docs", docs::json_router())
        .nest("/tools/pdf", pdf_utils::json_router())
        .nest("/tools/files", file_utils::router())
        .nest("/tools/specialist", specialist::json_router())
        .nest("/tools/network", network::json_router())
}

pub fn upload_router() -> Router<AppState> {
    Router::new()
        .nest("/tools/crypto", crypto_encode::upload_router())
        .nest("/tools/qr", qr::upload_router())
        .nest("/tools/images", images::upload_router())
        .nest("/tools/media", media::upload_router())
        .nest("/tools/docs", docs::upload_router())
        .nest("/tools/pdf", pdf_utils::upload_router())
        .nest("/tools/specialist", specialist::upload_router())
        .nest("/tools/network", network::upload_router())
}

async fn list_tools() -> Json<Vec<ToolMeta>> {
    Json(tool_catalog())
}
