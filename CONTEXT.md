# Project Context — DevBox

Dokumen ini merangkum seluruh konteks, keputusan arsitektur, pertimbangan teknis, dan rencana fitur untuk proyek **DevBox** (dashboard tools pribadi berbasis Rust).

---

## 1. Visi & Tujuan

Membangun satu **dashboard tools pribadi** (*all-in-one utility hub*) yang rapi, cepat, modular, dan nyaman dipakai sehari-hari di lokal — sekaligus menjadi proyek nyata untuk **belajar Rust secara bertahap bersama AI coding agent**.

Prinsip utamanya:
- **Jangan memaksa semuanya ditulis ulang dari nol di Rust.** Nilai terbesarnya adalah menyatukan banyak tool dalam satu antarmuka yang bersih, dengan Rust sebagai fondasi yang cepat, aman memori, dan hemat resource.
- **Hybrid Pattern:** Tulis murni di Rust untuk tool yang memang kuat/cocok di ekosistem Rust, dan jadikan Rust sebagai **orkestrator** untuk CLI eksternal yang sudah matang dan rumit.

---

## 2. Kenapa Rust & Pola Kerja dengan AI Agent

- **Compiler Rust sebagai reviewer gratis:** Saat AI agent menghasilkan kode, compiler Rust yang ketat langsung menangkap banyak kelas bug (null/dangling reference, data race, mismatch tipe) sebelum runtime.
- **Performa & efisiensi:** Binary ringan, startup cepat, tanpa garbage collector, pemrosesan paralel mudah dan aman (`rayon` / `tokio`).
- **Peran manusia tetap sebagai arsitek & reviewer:**
  - AI menurunkan biaya *menulis* kode, bukan biaya *memahami dan bertanggung jawab*.
  - Selalu awasi shortcut umum AI di Rust: `.clone()` berlebihan, `.unwrap()`/`expect()` di jalur produksi, atau `unsafe` tanpa alasan kuat.
  - Minta agent merancang struktur modul & tipe data terlebih dahulu sebelum menulis implementasi, dan minta penjelasan ownership/lifetime bila ada pola baru.

---

## 3. Arsitektur Sistem

```text
Frontend Web UI (HTML + JS/Svelte/React, atau Leptos)
        │  (REST API + SSE / WebSocket untuk progress job)
        ▼
Backend Rust (Axum + Tokio)
   ├── Modul Tools "Murni Rust"
   │     ├── QR Generator & Scanner
   │     ├── Document-to-Markdown (markitdown-rs)
   │     ├── Image Resize / Convert / Strip EXIF
   │     └── Dev Utilities (Hash, Base64, JSON/YAML/TOML, Regex, JWT, UUID, Diff)
   ├── Modul "Orkestrator" (tokio::process::Command)
   │     ├── yt-dlp + ffmpeg (YouTube MP4/MP3 & media tools)
   │     └── LibreOffice headless / Pandoc (PDF → DOCX & konversi dokumen kompleks)
   ├── AI Layer (opsional, opt-in)
   │     └── Provider: API kompatibel OpenAI (Gemini API, OpenRouter, Ollama) atau `agy` CLI headless
   ├── Discovery Inbox
   │     └── Simpan repo/skill/artikel secara manual di PC + auto-enrichment (GitHub API, opsional yt-dlp + AI)
   ├── Job Queue & Progress Tracker
   │     └── Menangani proses lama (download, konversi dokumen/video) secara async
   └── Storage
         ├── SQLite (settings, inbox, riwayat job)
         └── Temp File Manager: upload validation + pembersihan file sementara otomatis
```

Secret (API key, bot token) tidak disimpan di SQLite maupun file config, tetapi di Windows Credential Manager (crate `keyring`).

### Struktur Modular
Setiap tool idealnya berdiri sebagai modul terpisah (1 modul = 1 tool) dengan kontrak route/handler yang konsisten agar penambahan tool baru di sesi berikutnya cepat dan tidak merusak tool lain.

### Opsi Desktop App (Tauri)
Di fase lanjut, dashboard ini sangat cocok dibungkus dengan **Tauri**:
- Backend tetap Rust, UI memakai webview bawaan OS (jauh lebih ringan daripada Electron).
- Semua proses jalan lokal: tanpa upload file pribadi ke server publik, tanpa batasan hosting, tanpa cold start.

---

## 4. Rincian Fitur & Keputusan Teknis

### A. Konversi File ke Markdown (Inspirasi / Rebuild `markitdown`)
- **Konteks:** `markitdown` mengubah berbagai format file (PDF, DOCX, PPTX, XLSX, HTML, dll.) menjadi **Markdown** (bukan PDF ke DOCX).
- **Analisis Kecepatan:**
  - Untuk 1 file kecil, selisih kecepatan terhadap Python tidak terlalu terasa.
  - Keunggulan Rust baru menonjol untuk **batch ratusan/ribuan file** menggunakan paralelisme (`rayon`) tanpa overhead interpreter.
  - Bottleneck sering ada di parser format; ekosistem parser dokumen Rust lebih sempit dibanding Python.
- **Crate Referensi:**
  - PDF: `pdfium-render` (paling andal, membungkus PDFium), `pdf-extract`, `lopdf`
  - DOCX: `docx-rs`, atau parsing ZIP + XML langsung (`zip`, `quick-xml`)
  - Excel: `calamine`
  - HTML → Markdown: `htmd`, `html2md`
  - OCR (gambar/PDF scan, opsional): binding `tesseract` atau orkestrasi CLI Tesseract
- **Rencana Evaluasi:** Lakukan benchmark memakai `criterion` melawan `markitdown` Python asli pada batch file untuk memvalidasi peningkatan performanya dengan data.

### B. Konversi PDF ke DOCX
- **Keputusan:** **Jangan membuat konverter PDF → DOCX dari nol.** PDF menyimpan koordinat posisi teks/elemen, bukan struktur dokumen semantik (tabel, kolom, heading).
- **Solusi Praktis:** Orkestrasi alat yang sudah matang dari Rust:
  - **LibreOffice headless:** `soffice --headless --convert-to docx <input>`
  - **Pandoc:** untuk konversi lintas format teks/dokumen (DOCX, Markdown, HTML, EPUB, dll.)

### C. YouTube Downloader MP4 & MP3 (Berbasis `yt-dlp`)
- **Keputusan:** **Jangan rewrite `yt-dlp` ke Rust.** Kekuatan `yt-dlp` adalah ribuan extractor yang terus diperbarui mengikuti perubahan YouTube.
- **Implementasi:**
  - Panggil `yt-dlp` sebagai child process melalui `tokio::process::Command` (atau crate pembungkus seperti `yt-dlp` / `youtube_dl`), parse output JSON/progress, dan gabungkan/ekstrak MP3 memakai `ffmpeg`.
  - Jalankan lewat async job queue agar tidak memblokir request HTTP dan bisa menampilkan progress di UI.
- **Catatan Operasional & Legal:**
  - Jalankan di **komputer lokal** — YouTube sering memblokir IP datacenter (Render/VPS).
  - Hormati hak cipta dan syarat layanan (gunakan untuk konten milik sendiri, berlisensi bebas, atau penggunaan pribadi yang dipertanggungjawabkan sendiri).

### D. QR Generator & Scanner
- **Keputusan:** Implementasi **murni Rust** (setara `qrcode`/`segno` di Python).
- **Crate Referensi:**
  - Generator: `qrcode` (SVG, PNG, teks) atau `fast_qr` (cepat, banyak opsi styling)
  - Scanner / Decoder: `rqrr`
  - Manipulasi gambar (logo, warna, margin): `image`

### E. Backlog Tools Lainnya
- **Dokumen & File:** Gabung/pisah/kompres/putar/watermark PDF, OCR gambar, konversi & resize gambar massal (PNG/JPG/WebP/AVIF + hapus EXIF), zip/unzip, pencari file duplikat (hashing `blake3`).
- **Media (via `ffmpeg`):** Konversi video/audio, trim/potong video, ekstrak audio, video-to-GIF, kompresi video.
- **Developer Utilities:** Formatter JSON/YAML/TOML, text diff, Base64 & URL encode/decode, hash (`md5`/`sha2`/`blake3`), UUID generator, regex tester, JWT decoder, timestamp & cron expression explainer.
- **Produktivitas & AI (Opsional):** URL shortener pribadi, catatan cepat, password generator & strength checker, timer pomodoro, ringkasan/Q&A atas dokumen Markdown memakai LLM.

Katalog lengkap beserta contoh pemakaian ada di [TOOLS.md](./TOOLS.md).

### F. AI Layer
- **Tujuan:** Membantu tool yang hasilnya kurang akurat jika hanya memakai aturan (konversi PDF ke DOCX yang rapi, OCR, ekstraksi info dari caption/video), tanpa membuat DevBox bergantung pada satu penyedia.
- **Backend yang didukung (provider-agnostic):**
  - **API kompatibel OpenAI:** konfigurasi Base URL + API Key + Model. Mencakup Gemini API (Google AI Studio), OpenRouter, dan Ollama lokal (`http://localhost:11434/v1`).
  - **`agy` CLI headless:** DevBox memanggil CLI Antigravity sebagai child process (pola orkestrator yang sama dengan `yt-dlp`), memakai kuota langganan Antigravity secara resmi.
- **Keputusan (2026-12-13):** Tidak menghubungkan akun Antigravity ke router pihak ketiga seperti 9router. Antigravity Additional Terms melarang pemakaian token OAuth Antigravity di software pihak ketiga dan pemakaian Antigravity sebagai proxy model, dengan risiko suspensi akses Antigravity. Mode headless CLI termasuk pemakaian yang diizinkan.
- **Pipeline PDF ke DOCX (mode Struktur):** render halaman + ekstrak teks (`pdfium-render`), model vision menghasilkan Markdown/JSON terstruktur (heading, tabel, list), validasi teks hasil AI terhadap teks asli PDF dan tandai halaman yang tidak cocok, lalu DOCX disusun secara deterministik (Pandoc dengan reference template atau `docx-rs`). AI tidak pernah diminta menulis file DOCX langsung.
- **Mode konversi:** *Layout* (LibreOffice, mirip visual) dan *Struktur* (AI, rapi dan mudah diedit).
- **Penyimpanan key:** Windows Credential Manager via `keyring`. Key tidak pernah dikirim balik ke frontend; UI hanya menampilkan versi tersamar (`sk-...a1b2`).
- **Privasi:** Fitur AI bersifat opt-in. Setiap job yang mengirim data ke penyedia luar menampilkan nama penyedia tujuan. Data di free tier Gemini API dapat dipakai Google untuk pengembangan produk, jadi dokumen sensitif sebaiknya memakai tier berbayar, `agy`, atau Ollama.
- **Rancangan modul (draft):**
  ```text
  src/ai/
    mod.rs            // enum Provider, AiRequest, AiResponse, AiError
    openai_compat.rs  // klien HTTP (reqwest) ke endpoint /chat/completions
    agy_cli.rs        // orkestrasi `agy` headless via tokio::process::Command
    settings.rs       // ProviderConfig (SQLite) + API key (keyring)
  ```
  Dispatch memakai `enum Provider { OpenAiCompat(..), AgyCli(..) }` (enum dispatch), bukan `Box<dyn Trait>`, karena backend-nya sedikit dan tetap, serta menghindari kerumitan async fn di trait object.
- **Endpoint (draft):** `GET /api/settings/ai` (config + `has_key`), `PUT /api/settings/ai`, `DELETE /api/settings/ai/key`, `POST /api/settings/ai/test`.

### G. Discovery Inbox
- **Tujuan:** Menyimpan repo GitHub, AI skill (`SKILL.md`), tool, atau artikel menarik yang ditemukan saat browsing di PC (misalnya saat buka GitHub, IG, atau TikTok), lalu mengorganisasikannya di satu tempat lokal dengan pencarian cepat.
- **Jalur capture (PC-only manual):**
  - Input langsung dari web UI DevBox: tempel URL, pilih kategori (`repo`, `skill`, `tool`, `article`, `video`) atau biarkan terdeteksi otomatis, tambahkan tag dan catatan singkat.
  - Tidak memakai Telegram bot, background polling, atau upload dari HP agar sistem tetap sederhana dan ketat berjalan di `127.0.0.1`.
- **Enrichment otomatis:**
  - URL GitHub (`github.com` / `raw.githubusercontent.com`): ambil deskripsi, bahasa, topics, dan jumlah stars via GitHub REST API (opsional personal access token di `keyring` pada fase lanjut untuk rate limit lebih tinggi).
  - URL Instagram/TikTok (opsional di fase media/AI): ambil caption via `yt-dlp --dump-json --skip-download`, lalu AI mengekstrak nama repo/tool yang disebut dan mencarikan kandidat URL GitHub untuk dikonfirmasi user.
- **Organisasi:** status (`inbox`, `trying`, `useful`, `archived`), tag, catatan, dan pencarian full-text (SQLite FTS5).
- **Catatan skill AI:** Skill (`SKILL.md`) adalah instruksi yang akan dipatuhi agent. DevBox hanya menyimpan dan menampilkan tautannya; pemasangan ke agent tetap dilakukan manual setelah direview.

---

## 5. Catatan Hosting, Cold Start & Optimasi

**Keputusan (2026-12-13): DevBox hanya dijalankan lokal.** Alasannya: file pribadi tidak keluar dari laptop, `yt-dlp` tidak terkena blokir IP datacenter, `agy` CLI dan Windows Credential Manager memang hanya ada di mesin lokal, dan tanpa biaya hosting. Konsekuensinya:
- Server bind ke `127.0.0.1` secara default. Akses dari perangkat lain (LAN Drop, PWA via Tailscale) hanya aktif jika dinyalakan secara eksplisit.
- Fitur yang melibatkan HP harus memperhitungkan laptop yang sedang mati (lihat jalur capture Discovery Inbox).
- Tidak ada backup cloud otomatis. Opsi backup: salin file SQLite ke folder yang disinkronkan (misal Google Drive) secara berkala.

- **Local-first lebih disarankan** dibanding deploy ke Render free tier:
  - Cold start di Render free tier (±30–60 detik setelah ~15 menit idle) mayoritas berasal dari spin-up container platform, bukan bahasa pemrograman. Rust hanya memangkas waktu start aplikasi (milidetik vs beberapa detik), tidak menghilangkan delay platform.
  - `yt-dlp` sering diblokir di IP datacenter.
- **Optimasi berbasis data:** Jika suatu saat ada modul Python/Node lama yang benar-benar menjadi bottleneck CPU, pendekatan migrasi bertahap berbasis rekaman perilaku & profiling (seperti konsep `erkamyaman/rust-anything`) bisa berguna — tetapi untuk proyek baru dari nol seperti DevBox, langsung tulis arsitektur hybrid di Rust jauh lebih bersih.

---

## 6. Guardrails Keamanan & Operasional

1. **Anti Command Injection (Kritis):** Saat memanggil `yt-dlp`, `ffmpeg`, `soffice`, atau `pandoc`, **selalu** oper argumen terpisah via `Command::arg()` / `Command::args()`. Jangan pernah menyusun string perintah shell (`cmd /C` atau `sh -c`) dengan input user. Validasi URL/format/opsi dengan whitelist.
2. **Keamanan Upload:** Batasi ukuran maksimum file, validasi ekstensi/MIME/magic bytes, sanitasi nama file (jangan pakai raw filename untuk path disk — cegah path traversal).
3. **Manajemen Disk:** Simpan file upload & hasil proses di direktori temporary terisolasi dengan TTL / background cleanup task agar disk tidak penuh.
4. **Error Handling:** Gunakan error type terstruktur (`thiserror` / `anyhow` sesuai layer) dan kembalikan pesan error HTTP yang jelas tanpa panic di server.
5. **Network Exposure:** Default bind `127.0.0.1`. Mode akses jarak jauh wajib opt-in, memakai token, dan bisa dimatikan kapan saja.
6. **Secret Management:** API key, bot token, dan GitHub token hanya disimpan di `keyring`, tidak pernah ditulis ke log, SQLite, atau response API.
7. **Kepatuhan Penyedia AI:** Hanya memakai jalur resmi (API key milik sendiri, `agy` headless, model lokal). Jangan merutekan kredensial langganan lewat proxy pihak ketiga.
8. **Validasi URL Input:** Semua URL yang dimasukkan ke Discovery Inbox diperlakukan sebagai input tidak tepercaya: hanya menerima skema `http` atau `https` dengan host valid, dan auto-enrichment HTTP dibatasi hanya ke host `api.github.com` untuk URL `github.com`/`raw.githubusercontent.com` (mencegah SSRF). Argumen ke CLI eksternal (`yt-dlp`, dll.) tetap dioper terpisah.
