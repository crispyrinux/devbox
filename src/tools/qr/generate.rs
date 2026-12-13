use std::fmt::Write as _;
use std::io::Cursor;

use image::codecs::png::PngEncoder;
use image::{ImageEncoder, Rgb, RgbImage};
use qrcode::{Color, EcLevel, QrCode};
use serde::Deserialize;

use crate::error::AppError;

const MAX_QR_TEXT_BYTES: usize = 2048;
const DEFAULT_SIZE_PX: u32 = 320;
const MIN_SIZE_PX: u32 = 128;
const MAX_SIZE_PX: u32 = 1024;
const DEFAULT_MARGIN: u32 = 2;
const MAX_MARGIN: u32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QrFormat {
    Svg,
    Png,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum QrEccLevel {
    L,
    M,
    Q,
    H,
}

impl From<QrEccLevel> for EcLevel {
    fn from(value: QrEccLevel) -> Self {
        match value {
            QrEccLevel::L => EcLevel::L,
            QrEccLevel::M => EcLevel::M,
            QrEccLevel::Q => EcLevel::Q,
            QrEccLevel::H => EcLevel::H,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct QrGenerateRequest {
    pub text: String,
    pub format: Option<QrFormat>,
    pub size_px: Option<u32>,
    pub ecc: Option<QrEccLevel>,
    pub fg_hex: Option<String>,
    pub bg_hex: Option<String>,
    pub margin: Option<u32>,
}

#[derive(Debug)]
pub struct GeneratedQr {
    pub content_type: &'static str,
    pub bytes: Vec<u8>,
}

pub fn generate_qr(req: &QrGenerateRequest) -> Result<GeneratedQr, AppError> {
    let text = req.text.trim();
    if text.is_empty() {
        return Err(AppError::Validation(
            "Enter text or a URL to encode into a QR code.".to_string(),
        ));
    }
    if text.len() > MAX_QR_TEXT_BYTES {
        return Err(AppError::Validation(format!(
            "QR text cannot exceed {MAX_QR_TEXT_BYTES} bytes."
        )));
    }

    let format = req.format.unwrap_or(QrFormat::Svg);
    let size_px = req.size_px.unwrap_or(DEFAULT_SIZE_PX);
    if !(MIN_SIZE_PX..=MAX_SIZE_PX).contains(&size_px) {
        return Err(AppError::Validation(format!(
            "Size must be between {MIN_SIZE_PX} and {MAX_SIZE_PX} pixels."
        )));
    }

    let margin = req.margin.unwrap_or(DEFAULT_MARGIN);
    if margin > MAX_MARGIN {
        return Err(AppError::Validation(format!(
            "Margin must be between 0 and {MAX_MARGIN} modules."
        )));
    }

    let fg_raw = req.fg_hex.as_deref().unwrap_or("#1C1917");
    let bg_raw = req.bg_hex.as_deref().unwrap_or("#FFFFFF");
    let (fg_norm, fg_rgb) = parse_hex_rgb(fg_raw, "Foreground")?;
    let (bg_norm, bg_rgb) = parse_hex_rgb(bg_raw, "Background")?;

    let ec_level: EcLevel = req.ecc.unwrap_or(QrEccLevel::M).into();
    let code = QrCode::with_error_correction_level(text.as_bytes(), ec_level)
        .map_err(|err| AppError::Validation(format!("Unable to encode QR payload: {err}")))?;

    let width = code.width();
    let colors = code.to_colors();

    match format {
        QrFormat::Svg => {
            let svg = render_svg(width, &colors, size_px, margin, &fg_norm, &bg_norm);
            Ok(GeneratedQr {
                content_type: "image/svg+xml; charset=utf-8",
                bytes: svg.into_bytes(),
            })
        }
        QrFormat::Png => {
            let png = render_png(width, &colors, size_px, margin, fg_rgb, bg_rgb)?;
            Ok(GeneratedQr {
                content_type: "image/png",
                bytes: png,
            })
        }
    }
}

fn render_svg(
    width: usize,
    colors: &[Color],
    size_px: u32,
    margin: u32,
    fg_hex: &str,
    bg_hex: &str,
) -> String {
    let margin_usize = margin as usize;
    let total = width + 2 * margin_usize;
    let mut path_data = String::new();

    for (idx, color) in colors.iter().enumerate() {
        if *color == Color::Dark {
            let x = (idx % width) + margin_usize;
            let y = (idx / width) + margin_usize;
            let _ = write!(path_data, "M{x} {y}h1v1h-1z");
        }
    }

    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {total} {total}\" \
         width=\"{size_px}\" height=\"{size_px}\" shape-rendering=\"crispEdges\">\
         <rect width=\"100%\" height=\"100%\" fill=\"{bg_hex}\"/>\
         <path d=\"{path_data}\" fill=\"{fg_hex}\"/></svg>"
    )
}

fn render_png(
    width: usize,
    colors: &[Color],
    size_px: u32,
    margin: u32,
    fg_rgb: [u8; 3],
    bg_rgb: [u8; 3],
) -> Result<Vec<u8>, AppError> {
    let margin_usize = margin as usize;
    let total_modules = (width + 2 * margin_usize) as u32;
    // Keep dense QR codes scannable even when requested size_px is near the minimum.
    let render_px = size_px.max(total_modules * 2);

    let mut img = RgbImage::from_pixel(render_px, render_px, Rgb(bg_rgb));
    for py in 0..render_px {
        let my = ((py * total_modules) / render_px) as usize;
        if my < margin_usize || my >= margin_usize + width {
            continue;
        }
        let row_offset = (my - margin_usize) * width;
        for px in 0..render_px {
            let mx = ((px * total_modules) / render_px) as usize;
            if mx < margin_usize || mx >= margin_usize + width {
                continue;
            }
            if colors[row_offset + (mx - margin_usize)] == Color::Dark {
                img.put_pixel(px, py, Rgb(fg_rgb));
            }
        }
    }

    let mut out = Cursor::new(Vec::new());
    PngEncoder::new(&mut out)
        .write_image(
            img.as_raw(),
            render_px,
            render_px,
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|err| AppError::Internal(format!("PNG encoding failed: {err}")))?;

    Ok(out.into_inner())
}

// Validate strictly as #RRGGBB so unvalidated strings never reach SVG XML attributes.
fn parse_hex_rgb(raw: &str, label: &str) -> Result<(String, [u8; 3]), AppError> {
    let trimmed = raw.trim();
    let hex_digits = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if hex_digits.len() != 6 || !hex_digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::Validation(format!(
            "{label} color must be a 6-digit hex code like #1C1917."
        )));
    }

    let r = u8::from_str_radix(&hex_digits[0..2], 16)
        .map_err(|_| AppError::Validation(format!("Invalid {label} red channel.")))?;
    let g = u8::from_str_radix(&hex_digits[2..4], 16)
        .map_err(|_| AppError::Validation(format!("Invalid {label} green channel.")))?;
    let b = u8::from_str_radix(&hex_digits[4..6], 16)
        .map_err(|_| AppError::Validation(format!("Invalid {label} blue channel.")))?;

    Ok((format!("#{}", hex_digits.to_ascii_uppercase()), [r, g, b]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_svg_and_rejects_invalid_inputs() {
        let svg_qr = generate_qr(&QrGenerateRequest {
            text: "https://devbox.local".to_string(),
            format: Some(QrFormat::Svg),
            size_px: Some(256),
            ecc: Some(QrEccLevel::M),
            fg_hex: Some("#1c1917".to_string()),
            bg_hex: Some("#ffffff".to_string()),
            margin: Some(2),
        })
        .expect("svg qr");
        assert!(svg_qr.content_type.starts_with("image/svg+xml"));
        let svg_str = String::from_utf8(svg_qr.bytes).expect("utf8 svg");
        assert!(svg_str.starts_with("<svg "));
        assert!(svg_str.contains("fill=\"#1C1917\""));

        let empty_err = generate_qr(&QrGenerateRequest {
            text: "   ".to_string(),
            format: None,
            size_px: None,
            ecc: None,
            fg_hex: None,
            bg_hex: None,
            margin: None,
        })
        .expect_err("empty text");
        assert!(matches!(empty_err, AppError::Validation(_)));

        let hex_err = generate_qr(&QrGenerateRequest {
            text: "hello".to_string(),
            format: None,
            size_px: None,
            ecc: None,
            fg_hex: Some("red\" onclick=\"alert(1)".to_string()),
            bg_hex: None,
            margin: None,
        })
        .expect_err("invalid hex");
        assert!(matches!(hex_err, AppError::Validation(_)));

        let size_err = generate_qr(&QrGenerateRequest {
            text: "hello".to_string(),
            format: None,
            size_px: Some(64),
            ecc: None,
            fg_hex: None,
            bg_hex: None,
            margin: None,
        })
        .expect_err("size too small");
        assert!(matches!(size_err, AppError::Validation(_)));
    }
}
