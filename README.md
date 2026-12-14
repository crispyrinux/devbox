# DevBox

Dashboard tools pribadi serbaguna yang cepat, modular, dan **local-first**, dibangun menggunakan **Rust** (Axum + Tokio) dengan bantuan AI agent.

## Dokumen Proyek

- [CONTEXT.md](./CONTEXT.md): Visi, keputusan arsitektur, rincian tiap tool, pertimbangan performa/hosting, dan prinsip keamanan.
- [ROADMAP.md](./ROADMAP.md): Rencana pengembangan bertahap dari fondasi hingga packaging desktop (Tauri).
- [PLAN.md](./PLAN.md): Detail implementation plan per fase (Fase 1 sampai Fase 6) lengkap dengan modul, endpoint, dan guardrails.
- [TOOLS.md](./TOOLS.md): Katalog tools beserta kegunaan, contoh pemakaian, implementasi, dan tier pengerjaan.
- [DESIGN.md](./DESIGN.md): Arah visual Utilitarian Workbench, semantic tokens, tipografi, dan aturan UI.
- [AGENTS.md](./AGENTS.md): Panduan & aturan kerja untuk AI coding agent saat mengembangkan proyek ini.

## Ringkasan Arsitektur

```text
Frontend (HTML + JS/Svelte/React, atau Leptos; opsional dibungkus Tauri)
        │
Backend Rust (Axum + Tokio)
   ├── Pure Rust Tools     : QR generator/scanner, hash, base64, JSON formatter, image convert/resize, markitdown-rs
   ├── Tool Orchestrator   : yt-dlp, ffmpeg, LibreOffice headless, Pandoc
   ├── Async Job Queue     : Antrean tugas berat & progress streaming (SSE/WebSocket)
   └── Temp Storage        : Penyimpanan sementara + pembersihan otomatis
```

## Prasyarat Lingkungan (Build dari Source)

- **Wajib untuk build:**
  - Rust toolchain (`rustup`, `cargo`, `clippy`, `rustfmt`)
  - Node.js 22+ & `npm` (untuk build frontend `web/dist` sebelum di-embed ke binary)
- **Opsional (untuk tool orkestrator eksternal):**
  - `yt-dlp` & `ffmpeg`: download/konversi media (`Media` & `Discovery Inbox`)
  - `pandoc` & LibreOffice (`soffice`): konversi dokumen (`PDF <-> DOCX`)
  - `typst`: typesetting `Markdown -> PDF`
  - `markitdown`: Python CLI untuk format ekstra seperti `.pptx` (`Docs -> MarkItDown`)
  - `tesseract`: OCR lokal (`Specialist -> Local OCR`)

*(Catatan: untuk pengguna Windows yang hanya ingin langsung pakai tanpa compile, cukup unduh `devbox-windows-x86_64.exe` dari halaman **GitHub Releases**.)*

## Menjalankan DevBox (Global CLI & Lokal)

### Instalasi Global Single-Binary (Direkomendasikan)
Setelah frontend di-build, seluruh UI ditanam (`rust-embed`) ke dalam satu file `devbox.exe` sehingga kamu cukup mengetik `devbox` dari terminal di folder mana pun:

```powershell
npm --prefix web install
npm --prefix web run build
cargo install --path . --force --locked
```

Lalu jalankan dari folder mana pun:
```powershell
devbox                    # Mulai server di http://127.0.0.1:3000 dan buka browser otomatis
devbox --port 3001        # Jalankan di port khusus
devbox --no-open          # Jalankan tanpa membuka browser otomatis
devbox --help             # Lihat semua opsi CLI
```
Secara default, database SQLite dan direktori temp tersimpan konsisten di `%LOCALAPPDATA%\DevBox` (bisa di-override dengan `--data-dir` atau `DEVBOX_DATA_DIR`).

### Mode Development
1. Jalankan backend Rust dari root proyek:
   ```powershell
   cargo run -- --no-open
   ```
2. Jalankan Vite hot-reload frontend (proxy `/api` ke port 3000):
   ```powershell
   npm --prefix web run dev
   ```
