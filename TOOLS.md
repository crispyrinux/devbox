# Katalog Tools DevBox

Daftar tool yang direncanakan untuk DevBox, lengkap dengan kegunaan, contoh situasi pemakaian, cara implementasi, dan tier pengerjaan. Urutan tier dijelaskan di bagian [Urutan Pengerjaan](#urutan-pengerjaan).

Keterangan implementasi:
- **Pure Rust**: ditulis langsung di Rust memakai crate.
- **Orkestrator**: memanggil CLI eksternal via `tokio::process::Command` dengan argumen terpisah (tanpa shell string).

---

## 1. Developer Utilities

### Hash (MD5, SHA-256, BLAKE3)
- **Guna:** Mengubah teks atau file jadi "sidik jari" dengan panjang tetap. Isi berubah satu byte saja, hasil hash berubah total.
- **Contoh:** Download installer atau ISO yang mencantumkan SHA-256 di websitenya, lalu cocokkan hash-nya untuk memastikan file tidak korup atau dimodifikasi.
- **Implementasi:** Pure Rust (`sha2`, `md-5`, `blake3`). Tier 1.

### HMAC
- **Guna:** Hash yang memakai secret key, untuk membuktikan pesan dikirim oleh pihak yang tahu secret tersebut.
- **Contoh:** Verifikasi webhook GitHub (`X-Hub-Signature-256`) atau Stripe gagal terus. Hitung HMAC payload secara manual untuk mencari mana yang salah: secret, encoding, atau body yang sudah diubah parser.
- **Implementasi:** Pure Rust (`hmac` + `sha2`). Tier 1.

### Base64, Hex, URL Encode/Decode
- **Guna:** Base64 mengubah data biner jadi teks, URL encode mengamankan karakter khusus di URL, hex menampilkan byte mentah.
- **Contoh:** Decode env var berisi credential JSON yang di-base64 di Railway, cek header `Authorization: Basic ...`, atau cari tahu kenapa query param berisi `&` atau spasi jadi rusak.
- **Implementasi:** Pure Rust (`base64`, `hex`, `percent-encoding`). Tier 1.

### JWT Decoder + Verifier
- **Guna:** Membaca isi token (header dan claims) lalu memverifikasi signature dengan secret atau public key.
- **Contoh:** Frontend dapat 401. Tempel token-nya, lalu cek apakah `exp` sudah lewat, `role` tidak ada di payload, atau signature invalid karena `JWT_SECRET` antar service berbeda.
- **Implementasi:** Pure Rust (`jsonwebtoken`, mendukung HS256 dan RS256). Tier 1.

### Bcrypt / Argon2 Hash & Verify
- **Guna:** Membuat hash password seperti yang disimpan backend, dan mengecek apakah password cocok dengan hash tertentu.
- **Contoh:** Menulis seed akun admin di Prisma (`password: "$2b$10$..."`) tanpa script terpisah, atau mengecek apakah hash di DB cocok dengan password user yang tidak bisa login.
- **Implementasi:** Pure Rust (`bcrypt`, `argon2`). Tier 1.

### UUID / ULID / NanoID
- **Guna:** Generator ID unik. UUID v4 acak, ULID dan UUID v7 urut berdasarkan waktu (lebih ramah index DB), NanoID pendek untuk URL.
- **Contoh:** Butuh 20 ID untuk data dummy di seed atau Postman, atau memilih tipe primary key PostgreSQL yang tidak membuat index B-tree terfragmentasi.
- **Implementasi:** Pure Rust (`uuid`, `ulid`, `nanoid`). Tier 1.

### Timestamp Converter
- **Guna:** Konversi Unix epoch ke tanggal dan sebaliknya, lengkap dengan zona waktu.
- **Contoh:** Log berisi `1765596000`, itu jam berapa WIB? Atau `created_at` di Postgres (UTC) dan tampilan UI (WIB) selisih 7 jam.
- **Implementasi:** Pure Rust (`chrono`, `chrono-tz`). Tier 1.

### Cron Explainer
- **Guna:** Menerjemahkan ekspresi seperti `0 2 * * 1-5` ke bahasa manusia dan menampilkan beberapa jadwal run berikutnya.
- **Contoh:** Memasang `@Cron()` di NestJS atau `schedule` di GitHub Actions (UTC), lalu memastikan job jalan jam 2 pagi WIB, bukan jam 2 UTC.
- **Implementasi:** Pure Rust (`croner` untuk jadwal berikutnya, explainer ditulis sendiri). Tier 1.

### JSON / YAML / TOML Formatter & Converter
- **Guna:** Merapikan, memvalidasi (dengan nomor baris error), dan mengonversi antar format.
- **Contoh:** Response API yang tercetak satu baris panjang, `docker-compose.yml` error karena indentasi, atau contoh config JSON yang perlu diubah ke YAML untuk GitHub Actions.
- **Implementasi:** Pure Rust (`serde_json`, `serde_yaml`, `toml`). Tier 1.

### jq Playground
- **Guna:** Memfilter dan mentransformasi JSON dengan query.
- **Contoh:** Response berisi 500 destinasi dan hanya butuh nama yang kategorinya pantai: `.data[] | select(.category=="pantai") | .name`.
- **Implementasi:** Pure Rust (`jaq`, implementasi jq di Rust). Tier 1.

### SQL Formatter
- **Guna:** Merapikan query panjang satu baris menjadi terindentasi.
- **Contoh:** Prisma dengan `log: ['query']` atau GORM mode debug mencetak query lambat yang panjang. Rapikan dulu sebelum dianalisis dengan `EXPLAIN ANALYZE`.
- **Implementasi:** Pure Rust (`sqlformat`). Tier 1.

### Regex Tester
- **Guna:** Menguji pola regex pada teks sampel, dengan highlight match dan capture group.
- **Contoh:** Membuat validasi nomor HP Indonesia untuk DTO class-validator dan memastikan `08123...` serta `+628123...` lolos sebelum deploy.
- **Implementasi:** Pure Rust (`regex`, `fancy-regex` untuk lookaround). Tier 1.

### Text Diff
- **Guna:** Membandingkan dua teks dan menandai baris yang berbeda.
- **Contoh:** Membandingkan `.env` lokal dengan `.env.example` (variabel mana yang kurang?), atau response API sebelum dan sesudah refactor.
- **Implementasi:** Pure Rust (`similar`). Tier 1.

---

## 2. Networking & Security

### Port Inspector & Process Killer
- **Guna:** Melihat port yang sedang dipakai, oleh proses apa, lalu mematikannya dengan satu klik.
- **Contoh:** `npm run dev` gagal dengan `EADDRINUSE :::3000` karena Next.js lama masih jalan, atau Postgres lokal bentrok dengan container Docker di port 5432.
- **Implementasi:** Pure Rust (`sysinfo`, `netstat2`). Tier 2.

### Certificate / PEM Inspector
- **Guna:** Membaca isi sertifikat (subject, issuer, SAN, masa berlaku, fingerprint) dan membuat sertifikat self-signed.
- **Contoh:** Handshake mTLS gagal dengan error `unknown authority` atau `not valid for name`. Cek SAN dan issuer-nya, atau cek kapan sertifikat sebuah domain kedaluwarsa.
- **Implementasi:** Pure Rust (`x509-parser`, `rcgen`). Tier 5.

### Keypair Generator
- **Guna:** Membuat pasangan kunci publik/privat: Ed25519 untuk tanda tangan, X25519 untuk key exchange, RSA untuk JWT RS256.
- **Contoh:** Membuat identitas peer untuk testing proyek P2P, atau key pair RS256 saat service auth beralih dari HS256.
- **Implementasi:** Pure Rust (`ed25519-dalek`, `x25519-dalek`, `rsa`). Tier 5.

### LAN Drop
- **Guna:** DevBox menampilkan QR berisi alamat lokal laptop. HP tinggal scan, lalu bisa kirim atau ambil file lewat Wi-Fi yang sama, tanpa kabel, cloud, atau kompresi WhatsApp.
- **Contoh:** Memindahkan foto dokumentasi lapangan dari HP ke laptop dalam resolusi penuh, atau mengirim hasil render video vertikal ke HP untuk dicek di layar HP.
- **Implementasi:** Pure Rust (Axum multipart + QR generator DevBox + `local-ip-address`). Tier 2.
- **Catatan keamanan:** Server hanya aktif saat sesi LAN Drop dibuka, memakai token sekali pakai di URL QR, dan menerapkan batas ukuran upload.

---

## 3. Web3

### EVM Toolkit
- **Guna:** Konversi satuan (1 ETH = 10^18 wei), checksum address (EIP-55), `keccak256`, dan decode calldata/ABI.
- **Contoh:** Saat rekonsiliasi, `value` sebuah tx tertulis `1500000000000000000` (1.5 ETH). Input tx yang diawali `0xa9059cbb` ternyata `transfer(to, amount)` sehingga bisa dicocokkan dengan catatan di DB. Bisa juga menghitung topic hash event `Transfer(address,address,uint256)` untuk filter log di viem.
- **Implementasi:** Pure Rust (`alloy`). Tier 5.

---

## 4. Dokumen & File

### Document to Markdown (`markitdown-rs`)
- **Guna:** Mengubah PDF, DOCX, PPTX, dan XLSX jadi Markdown.
- **Contoh:** Slide kuliah atau dokumen requirement diubah ke Markdown untuk disimpan di Obsidian atau dijadikan konteks LLM.
- **Implementasi:** Pure Rust (`htmd`, `calamine`, `zip` + `quick-xml`, `pdfium-render`), batch paralel dengan `rayon`. Tier 4.

### PDF to DOCX
- **Guna:** Mengubah PDF jadi dokumen Word yang bisa diedit.
- **Contoh:** Template surat atau formulir hanya tersedia dalam PDF, padahal isinya perlu diubah.
- **Implementasi:** Dua mode: *Layout* via Orkestrator (LibreOffice `soffice --headless`, Pandoc) untuk mempertahankan tampilan, dan *Struktur* via AI Layer (vision baca halaman ke Markdown/JSON + validasi teks + Pandoc/DOCX) untuk hasil yang rapi dan mudah diedit. Tier 4.

### PDF Merge / Split / Rotate
- **Guna:** Menggabungkan, memecah, atau memutar halaman PDF.
- **Contoh:** Menggabungkan KTM, transkrip, dan CV jadi satu PDF untuk berkas magang atau beasiswa, mengambil halaman 3 sampai 5 saja, atau memutar hasil scan yang miring.
- **Implementasi:** Pure Rust (`lopdf`). Tier 4.

### Markdown to PDF (Typst / Pandoc)
- **Guna:** Menulis di Markdown lalu export ke PDF rapi dengan template.
- **Contoh:** Laporan atau tugas kuliah ditulis di Markdown, lalu di-export ke PDF berformat laporan tanpa mengatur Word manual.
- **Implementasi:** Orkestrator (`typst`, `pandoc`). Tier 4.

### Image Converter / Compressor + Hapus EXIF
- **Guna:** Resize, ganti format (PNG/JPG/WebP/AVIF), kompres ukuran, dan menghapus metadata.
- **Contoh:** Aset portfolio PNG 4 MB jadi WebP 300 KB, form upload yang dibatasi 2 MB, atau menghapus lokasi GPS dari foto sebelum dipublikasikan.
- **Implementasi:** Pure Rust (`image`, `oxipng`, `webp`, `ravif`), batch paralel dengan `rayon`. Tier 2.

### Duplicate Finder
- **Guna:** Menemukan file yang isinya identik walaupun namanya berbeda.
- **Contoh:** Folder Downloads penuh dengan `IMG_001.jpg` dan `IMG_001 (1).jpg`, lalu duplikatnya dihapus untuk membebaskan disk.
- **Implementasi:** Pure Rust (`blake3`, `walkdir`, `rayon`). Tier 4.

### Batch Rename dengan Preview
- **Guna:** Mengganti nama banyak file sekaligus berdasarkan pola, dengan preview sebelum dieksekusi.
- **Contoh:** 120 foto `IMG_20261201_...` diubah jadi `kkn-hari-01-001.jpg` dan seterusnya.
- **Implementasi:** Pure Rust (`walkdir`, `regex`). Tier 4.

### Disk Usage Analyzer
- **Guna:** Menampilkan folder mana yang paling banyak memakan ruang disk.
- **Contoh:** SSD tiba-tiba penuh, ternyata penyebabnya `node_modules` di belasan proyek lama dan folder `target/` Rust yang berukuran beberapa GB.
- **Implementasi:** Pure Rust (`walkdir`, `rayon`). Tier 5.

---

## 5. Media & Creative

### YouTube Downloader MP4 / MP3
- **Guna:** Mengunduh video atau audio dari YouTube.
- **Contoh:** Menyimpan video referensi motion design untuk dipelajari offline frame per frame.
- **Implementasi:** Orkestrator (`yt-dlp` + `ffmpeg`) lewat job queue. Tier 3.

### Trim, Extract Audio, Video to GIF
- **Guna:** Memotong video, mengambil audionya saja, atau mengubah potongan video jadi GIF.
- **Contoh:** Memotong demo fitur 10 detik untuk README GitHub atau LinkedIn, lalu mengubahnya jadi GIF supaya autoplay di README.
- **Implementasi:** Orkestrator (`ffmpeg`). Tier 3.

### Kompres Video ke Target Ukuran
- **Guna:** Cukup isi batas ukuran (misal 10 MB), bitrate dihitung otomatis dari durasi video.
- **Contoh:** Video demo 180 MB harus diunggah ke form lomba, Discord, atau email yang punya batas ukuran.
- **Implementasi:** Orkestrator (`ffprobe` untuk durasi, `ffmpeg` two-pass encode). Tier 3.

### Image Sequence to MP4
- **Guna:** Menggabungkan ratusan frame PNG jadi satu video.
- **Contoh:** Render Blender ke PNG sequence (aman kalau crash karena bisa lanjut dari frame terakhir), lalu gabungkan jadi MP4 30 fps tanpa membuka Blender lagi.
- **Implementasi:** Orkestrator (`ffmpeg`). Tier 3.

### GLB Inspector / Optimizer
- **Guna:** Melihat isi model 3D (jumlah mesh, vertex, ukuran tekstur), lalu mengecilkannya.
- **Contoh:** Model dari Blender berukuran 80 MB bikin halaman Three.js lambat dimuat. Inspector menunjukkan tekstur 4K mana yang jadi penyebabnya, lalu optimizer mengecilkan model ke ukuran yang wajar untuk web.
- **Implementasi:** Pure Rust untuk inspeksi (`gltf`), orkestrator untuk optimasi (`gltf-transform`). Tier 5.

---

## 6. AI & Knowledge Capture

### AI Layer (Provider Settings)
- **Guna:** Satu tempat konfigurasi model AI untuk membantu tool lain (PDF to DOCX mode Struktur, OCR PDF scan, ekstraksi nama repo dari caption video, regex/cron helper, penjelasan SQL).
- **Contoh:** Kamu punya Gemini API key dari Google AI Studio, OpenRouter, Ollama lokal, atau langganan Antigravity (`agy` CLI headless). Tinggal atur Base URL, API key (tersimpan aman di Windows Credential Manager via `keyring`), dan pilih model aktif.
- **Implementasi:** Pure Rust (`reqwest`, `keyring`) untuk endpoint kompatibel OpenAI + Orkestrator (`agy` headless). Tier 3.

### Discovery Inbox (Simpan Repo, Skill & Link di PC)
- **Guna:** Menyimpan repo GitHub, AI skill (`SKILL.md`), tool, atau artikel menarik langsung dari browser PC, lengkap dengan auto-enrichment metadata GitHub, tag, catatan, status (`inbox`, `trying`, `useful`, `archived`), dan pencarian full-text.
- **Contoh:** Lagi browsing nemu repo Rust atau skill menarik. Tinggal tempel URL di form capture DevBox, deskripsi/bahasa/stars ditarik otomatis dari GitHub API, lalu tersusun rapi di inbox untuk dicoba nanti.
- **Implementasi:** Pure Rust (SQLite + FTS5, `reqwest` ke GitHub REST API); ekspansi opsional ekstrak caption IG/TikTok (`yt-dlp --dump-json` + AI Layer) di fase lanjut. Tier 1.

---

## Urutan Pengerjaan

| Tier | Tools | Konsep Rust yang Dipelajari |
| :--- | :--- | :--- |
| 1 | Hash, HMAC, encoding, JWT, bcrypt/argon2, ID generator, timestamp, cron, formatter, jq, SQL formatter, regex, diff, QR, Discovery Inbox (manual PC + FTS5) | `serde`, traits, error handling (`thiserror`), struktur modul, SQLite FTS5 |
| 2 | LAN Drop, port inspector, image converter | multipart upload, streaming, `rayon`, akses sistem |
| 3 | Job queue, AI Layer (OpenAI-compat + `agy` CLI), YouTube downloader, media utilities, kompres video, image sequence | `tokio::process`, channels, SSE, cancellation, enum dispatch, `keyring` |
| 4 | `markitdown-rs`, PDF to DOCX (Layout & AI Struktur), PDF utilities, Markdown to PDF, Discovery Inbox (ekstrak IG/TikTok + AI), duplicate finder, batch rename | parsing biner/XML, paralelisme batch, benchmark `criterion` |
| 5 | Certificate inspector, keypair generator, EVM toolkit, GLB inspector, disk analyzer | crypto crates, parsing format kompleks |

QR Generator & Scanner (lihat [CONTEXT.md](./CONTEXT.md)) masuk Tier 1.

## Di Luar Scope

- **Password manager:** risiko keamanannya tinggi, lebih aman memakai Bitwarden.
- **Clone Postman penuh:** scope membengkak, Bruno atau Hoppscotch sudah memadai.
- **Rewrite `yt-dlp` / `ffmpeg`:** cukup diorkestrasi (lihat keputusan di [CONTEXT.md](./CONTEXT.md)).
