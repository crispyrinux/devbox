# Roadmap — DevBox

Pengembangan dilakukan bertahap: satu fitur kecil per iterasi, disertai `cargo test` dan `cargo clippy`.

## Fase 1: Fondasi Dashboard & Discovery Inbox Manual (Selesai)
- [x] Inisialisasi workspace/proyek Rust (`cargo init` / `Cargo.toml`) dengan `axum` + `tokio` + `tower-http` + `tracing`.
- [x] Rancang struktur modul per tool (`src/tools/<nama_tool>/`) dan error handling terpusat (`AppError` via `thiserror`).
- [x] Siapkan direktori temporary + mekanisme auto-cleanup file lama (`TempManager`), serta SQLite (`sqlx` + migrasi) untuk inbox dan state aplikasi.
- [x] Bangun kerangka Frontend dashboard menggunakan **React + Vite + TypeScript + Tailwind CSS v4** (build statis di `web/dist` disajikan langsung oleh Axum di `127.0.0.1:3000`).
- [x] Health check endpoint & verifikasi deteksi binary eksternal (`yt-dlp`, `ffmpeg`, `soffice`, `pandoc`, `typst`, `agy`) agar UI tahu tool mana yang tersedia di mesin.
- [x] **Discovery Inbox (PC-Only Manual):** input URL repo/skill/artikel langsung di PC + deteksi otomatis GitHub/`SKILL.md` + auto-enrichment GitHub API + status (`inbox`, `trying`, `useful`, `archived`) + tag + catatan + pencarian SQLite FTS5.

## Fase 2 — Pure Rust Tools Pertama (Quick Wins)
- [x] **QR Generator & Scanner** (`qrcode`, `rqrr`, `image`, `infer`): output SVG/PNG, kustomisasi warna/ukuran/ECC, dan scan upload tervalidasi magic bytes.
- [x] **Hash, HMAC & Encoding** — MD5, SHA-256, BLAKE3, HMAC, Base64, Hex, URL encode/decode, UUID/ULID/NanoID (plus SHA-512 & streaming file checksum).
- [x] **Auth & Security Dev Tools**: JWT decoder/verifier (HS/RS/ES/EdDSA) dan Bcrypt/Argon2id hash & verify.
- [x] **Formatters & Text Tools**: JSON/YAML/TOML formatter & converter, `jq` query playground, SQL formatter, Regex tester (`fancy-regex`), Text diff (`similar`), Timestamp & Cron explainer (`chrono-tz`, `croner`).
- [x] **Image Converter & Resizer** — batch resize & konversi ke WebP/PNG/JPG + opsi hapus metadata EXIF (paralel dengan `rayon`).
- [x] **Local Networking Quick Wins** — Port inspector & process killer (`sysinfo` + `netstat2`), **LAN Drop** (transfer file laptop ↔ HP via QR + token sekali pakai).

## Fase 3 — External Tool Orchestrator, Job Queue & AI Layer
- [x] Bangun **Async Job Queue** (in-memory/SQLite) + progress streaming (SSE atau WebSocket).
- [x] **AI Layer (Provider-Agnostic & Opt-in):**
  - [x] Settings UI + endpoint (`GET/PUT /api/settings/ai`, `DELETE /api/settings/ai/key`, `POST /api/settings/ai/test`) dengan API key tersimpan di `keyring`.
  - [x] Backend API kompatibel OpenAI (Gemini API, OpenRouter, Ollama lokal).
  - [x] Backend `agy` CLI headless via `tokio::process::Command`.
- [x] **YouTube Downloader (MP4 & MP3)** — bungkus `yt-dlp` + `ffmpeg` via `tokio::process::Command` dengan validasi ketat (tanpa shell interpolation).
- [x] **Media & Creative Utilities** — ekstrak audio, kompres video ke target ukuran (two-pass), potong video, video-to-GIF, image sequence → MP4 via `ffmpeg`.

## Fase 4 — Konversi Dokumen, `markitdown-rs` & Discovery Inbox
- [x] **PDF ↔ DOCX & Cross-Format** — dua mode: *Layout* (LibreOffice headless `soffice` & Pandoc) dan *Struktur* (AI vision → Markdown/JSON → validasi teks → Pandoc/DOCX).
- [x] **Markdown → PDF** — orkestrasi Typst / Pandoc untuk laporan dan dokumen rapi.
- [x] **Discovery Inbox (Ekspansi IG/TikTok + AI):**
  - [x] Ekstrak caption link IG/TikTok via `yt-dlp --dump-json --skip-download` + AI extraction nama repo/skill (dengan konfirmasi user).
- [x] **Document-to-Markdown (`markitdown-rs`)** — implementasi murni Rust bertahap:
  - [x] HTML → Markdown (`htmd`)
  - [x] Excel → Markdown (`calamine`)
  - [x] DOCX → Markdown (`zip` + `quick-xml` / `docx-rs`)
  - [x] PDF → Markdown (`pdfium-render` / `pdf-extract` + opsi AI vision untuk PDF scan)
  - [x] Pemrosesan batch paralel (`rayon`)
- [x] **Benchmark (`criterion`)** — bandingkan kecepatan & memori `markitdown-rs` vs `markitdown` Python asli.

## Fase 5 — Ekspansi Tools
- [x] PDF utilities (merge, split, rotate, compress, watermark).
- [x] File utilities: pencari file duplikat berbasis hash BLAKE3, batch rename dengan preview, disk usage analyzer.
- [x] Security & Crypto utilities: Certificate/PEM inspector + self-signed generator (`x509-parser`, `rcgen`), Keypair generator (Ed25519/X25519/RSA).
- [x] Spesialis (opsional sesuai kebutuhan): EVM toolkit (`tiny-keccak`, Wei/Gwei/Ether, EIP-55, ABI calldata), GLB 3D asset inspector (pure-Rust binary glTF 2.0 + deteksi `gltf-transform`), OCR lokal (Tesseract), ringkasan/Q&A Markdown via AI Layer.

## Fase 6 — Packaging Global Single-Binary CLI (`devbox`) (Selesai)
- [x] Embed frontend `web/dist` langsung ke dalam binary (`rust-embed` + `mime_guess`), pindahkan default `data_dir` ke `%LOCALAPPDATA%\DevBox` agar database & temp konsisten dari folder mana pun, tambah argumen CLI (`--port`, `--no-open`, `--data-dir`, `--static-dir`, `--help`, `--version`) + auto-open browser aman, dan install global ke `%USERPROFILE%\.cargo\bin\devbox.exe` (opsi Tauri desktop tidak diperlukan untuk alur CLI + browser).
