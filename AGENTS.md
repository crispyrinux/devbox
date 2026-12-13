# AGENTS.md — DevBox Engineering Rules

Baca [CONTEXT.md](./CONTEXT.md) dan [ROADMAP.md](./ROADMAP.md) sebelum memulai pekerjaan di proyek ini.

## Konteks Singkat
**DevBox** adalah personal tools dashboard (local-first) berbasis **Rust (Axum + Tokio)** dengan arsitektur hybrid:
- **Pure Rust** untuk tool yang cepat & cocok di ekosistem Rust (QR, hash, formatter, image processing, `markitdown-rs`).
- **External CLI Orchestrator** (`tokio::process::Command`) untuk tool matang yang kompleks (`yt-dlp`, `ffmpeg`, `soffice`/LibreOffice, `pandoc`).

## Aturan Kerja dengan User
1. **Plan First:** Untuk fitur atau modul baru, ajukan desain struktur modul, tipe data, dan API endpoint terlebih dahulu sebelum menulis implementasi panjang.
2. **Bertahap:** Kerjakan 1 tool / 1 slice fungsional kecil per iterasi.
3. **Edukasi Rust:** Jelaskan keputusan ownership, borrowing, lifetime, atau concurrency yang non-trivial secara ringkas agar proyek ini juga menjadi sarana belajar Rust.

## Standar Kualitas Kode Rust
- **Hindari anti-pattern AI:**
  - Jangan memakai `.unwrap()` atau `.expect()` di kode handler/produksi (boleh di unit test). Gunakan `?` dan error type yang jelas.
  - Jangan menaburkan `.clone()` hanya untuk membungkam borrow checker tanpa alasan jelas — prioritaskan borrowing (`&T`) atau desain kepemilikan yang rapi.
  - Jangan gunakan `unsafe` kecuali benar-benar diperlukan dan didokumentasikan alasannya.
- **Verifikasi wajib setiap perubahan:** Jalankan `cargo test` dan `cargo clippy --all-targets` sebelum menyatakan fitur selesai. Format kode dengan `cargo fmt`.
- **Modularitas:** Pisahkan setiap tool dalam modul tersendiri di bawah `src/tools/` agar mudah ditambah, diuji, dan di-benchmark.

## Guardrails Keamanan (Wajib)
- **Zero Command Injection:** Saat memanggil `yt-dlp`, `ffmpeg`, `soffice`, atau `pandoc`, **WAJIB** menggunakan `Command::new(bin).arg(...)` dengan argumen terpisah. Dilarang menjalankan shell string (`cmd /C`, `sh -c`) yang memuat input user.
- **Validasi Input & Upload:** Batasi ukuran upload, validasi tipe file & opsi CLI dengan allowlist, dan gunakan UUID/nama file aman (bukan raw filename dari user) saat menyimpan ke direktori temp.
- **Temp Cleanup:** Setiap proses yang membuat file sementara harus menjamin pembersihan (baik setelah selesai maupun lewat cleanup berkala).
