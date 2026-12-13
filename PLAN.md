# Master Implementation Plan: DevBox (Fase 1 sampai Fase 6)

Dokumen ini memetakan rencana teknis setiap fase pengembangan **DevBox** secara bertahap. Setiap fase dipecah menjadi **slice kecil yang bisa berdiri sendiri**, lengkap dengan struktur modul Rust/Frontend, tipe data inti, endpoint API, guardrails keamanan, konsep Rust yang dipelajari, dan kriteria verifikasi.

```mermaid
flowchart TD
    P1["Fase 1 (Selesai): Fondasi Axum + SQLite FTS5 + UI + Discovery Inbox"]
    P2["Fase 2: Pure Rust Tools + Multi-Tool Shell + Local Networking"]
    P3["Fase 3: Async Job Queue (SSE) + AI Layer (keyring/agy) + Media CLI"]
    P4["Fase 4: PDF/DOCX + Typst + markitdown-rs + Benchmark"]
    P5["Fase 5: PDF Utils + File Utils + Cert/Crypto + Specialist"]
    P6["Fase 6 (Opsional): Packaging Desktop Tauri"]

    P1 --> P2
    P1 --> P3
    P2 --> P4
    P3 --> P4
    P2 --> P5
    P3 --> P5
    P4 --> P6
    P5 --> P6
```

---

## Fase 1: Fondasi Dashboard & Discovery Inbox Manual (Selesai)

Status: **Selesai & terverifikasi** (`cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test` 9/9 lulus, `vite build`, dan verifikasi browser langsung di `http://127.0.0.1:3000`).

Komponen yang sudah terbangun dan menjadi fondasi semua fase berikutnya:
- Server Axum bind ketat ke `127.0.0.1:3000` dengan 2 MiB JSON limit, tracing, dan static SPA fallback ke `web/dist`.
- `AppState` (`SqlitePool`, `reqwest::Client`, `Arc<TempManager>`, `Arc<AppConfig>`) + error terpusat `AppError` (`thiserror` + `IntoResponse`).
- SQLite WAL + migrasi otomatis + FTS5 (`migrations/0001_create_discovery_inbox.sql`).
- `TempManager` (UUID isolated directories + background TTL cleanup) dan concurrent CLI binary probe (`yt-dlp`, `ffmpeg`, `soffice`, `pandoc`, `typst`, `agy`).
- Frontend React 19 + Vite 6 + TypeScript + Tailwind CSS v4 dengan `DESIGN.md` (*Utilitarian Workbench*, Light/Dark toggle WCAG AA).

---

## Fase 2: Pure Rust Tools & Local Networking (Quick Wins)

**Tujuan:** Menghadirkan tool harian yang 100% berjalan lokal tanpa bergantung pada CLI eksternal, sekaligus memperkenalkan pola navigasi multi-tool, upload file multipart yang aman, dan pemrosesan batch paralel (`rayon`).

**Prasyarat:** Tidak ada CLI eksternal baru (hanya crate Rust).

### Slice 2.1: Multi-Tool Workspace Navigation + Hash, HMAC, Encoding & ID Generator
- **UI Shell Upgrade (`web/src/components/`):**
  - Tambahkan navigasi tool terstruktur (sidebar responsif di desktop / drawer atau switcher ringkas di mobile) yang mengelompokkan tool aktif dari `/api/tools` tanpa menampilkan tombol mati untuk tool *Coming soon*.
- **Modul Backend (`src/tools/crypto_encode/`):**
  - `mod.rs`, `hash.rs`, `encoding.rs`, `ids.rs`, `handlers.rs`
  - Crates: `sha2`, `md-5`, `blake3`, `hmac`, `base64`, `hex`, `percent-encoding`, `uuid` (v4 & v7), `ulid`, `nanoid`.
- **Tipe Data & Endpoints:**
  - `POST /api/tools/crypto/hash` -> `{ input, algorithms: ["md5"|"sha256"|"sha512"|"blake3"], hmac_key? }` -> map hasil hex/base64 + durasi mikrosekon.
  - `POST /api/tools/crypto/hash/file` -> multipart upload streaming untuk hitung checksum file lokal tanpa memuat seluruh file ke RAM sekaligus.
  - `POST /api/tools/crypto/encode` -> `{ mode: "encode"|"decode", codec: "base64"|"base64url"|"hex"|"url", input }`.
  - `POST /api/tools/crypto/ids` -> `{ kind: "uuid_v4"|"uuid_v7"|"ulid"|"nanoid", count: 1..=100, length? }`.
- **Konsep Rust:** Byte slices (`&[u8]`), enum dispatch per algoritma, streaming `Digest::update`, validasi rentang input.

### Slice 2.2: Auth Dev Tools (JWT Decoder/Verifier & Bcrypt/Argon2)
- **Modul Backend (`src/tools/auth_tools/`):**
  - `mod.rs`, `jwt.rs`, `password_hash.rs`, `handlers.rs`
  - Crates: `jsonwebtoken`, `bcrypt`, `argon2` (`password-hash`).
- **Tipe Data & Endpoints:**
  - `POST /api/tools/jwt/inspect` -> `{ token, secret_or_pem?, algorithm? }` -> mengembalikan header, claims, status `exp`/`nbf` terhadap waktu lokal, dan hasil verifikasi signature (`valid | invalid | unverified`).
  - `POST /api/tools/password/hash` -> `{ algorithm: "bcrypt"|"argon2id", password, cost? }` (dijalankan di `tokio::task::spawn_blocking` agar CPU-bound hashing tidak memblokir thread async Tokio!).
  - `POST /api/tools/password/verify` -> `{ password, hash }` -> `{ matched: bool, algorithm }`.
- **Guardrail:** Tidak pernah mencatat `password`, `secret_or_pem`, atau raw JWT ke `tracing` logs.

### Slice 2.3: Shared Safe Upload Helper + QR Generator & Scanner
- **Fondasi Upload (`src/upload.rs`):**
  - Helper reusable untuk semua fase berikutnya (`image`, `pdf`, `markitdown`): batas ukuran ketat per route (`DefaultBodyLimit`), pengecekan magic bytes (`infer` crate), penulisan ke `TempManager::create_scoped_dir()` dengan nama file UUID (anti path traversal).
- **Modul Backend (`src/tools/qr/`):**
  - `mod.rs`, `generate.rs`, `scan.rs`, `handlers.rs`
  - Crates: `qrcode`, `rqrr`, `image`, `infer`.
- **Endpoints:**
  - `POST /api/tools/qr/generate` -> `{ text, format: "svg"|"png", size_px: 128..=1024, ecc: "L"|"M"|"Q"|"H", fg_hex?, bg_hex?, margin? }` -> mengembalikan `image/svg+xml` atau `image/png`.
  - `POST /api/tools/qr/scan` -> multipart upload gambar (maks 10 MB, allowlist PNG/JPEG/WebP) -> `{ results: Vec<String> }`.
- **Konsep Rust:** Binary HTTP responses (`Response` header `Content-Type`), `axum::extract::Multipart`, validasi magic bytes.

### Slice 2.4: Formatters, Query & Developer Text Tools
- **Modul Backend (`src/tools/dev_text/`):**
  - `structured.rs` (`serde_json`, `serde_yaml`, `toml` format/minify/validate + line/column error + cross-convert JSON/YAML/TOML)
  - `jq.rs` (`jaq-interpret`, `jaq-parse`, `jaq-core` untuk query JSON lokal)
  - `sql.rs` (`sqlformat` untuk merapikan query log Prisma/GORM)
  - `regex_tool.rs` (`fancy-regex` dengan highlight indeks match & capture group, plus batas ukuran input anti-ReDoS)
  - `diff.rs` (`similar` line/word diff)
  - `time_cron.rs` (`chrono`, `chrono-tz`, `croner` untuk konversi epoch/timezone + jadwal 5 run berikutnya + explainer cron)
- **Endpoints:**
  - `POST /api/tools/format/structured`, `POST /api/tools/format/sql`, `POST /api/tools/jq`, `POST /api/tools/regex`, `POST /api/tools/diff`, `POST /api/tools/time`, `POST /api/tools/cron`.

### Slice 2.5: Batch Image Converter, Resizer & EXIF Stripper
- **Modul Backend (`src/tools/images/`):**
  - Crates: `image`, `webp`, `oxipng`, `rayon`, `zip`.
- **Endpoints:**
  - `POST /api/tools/images/process` -> multipart upload (1 atau banyak gambar, maks 50 MB total) + opsi `{ format: "webp"|"png"|"jpg", max_width?, max_height?, quality: 1..=100, strip_exif: bool }`.
  - Memproses gambar paralel via `rayon::par_iter` di dalam `tokio::task::spawn_blocking`. Jika 1 file -> kirim gambar langsung; jika >1 file -> bungkus jadi ZIP di `TempManager` dan kirim stream + laporan penghematan byte sebelum vs sesudah.
- **Konsep Rust:** `rayon` data parallelism vs `tokio` async concurrency (`spawn_blocking` bridge).

### Slice 2.6: Local Networking (Port Inspector & LAN Drop)
- **Modul Backend (`src/tools/network/`):**
  - **Port Inspector (`ports.rs`):** `sysinfo` + `netstat2` (Windows TCP/UDP listening sockets -> PID -> nama proses & path).
    - `GET /api/tools/ports` -> daftar port lokal aktif.
    - `POST /api/tools/ports/{pid}/kill` -> konfirmasi eksplisit di UI, menolak PID sistem kritis (`pid <= 4` atau PID DevBox sendiri).
  - **LAN Drop (`lan_drop.rs`):** opt-in sesi sementara!
    - `POST /api/tools/lan-drop/start` -> mendeteksi IP LAN (`local-ip-address`), membuat token acak sekali pakai (256-bit) + TTL sesi (misal 15 menit), menyalakan listener axum sementara pada `<lan_ip>:<ephemeral_port>` yang melayani halaman upload/download HP + mengembalikan URL + SVG QR (pakai ulang modul QR dari Slice 2.3).
    - `POST /api/tools/lan-drop/stop` -> mematikan listener LAN secara instan (graceful shutdown via `oneshot` channel).
- **Guardrail:** Server utama DevBox tetap bind `127.0.0.1`; listener LAN hanya hidup selama sesi LAN Drop aktif dan wajib menyertakan token sesi valid.

### Verifikasi Fase 2
- Unit test per tool + integration test API (`cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`).
- Benchmark ringan untuk batch image resize dan file hashing.
- Click-through UI semua tool di Light/Dark + mobile 375px tanpa overflow.

---

## Fase 3: Async Job Queue, AI Layer & Media Orchestrator

**Tujuan:** Membangun infrastruktur untuk proses berdurasi lama (progress realtime via SSE + pembatalan job), mengaktifkan lapisan AI yang aman & provider-agnostic, serta mengorkestrasi `yt-dlp` dan `ffmpeg`.

**Prasyarat Opsional:** Install `yt-dlp` dan `ffmpeg` di Windows (`winget install yt-dlp.yt-dlp Gyan.FFmpeg`) agar fitur media aktif. `agy` sudah terpasang (`1.4.11`).

### Slice 3.1: Async Job Queue & SSE Progress Streaming
- **Migrasi SQLite (`migrations/0002_create_jobs.sql`):**
  - Tabel `jobs` (`id`, `kind`, `status`: `queued|running|completed|failed|cancelled`, `progress_pct`, `stage_message`, `input_summary_json`, `output_path`, `output_filename`, `error_message`, `created_at`, `updated_at`).
- **Modul Backend (`src/jobs/`):**
  - `mod.rs`, `model.rs`, `runner.rs`, `routes.rs`.
  - Menggunakan `tokio::sync::Semaphore` (batasi job berat berjalan bersamaan, misal maks 2), `tokio::sync::broadcast` untuk event progress, dan `tokio_util::sync::CancellationToken` untuk membatalkan child process yang sedang berjalan.
- **Endpoints:**
  - `GET /api/jobs` (riwayat job terbaru).
  - `GET /api/jobs/{id}/events` (Axum `Sse<impl Stream<Item = Result<Event, Infallible>>>`).
  - `POST /api/jobs/{id}/cancel` (batalkan job + bersihkan temp file parsial).
  - `GET /api/jobs/{id}/download` (stream hasil job dari `TempManager`, cek path canonical tetap di dalam `temp_dir`).
- **Konsep Rust:** `Semaphore`, `broadcast` channels, `CancellationToken`, Axum SSE streams, graceful child process kill (`kill_on_drop(true)`).

### Slice 3.2: AI Layer (Provider-Agnostic & Opt-in)
- **Migrasi SQLite (`migrations/0003_create_ai_settings.sql`):**
  - Tabel `ai_settings` (single row: `active_backend`: `none|openai_compat|agy_cli`, `base_url`, `model`, `updated_at`). **API key tidak pernah masuk SQLite.**
- **Secret Storage (`src/secrets.rs`):**
  - Crate `keyring` -> menyimpan/membaca/menghapus secret dari **Windows Credential Manager** di bawah service `devbox-local`.
- **Modul Backend (`src/ai/`):**
  - `mod.rs` (`enum AiProvider { OpenAiCompat(OpenAiConfig), AgyCli }`, `AiRequest`, `AiMessage`, `AiImageInput`, `AiResponse`, `AiError` memakai enum dispatch, bukan `Box<dyn Trait>`).
  - `openai_compat.rs`: client `reqwest` ke `<base_url>/chat/completions` (mendukung Gemini API OpenAI-compat, OpenRouter, dan Ollama `http://localhost:11434/v1`).
  - `agy_cli.rs`: orkestrasi `agy` headless via `tokio::process::Command::new("agy").args(["-p", ...])` (verifikasi flag `agy --help` terlebih dahulu saat eksekusi).
  - `routes.rs`: `GET /api/settings/ai` (mengembalikan `has_key: bool` + `key_preview: "sk-...a1b2"`, **tidak pernah** mengembalikan raw key), `PUT /api/settings/ai`, `DELETE /api/settings/ai/key`, `POST /api/settings/ai/test`.
- **Guardrail Privasi:** Fitur AI 100% opt-in; setiap aksi UI yang mengirim file/teks ke penyedia cloud menampilkan label penyedia tujuan secara eksplisit sebelum dijalankan.

### Slice 3.3: YouTube Downloader (MP4 & MP3)
- **Modul Backend (`src/tools/media/youtube.rs`):**
  - Validasi URL ketat (allowlist host `youtube.com`, `www.youtube.com`, `m.youtube.com`, `youtu.be`; skema `https`).
  - `POST /api/tools/media/youtube/info` -> `yt-dlp --dump-json --no-playlist -- <url>` (memakai separator `--` agar URL tidak pernah ditafsirkan sebagai flag!).
  - `POST /api/tools/media/youtube/download` -> `{ url, mode: "mp4_best"|"mp4_1080"|"mp4_720"|"mp3_audio" }` (allowlist enum ketat, tidak menerima raw format string dari user) -> membuat async job, parse progress stdout `yt-dlp` ke SSE, simpan hasil ke `TempManager`.

### Slice 3.4: Media & Creative Utilities (FFmpeg Orchestrator)
- **Modul Backend (`src/tools/media/ffmpeg.rs`):**
  - Validasi numerik ketat untuk durasi/timestamp/target MB/fps.
  - Endpoints (semua berjalan melalui Async Job Queue + SSE):
    - `POST /api/tools/media/trim`: potong video/audio (`-ss`, `-to`).
    - `POST /api/tools/media/extract-audio`: ekstrak MP3/WAV/M4A.
    - `POST /api/tools/media/to-gif`: konversi potongan video ke GIF memakai `palettegen`/`paletteuse`.
    - `POST /api/tools/media/compress`: kompres video ke target ukuran (MB) menggunakan `ffprobe` untuk membaca durasi lalu menghitung target video bitrate untuk two-pass encode.
    - `POST /api/tools/media/sequence-to-mp4`: gabungkan archive ZIP berisi frame PNG (hasil render Blender) menjadi MP4 H.264 dengan FPS pilihan.

### Verifikasi Fase 3
- Integration test job lifecycle (queued -> running -> completed / cancelled) dan SSE stream.
- Unit test validasi URL/allowlist command argument (memastikan input seperti `--exec` atau `; calc` ditolak 400).
- Uji `keyring` save/read/delete + masking preview pada `GET /api/settings/ai`.

---

## Fase 4: Konversi Dokumen, `markitdown-rs` & Ekspansi Discovery Inbox

**Tujuan:** Menggabungkan ketepatan tool dokumen matang (LibreOffice, Pandoc, Typst), kekuatan AI vision untuk dokumen kompleks, serta membangun konverter batch Pure Rust (`markitdown-rs`) dan membuktikan performanya secara objektif dengan benchmark.

**Prasyarat Opsional:** `soffice` (LibreOffice), `pandoc`, `typst` (dan `pdfium` shared library jika memakai `pdfium-render`).

### Slice 4.1: PDF to DOCX (Dua Mode: Layout & AI Structure)
- **Modul Backend (`src/tools/docs/pdf_to_docx.rs`):**
  - **Mode Layout (LibreOffice):** `soffice --headless --convert-to docx --outdir <uuid_dir> <input.pdf>` dengan `--env:UserInstallation=file:///<isolated_profile>` agar beberapa job LibreOffice tidak saling mengunci profil.
  - **Mode Struktur (AI Layer, opt-in):**
    1. Render tiap halaman PDF ke PNG + ekstrak teks mentah halaman (`pdfium-render` / `pdf-extract`).
    2. Kirim halaman ke AI Layer (vision) untuk menghasilkan Markdown terstruktur (heading, tabel, list).
    3. **Langkah Validasi Deterministik:** hitung kemiripan token teks hasil AI vs teks asli PDF per halaman dan tandai halaman dengan deviasi tinggi di laporan hasil.
    4. Susun DOCX secara deterministik via `pandoc` (`--from markdown --to docx`) dengan reference template.
  - Endpoint: `POST /api/tools/docs/pdf-to-docx` (async job + SSE + laporan validasi per halaman).

### Slice 4.2: Markdown to PDF (Typst / Pandoc)
- **Modul Backend (`src/tools/docs/md_to_pdf.rs`):**
  - `POST /api/tools/docs/md-to-pdf` -> input Markdown + pilihan template bawaan (`clean-report`, `academic`, `minimal-cv`) + engine (`typst` | `pandoc`) -> menghasilkan PDF preview & download.
  - Guardrail: template berasal dari allowlist internal DevBox (bukan arbitrary file include dari user).

### Slice 4.3: Discovery Inbox Expansion (IG/TikTok Caption + AI Extraction)
- **Modul Backend (`src/tools/discovery_inbox/media_enrich.rs`):**
  - Saat user menempel URL Instagram/TikTok di Discovery Inbox dan menekan tombol opsional `Extract repo from caption`:
    1. Jalankan `yt-dlp --dump-json --skip-download -- <url>` (dengan timeout ketat).
    2. Tampilkan caption mentah ke user; jika AI Layer aktif, ekstrak kandidat nama repo/tool/skill dan URL GitHub.
    3. User mengonfirmasi perubahan sebelum field `title`, `url` referensi, atau `tags` diperbarui.

### Slice 4.4: `markitdown-rs` (Pure Rust Batch Document-to-Markdown + Benchmark)
- **Crate Workspace / Modul (`crates/markitdown-rs/` atau `src/tools/markitdown/`):**
  - Disarankan dipisah menjadi workspace crate `crates/markitdown-rs` agar bisa diuji, dipakai oleh DevBox, dan di-benchmark terpisah memakai `criterion`!
  - Tahapan parser:
    1. HTML -> Markdown (`htmd`)
    2. Excel `.xlsx`/`.xls` -> Markdown table (`calamine`)
    3. DOCX -> Markdown (`zip` + `quick-xml` parsing `word/document.xml`)
    4. PDF -> Markdown (`pdfium-render` / `pdf-extract`, plus opsi AI vision fallback untuk PDF scan)
    5. Batch folder/ZIP paralel memakai `rayon`
  - **Benchmark (`benches/markitdown_bench.rs`):** gunakan `criterion` pada korpus campuran (1 file kecil, 50 file, 200 file) dan bandingkan waktu eksekusi serta puncak memori terhadap `markitdown` Python asli. Dokumentasikan hasil nyata di `BENCHMARK.md`.

---

## Fase 5: Ekspansi PDF, File Lokal, Crypto & Specialist Tools

**Tujuan:** Melengkapi utilitas produktivitas tingkat lanjut yang memanfaatkan kecepatan I/O dan kriptografi Rust.

### Slice 5.1: PDF Utilities (`src/tools/pdf_utils/`)
- Crate: `lopdf`.
- Endpoints: merge banyak PDF sesuai urutan, split rentang halaman (`1-3,5`), rotate (90/180/270 derajat), dan watermark teks sederhana.

### Slice 5.2: Local File Utilities (`src/tools/file_utils/`)
- **Guardrail Path Lokal:** Semua operasi folder lokal wajib menampilkan preview hasil terlebih dahulu, menolak root drive (`C:\`) atau direktori sistem (`C:\Windows`, `C:\Program Files`), dan tidak pernah menghapus file permanen tanpa konfirmasi eksplisit (opsi pindah ke Recycle Bin via crate `trash` lebih aman).
- **Duplicate Finder:** kelompokkan dulu berdasarkan ukuran file (zero-read filter), lalu hash 4 KB pertama, baru full BLAKE3 paralel (`rayon`) agar super cepat pada ribuan file.
- **Batch Rename with Preview:** pola prefix/suffix/regex/counter dengan tabel preview *Before -> After*, deteksi tabrakan nama, dan log undo untuk membalik rename terakhir.
- **Disk Usage Analyzer:** `walkdir` + `rayon` agregasi ukuran folder (menyoroti `node_modules`, `target`, cache besar).

### Slice 5.3: Security & Crypto Utilities (`src/tools/cert_crypto/`)
- **Certificate / PEM Inspector & Generator:** `x509-parser` untuk baca Subject, Issuer, SAN, validity window, SHA-256 fingerprint; `rcgen` untuk generate self-signed cert development (mTLS testing).
- **Keypair Generator:** `ed25519-dalek`, `x25519-dalek`, `rsa` (output PEM/JWK, tidak disimpan ke disk/DB secara default).

### Slice 5.4: Specialist Tools (Opsional Sesuai Kebutuhan)
- **EVM Toolkit (`alloy`):** wei/gwei/ether converter, EIP-55 checksum address, `keccak256`, topic hash, dan ABI calldata decode/encode.
- **GLB Inspector / Optimizer (`gltf` + `gltf-transform`):** inspeksi jumlah mesh, vertex, material, ukuran tekstur; optimasi via job queue.
- **OCR Lokal (`tesseract`)** & **Markdown Q&A** (memanfaatkan AI Layer dari Fase 3).

---

## Fase 6: Packaging Desktop dengan Tauri (Opsional)

**Tujuan:** Membungkus DevBox menjadi aplikasi desktop Windows native agar langsung bisa dibuka dari Start Menu/System Tray tanpa menjalankan `cargo run` manual di terminal.

**Pertimbangan Teknis:**
- Tauri v2 di Windows membutuhkan WebView2 Runtime (bawaan Windows 11) dan biasanya lebih mulus dengan toolchain **`x86_64-pc-windows-msvc`** (memerlukan Visual Studio C++ Build Tools).
- Karena backend kita sudah terstruktur bersih di `src/lib.rs` dan frontend sudah menjadi static bundle `web/dist`, transisi ke Tauri sangat bersih:
  - Opsi paling rendah gesekan: Tauri spawn server Axum lokal di port acak (`127.0.0.1:0`) di dalam proses yang sama, lalu arahkan WebView Tauri ke `http://127.0.0.1:<port>` (seluruh API REST, SSE, dan multipart upload tetap bekerja tanpa rewrite ke Tauri IPC!).
  - Tambahkan fitur native: System Tray menu (Show/Hide, Quit) dan file dialog native untuk memilih folder di Duplicate Finder / Batch Rename / Disk Analyzer.

---

## Ringkasan Rekomendasi Urutan Eksekusi Terdekat

1. **Slice 2.1:** Multi-Tool Shell Navigation + Hash, HMAC, Encoding & ID Generator.
2. **Slice 2.2:** Auth Dev Tools (JWT + Bcrypt/Argon2).
3. **Slice 2.3:** Shared Safe Upload Helper + QR Generator & Scanner.
4. **Slice 2.4:** Formatters & Dev Text Tools (JSON/YAML/TOML, SQL, Regex, Diff, Timestamp/Cron).
5. Lanjut ke **Slice 2.5 / 2.6** (Image Batch, Port Inspector, LAN Drop) atau langsung ke **Slice 3.1 + 3.2** (Job Queue + AI Layer) bila sudah butuh fitur AI / konversi PDF.
