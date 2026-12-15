# Handoff Context: Images Workbench Slice 3 (Mockup De-Mocking, Crop/Quantizer & Clean Vector Reconstruction)

Gunakan dokumen ini sebagai konteks awal saat membuka tab/percakapan baru untuk meningkatkan kualitas **Image -> Scalable SVG** pada kasus gambar kompleks seperti **mockup baju/jersey 3D, poster dengan pencahayaan studio, dan ilustrasi multi-layer**.

---

## 1. Status Repo DevBox Saat Ini (Terverifikasi di `origin main`)
- **Workspace:** `c:\Kuliah\Project\devbox` (`https://github.com/crispyrinux/devbox.git`, branch `main`).
- **Arsitektur:** Local-first dashboard (`127.0.0.1:3000`) berbasis **Rust (`Axum` + `Tokio` + `SQLite`)** + **React / Vite / TypeScript / Tailwind CSS v4** yang di-embed ke single binary global `C:\Users\user\.cargo\bin\devbox.exe` via `rust-embed` (`src/embedded_ui.rs`).
- **Wajib baca sebelum ngoding:**
  - `AGENTS.md`: **Plan First** sebelum ngoding, kerjakan bertahap per slice, dilarang `.unwrap()`/`.expect()` di kode produksi `src/` (pakai `?` + `AppError`), dilarang `unsafe`, minimalkan `.clone()`, zero command injection (`Command::new(bin).arg(...)` + `kill_on_drop(true)`), dan wajib verifikasi `npm --prefix web run build`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, serta `cargo test --workspace`.
  - `DESIGN.md`: tema *Utilitarian Workbench* (`IBM Plex Sans` + `IBM Plex Mono`, Light & Dark WCAG AA, `>= 44px` tap targets, `0px` horizontal overflow desktop/mobile, **zero em dash**).
  - `CONTEXT.md` & `C:\Kuliah\Obsidian\AI-Memory\Projects\devbox.md`.

### Fitur yang Sudah Berjalan (Images Workbench & Pendukung)
- **Images Workbench (`src/tools/images/` & `web/src/features/images/`):**
  - `process.rs`: Batch convert WebP/PNG/JPG, resize Lanczos3, EXIF strip, chunked parallel via `rayon`.
  - `upscale.rs` (**Slice 2, sudah aktif**): Orchestrator CLI lokal **`realesrgan-ncnn-vulkan`** (`C:\Kuliah\Github\realesrgan-ncnn-vulkan-20220424-windows`) via `JobRunner` SSE (`POST /api/tools/images/upscale`), model allowlist (`realesrgan-x4plus-anime`, `realesrgan-x4plus`, `realesr-animevideov3`), dan chaining `source_job_id` langsung ke vectorize.
  - `vectorize.rs` (**Slice 1, sudah aktif**): Pure-Rust `vtracer = "0.6"` (`POST /api/tools/images/vectorize`) dengan preset (`logo`, `poster`, `binary`, `photo`) dan output `.svg` + `blob:` preview aman.
  - `pixel_code.rs`: Pixel-to-Code 6 format (`SVG <rect> RLE`, `CSS box-shadow`, `C OLED 1-bit`, `C RGB565`, `Rust RGBA`, `Data URI`).
  - `svg_ai.rs`: Opt-in AI SVG Refine (`POST /api/tools/images/vectorize/refine-ai`) yang mengirim kode SVG ke AI Layer untuk cleanup / React TSX / custom edit.
- **Sistem Infrastruktur Penting:**
  - `src/ai/`: AI Layer (`AiBackendKind`: `none`, `openai_compat` untuk Gemini/OpenRouter/Ollama, dan `agy_cli` headless). Saat ini `AiRequest` di `src/ai/mod.rs` masih berbasis teks (`Vec<AiMessage>` dengan `content: String`), belum mendukung input gambar/multimodal (`image_url` / base64).
  - `src/jobs/`: `JobRunner` dengan `Semaphore(2)`, SQLite persistence, cancel token, dan SSE stream (`event: "progress"`).
  - `src/logs.rs`: Tab `#logs` (`GET /api/system/logs`, SSE `/api/system/logs/stream`, `DELETE /api/system/logs`) dengan sensor field sensitif.
  - `src/system/cli_paths.rs`: Override path CLI lokal (`yt-dlp`, `markitdown`, `realesrgan-ncnn-vulkan`, dll.) disimpan di `%LOCALAPPDATA%\DevBox\devbox.db`.

---

## 2. Masalah yang Dihadapi User (Konteks Gambar Jersey)
- User sudah berhasil menjalankan **Enhance HD (`Real-ESRGAN`)** di DevBox, hasilnya tajam secara raster.
- Namun saat **mockup desain baju/jersey 3D** (contoh: jersey bola dengan background studio gelap, lipatan kain 3D, gradasi cahaya, motif sayap samping, badge/logo dada kiri-kanan, dan teks sponsor/nomor punggung) langsung dimasukkan ke **Vectorize (`vtracer`)**, hasilnya masih berantakan (*jelek*).
- **Akar masalah (bottleneck):**
  1. `vtracer` hanya mengelompokkan warna pixel secara matematis (*buta konteks*), sehingga lipatan kain, shading studio, highlight, dan backdrop gelap ikut ter-trace menjadi ribuan bercak poligon.
  2. Teks dan logo kecil ikut pecah menjadi path kasar, bukannya `<text>` editable atau komponen bersih.
  3. Mengubah seluruh foto mockup 3D sekaligus dalam 1 pass auto-trace tidak akan menghasilkan file vektor produksi yang rapi.

---

## 3. Arah Solusi / Rencana Fitur Baru yang Bisa Diajukan (Plan First!)
Di tab baru, ajukan rancangan bertahap (*Slice 3* ke atas) dengan fokus memperbaiki pipeline sebelum/saat masuk ke Vectorize atau merekonstruksi desain secara modular. Referensi lengkap pola reverse-engineering desain juga tersedia lokal di skill **`C:\Kuliah\SKILL\ai-design-rebuilder\SKILL.md`** (baca jika perlu).

Kandidat fitur bertahap yang paling relevan untuk dibahas bersama user di tab baru:
1. **Preprocessing Studio sebelum Trace (Pure Rust di DevBox):**
   - **Interactive Region Crop** di UI (pilih hanya area logo, badge, atau motif tertentu yang mau di-upscale/vectorize tanpa membawa satu badan baju + background).
   - **Color Quantization / Posterize (`N` warna dominan + Denoise / Median / Bilateral smoothing):** Mengubah area motif yang penuh gradasi lipatan kain menjadi mis. 2–8 warna solid rata sebelum ditracing `vtracer`, sehingga bercak shading lipatan hilang drastis.
   - **Color/Backdrop Knock-out (Hapus Background Warna / Magic Wand Tolerance):** Membuang background studio gelap/polos menjadi transparan sebelum masuk ke `Real-ESRGAN` atau `vtracer`.
2. **Background Removal Otomatis Lokal (Opsional / AI Masking):**
   - Misal lewat CLI/ONNX lokal (`rembg` atau model segmentasi `u2net`/`isnet`) yang terdaftar di `cli_paths.rs` untuk memisahkan foreground (baju/logo/objek) dari latar belakang.
3. **Multimodal Vision AI Layer (`src/ai/` upgrade) -> Structured SVG Rebuilder / De-Mocking Spec:**
   - Memperluas `AiMessage` / `AiProvider` di `src/ai/` agar mendukung **input gambar (Vision)** ke endpoint `openai_compat` (mis. Gemini API / OpenRouter multimodal) atau prompt file/vision lokal.
   - Menghasilkan **dekomposisi layer SVG terstruktur**: memisahkan Base Geometris (path SVG simetris yang ditulis AI/kode), Live Editable `<text>` (nama tim, nomor, sponsor), dan Crop Area untuk motif/logo yang tetap butuh `Real-ESRGAN -> vtracer`.

---

## 4. Aturan Lingkungan & Toolchain (Penting di Windows Ini)
- Selalu jalankan Cargo dengan PATH user profile:
  `$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"`
- `npm --prefix web run build` wajib dijalankan **sebelum** `cargo build --release --locked` setiap kali mengubah file di `web/`, karena `web/dist` di-embed ke `devbox.exe`.
- Jalankan `cargo test --workspace` dengan `BypassSandbox: true` (karena 2 tes memakai loopback HTTP & OS socket enumeration).
- Setelah setiap slice lulus (`fmt`, `clippy`, `128+` tests, `release build`, live browser QA):
  1. Hentikan proses `devbox.exe` yang sedang berjalan, lalu copy `target\release\devbox.exe` ke `C:\Users\user\.cargo\bin\devbox.exe`.
  2. Update `C:\Kuliah\Obsidian\AI-Memory\Projects\devbox.md`.
  3. Commit dan `git push origin main` (`BypassSandbox: true` saat push). Jangan pernah men-commit file `.zip` unduhan user di root repo.
