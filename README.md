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

## Prasyarat Lingkungan (Bertahap Sesuai Fase)

- **Wajib:** Rust toolchain (`rustup`, `cargo`, `clippy`, `rustfmt`)
- **Opsional (untuk tool orkestrator):**
  - `yt-dlp` & `ffmpeg` — download/konversi media
  - `pandoc` & LibreOffice (`soffice`): konversi dokumen (PDF ke DOCX, dll.)
  - `tesseract`: OCR gambar/PDF scan (opsional)

## Menjalankan DevBox (Lokal)

1. Build frontend statis agar disajikan langsung oleh server Axum:
   ```powershell
   npm --prefix web install
   npm --prefix web run build
   ```
2. Jalankan backend Rust (otomatis menjalankan migrasi SQLite ke `./data/devbox.db` dan bind di `http://127.0.0.1:3000`):
   ```powershell
   cargo run
   ```
3. Untuk development frontend dengan hot-reload (membutuhkan server Rust tetap berjalan di port 3000 sebagai proxy `/api`):
   ```powershell
   npm --prefix web run dev
   ```
