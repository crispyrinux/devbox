use std::path::Path;

use serde::Serialize;

use crate::error::AppError;

#[derive(Debug, Serialize)]
pub struct QrScanResponse {
    pub filename: String,
    pub detected_mime: String,
    pub byte_len: u64,
    pub results: Vec<String>,
}

pub fn scan_qr_from_file(path: &Path) -> Result<Vec<String>, AppError> {
    let bytes = std::fs::read(path)?;
    scan_qr_from_bytes(&bytes)
}

pub fn scan_qr_from_bytes(bytes: &[u8]) -> Result<Vec<String>, AppError> {
    let img = image::load_from_memory(bytes)
        .map_err(|err| AppError::Validation(format!("Failed to decode uploaded image: {err}")))?;

    let gray = img.to_luma8();
    let (width, height) = gray.dimensions();

    let mut prepared =
        rqrr::PreparedImage::prepare_from_greyscale(width as usize, height as usize, |x, y| {
            gray.get_pixel(x as u32, y as u32)[0]
        });

    let mut decoded = Vec::new();
    for grid in prepared.detect_grids() {
        if let Ok((_meta, content)) = grid.decode() {
            if !decoded.contains(&content) {
                decoded.push(content);
            }
        }
    }

    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use image::codecs::png::PngEncoder;
    use image::{ImageEncoder, Rgb, RgbImage};

    use super::*;
    use crate::tools::qr::generate::{generate_qr, QrEccLevel, QrFormat, QrGenerateRequest};

    #[test]
    fn round_trips_generated_png_qr() {
        let payload = "https://github.com/tokio-rs/axum";
        let generated = generate_qr(&QrGenerateRequest {
            text: payload.to_string(),
            format: Some(QrFormat::Png),
            size_px: Some(320),
            ecc: Some(QrEccLevel::M),
            fg_hex: Some("#1C1917".to_string()),
            bg_hex: Some("#FFFFFF".to_string()),
            margin: Some(2),
        })
        .expect("generate png qr");

        let results = scan_qr_from_bytes(&generated.bytes).expect("scan qr");
        assert_eq!(results, vec![payload.to_string()]);
    }

    #[test]
    fn blank_image_returns_empty_results() {
        let blank = RgbImage::from_pixel(128, 128, Rgb([255, 255, 255]));
        let mut buf = Cursor::new(Vec::new());
        PngEncoder::new(&mut buf)
            .write_image(blank.as_raw(), 128, 128, image::ExtendedColorType::Rgb8)
            .expect("encode blank png");

        let results = scan_qr_from_bytes(&buf.into_inner()).expect("scan blank");
        assert!(results.is_empty());
    }
}
