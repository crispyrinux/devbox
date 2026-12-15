use std::fmt::Write as _;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use image::imageops::FilterType;
use image::GenericImageView;
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::tools::docs::pdf_to_docx::sanitize_doc_stem;

pub const MIN_PIXEL_WIDTH: u32 = 8;
pub const MAX_PIXEL_WIDTH: u32 = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PixelCodeFormat {
    #[default]
    SvgRectRle,
    CssBoxShadow,
    COled1Bit,
    CRgb565,
    RustRgba,
    DataUri,
}

impl PixelCodeFormat {
    pub fn from_form_str(raw: &str) -> Result<Self, AppError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "svg_rect_rle" => Ok(Self::SvgRectRle),
            "css_box_shadow" => Ok(Self::CssBoxShadow),
            "c_oled_1bit" => Ok(Self::COled1Bit),
            "c_rgb565" => Ok(Self::CRgb565),
            "rust_rgba" => Ok(Self::RustRgba),
            "data_uri" => Ok(Self::DataUri),
            other => Err(AppError::Validation(format!(
                "unsupported pixel code format '{other}'"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::SvgRectRle => "svg_rect_rle",
            Self::CssBoxShadow => "css_box_shadow",
            Self::COled1Bit => "c_oled_1bit",
            Self::CRgb565 => "c_rgb565",
            Self::RustRgba => "rust_rgba",
            Self::DataUri => "data_uri",
        }
    }

    pub fn language_hint(self) -> &'static str {
        match self {
            Self::SvgRectRle => "svg",
            Self::CssBoxShadow => "css",
            Self::COled1Bit | Self::CRgb565 => "c",
            Self::RustRgba => "rust",
            Self::DataUri => "html",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PixelResizeFilter {
    #[default]
    Nearest,
    Lanczos3,
}

impl PixelResizeFilter {
    pub fn from_form_str(raw: &str) -> Result<Self, AppError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "nearest" => Ok(Self::Nearest),
            "lanczos3" | "smooth" => Ok(Self::Lanczos3),
            other => Err(AppError::Validation(format!(
                "unsupported resize filter '{other}'; expected nearest or lanczos3"
            ))),
        }
    }

    fn to_image_filter(self) -> FilterType {
        match self {
            Self::Nearest => FilterType::Nearest,
            Self::Lanczos3 => FilterType::Lanczos3,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PixelCodeOptions {
    pub format: PixelCodeFormat,
    pub target_width: u32,
    pub pixel_size_px: u32,
    pub filter: PixelResizeFilter,
    pub invert_1bit: bool,
}

impl Default for PixelCodeOptions {
    fn default() -> Self {
        Self {
            format: PixelCodeFormat::SvgRectRle,
            target_width: 32,
            pixel_size_px: 8,
            filter: PixelResizeFilter::Nearest,
            invert_1bit: false,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PixelCodeResponse {
    pub filename: String,
    pub format: String,
    pub language: String,
    pub source_width: u32,
    pub source_height: u32,
    pub output_width: u32,
    pub output_height: u32,
    pub element_count: usize,
    pub byte_size: usize,
    pub code: String,
}

pub fn generate_pixel_code(
    filename: &str,
    mime: &str,
    bytes: &[u8],
    opts: PixelCodeOptions,
) -> Result<PixelCodeResponse, AppError> {
    if opts.format != PixelCodeFormat::DataUri
        && !(MIN_PIXEL_WIDTH..=MAX_PIXEL_WIDTH).contains(&opts.target_width)
    {
        return Err(AppError::Validation(format!(
            "target_width must be between {MIN_PIXEL_WIDTH} and {MAX_PIXEL_WIDTH} px"
        )));
    }
    let pixel_px = opts.pixel_size_px.clamp(1, 24);

    let decoded = image::load_from_memory(bytes)
        .map_err(|err| AppError::Validation(format!("Failed decoding image: {err}")))?;
    let (source_width, source_height) = decoded.dimensions();
    if source_width == 0 || source_height == 0 {
        return Err(AppError::Validation(
            "Image has zero width or height.".to_string(),
        ));
    }

    if opts.format == PixelCodeFormat::DataUri {
        let encoded = BASE64.encode(bytes);
        let data_uri = format!("data:{mime};base64,{encoded}");
        let code = format!(
            "<!-- HTML -->\n<img src=\"{data_uri}\" width=\"{source_width}\" height=\"{source_height}\" alt=\"{}\" />\n\n/* CSS */\n.embedded-image {{\n  background-image: url(\"{data_uri}\");\n}}\n",
            sanitize_doc_stem(filename, "image")
        );
        return Ok(PixelCodeResponse {
            filename: filename.to_string(),
            format: opts.format.as_str().to_string(),
            language: opts.format.language_hint().to_string(),
            source_width,
            source_height,
            output_width: source_width,
            output_height: source_height,
            element_count: 1,
            byte_size: code.len(),
            code,
        });
    }

    let target_w = opts.target_width;
    let target_h = (((source_height as f64 / source_width as f64) * target_w as f64).round()
        as u32)
        .clamp(1, MAX_PIXEL_WIDTH);
    let resized = decoded.resize_exact(target_w, target_h, opts.filter.to_image_filter());
    let rgba = resized.to_rgba8();
    let ident = sanitize_ident(filename);

    let (code, element_count) = match opts.format {
        PixelCodeFormat::SvgRectRle => build_svg_rect_rle(&rgba),
        PixelCodeFormat::CssBoxShadow => build_css_box_shadow(&rgba, pixel_px),
        PixelCodeFormat::COled1Bit => build_c_oled_1bit(&rgba, &ident, opts.invert_1bit),
        PixelCodeFormat::CRgb565 => build_c_rgb565(&rgba, &ident),
        PixelCodeFormat::RustRgba => build_rust_rgba(&rgba, &ident),
        PixelCodeFormat::DataUri => unreachable!(),
    };

    Ok(PixelCodeResponse {
        filename: filename.to_string(),
        format: opts.format.as_str().to_string(),
        language: opts.format.language_hint().to_string(),
        source_width,
        source_height,
        output_width: target_w,
        output_height: target_h,
        element_count,
        byte_size: code.len(),
        code,
    })
}

fn sanitize_ident(filename: &str) -> String {
    let stem = sanitize_doc_stem(filename, "sprite")
        .replace('-', "_")
        .to_ascii_lowercase();
    if stem
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
    {
        stem
    } else {
        format!("img_{stem}")
    }
}

fn build_svg_rect_rle(rgba: &image::RgbaImage) -> (String, usize) {
    let (w, h) = rgba.dimensions();
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" shape-rendering=\"crispEdges\">\n"
    );
    let mut rects = 0usize;

    for y in 0..h {
        let mut x = 0u32;
        while x < w {
            let p = rgba.get_pixel(x, y).0;
            if p[3] == 0 {
                x += 1;
                continue;
            }
            let mut run = 1u32;
            while x + run < w && rgba.get_pixel(x + run, y).0 == p {
                run += 1;
            }
            if p[3] == 255 {
                let _ = writeln!(
                    out,
                    "  <rect x=\"{x}\" y=\"{y}\" width=\"{run}\" height=\"1\" fill=\"#{:02x}{:02x}{:02x}\"/>",
                    p[0], p[1], p[2]
                );
            } else {
                let alpha = (p[3] as f32 / 255.0 * 100.0).round() / 100.0;
                let _ = writeln!(
                    out,
                    "  <rect x=\"{x}\" y=\"{y}\" width=\"{run}\" height=\"1\" fill=\"#{:02x}{:02x}{:02x}\" fill-opacity=\"{alpha}\"/>",
                    p[0], p[1], p[2]
                );
            }
            rects += 1;
            x += run;
        }
    }

    out.push_str("</svg>\n");
    (out, rects)
}

fn build_css_box_shadow(rgba: &image::RgbaImage, px: u32) -> (String, usize) {
    let (w, h) = rgba.dimensions();
    let mut shadows = Vec::new();

    for y in 0..h {
        for x in 0..w {
            let p = rgba.get_pixel(x, y).0;
            if p[3] == 0 {
                continue;
            }
            let color = if p[3] == 255 {
                format!("#{:02x}{:02x}{:02x}", p[0], p[1], p[2])
            } else {
                format!(
                    "rgba({},{},{},{:.2})",
                    p[0],
                    p[1],
                    p[2],
                    p[3] as f32 / 255.0
                )
            };
            shadows.push(format!("{}px {}px 0 {color}", (x + 1) * px, (y + 1) * px));
        }
    }

    let count = shadows.len();
    let shadow_str = if shadows.is_empty() {
        "none".to_string()
    } else {
        shadows.join(",\n    ")
    };

    let code = format!(
        ".pixel-art-stage {{\n  position: relative;\n  width: {}px;\n  height: {}px;\n}}\n.pixel-art-stage::before {{\n  content: \"\";\n  position: absolute;\n  top: -{}px;\n  left: -{}px;\n  width: {px}px;\n  height: {px}px;\n  box-shadow:\n    {shadow_str};\n}}\n",
        w * px,
        h * px,
        px,
        px
    );
    (code, count)
}

fn build_c_oled_1bit(rgba: &image::RgbaImage, ident: &str, invert: bool) -> (String, usize) {
    let (w, h) = rgba.dimensions();
    let bytes_per_row = w.div_ceil(8);
    let mut packed = Vec::with_capacity((bytes_per_row * h) as usize);

    for y in 0..h {
        for byte_idx in 0..bytes_per_row {
            let mut b = 0u8;
            for bit in 0..8u32 {
                let x = byte_idx * 8 + bit;
                if x < w {
                    let p = rgba.get_pixel(x, y).0;
                    // Luminance Rec. 601; treat transparent pixels as dark
                    let lum = if p[3] < 128 {
                        0u32
                    } else {
                        (299 * p[0] as u32 + 587 * p[1] as u32 + 114 * p[2] as u32) / 1000
                    };
                    let mut on = lum >= 128;
                    if invert {
                        on = !on;
                    }
                    if on {
                        b |= 1 << (7 - bit);
                    }
                }
            }
            packed.push(b);
        }
    }

    let mut out = format!(
        "// 1-bit horizontal-packed bitmap (SSD1306 / OLED)\n#define {upper}_WIDTH {w}\n#define {upper}_HEIGHT {h}\nconst uint8_t {ident}_bitmap[{len}] PROGMEM = {{\n",
        upper = ident.to_ascii_uppercase(),
        len = packed.len()
    );

    for chunk in packed.chunks(12) {
        out.push_str("  ");
        for (i, byte) in chunk.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            let _ = write!(out, "0x{byte:02X}");
        }
        out.push_str(",\n");
    }
    out.push_str("};\n");
    (out, packed.len())
}

fn build_c_rgb565(rgba: &image::RgbaImage, ident: &str) -> (String, usize) {
    let (w, h) = rgba.dimensions();
    let mut words = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let p = rgba.get_pixel(x, y).0;
            let r5 = ((p[0] as u16) >> 3) & 0x1F;
            let g6 = ((p[1] as u16) >> 2) & 0x3F;
            let b5 = ((p[2] as u16) >> 3) & 0x1F;
            words.push((r5 << 11) | (g6 << 5) | b5);
        }
    }

    let mut out = format!(
        "// 16-bit RGB565 pixel array (TFT LCD)\n#define {upper}_WIDTH {w}\n#define {upper}_HEIGHT {h}\nconst uint16_t {ident}_rgb565[{len}] = {{\n",
        upper = ident.to_ascii_uppercase(),
        len = words.len()
    );
    for chunk in words.chunks(10) {
        out.push_str("  ");
        for (i, word) in chunk.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            let _ = write!(out, "0x{word:04X}");
        }
        out.push_str(",\n");
    }
    out.push_str("};\n");
    (out, words.len())
}

fn build_rust_rgba(rgba: &image::RgbaImage, ident: &str) -> (String, usize) {
    let (w, h) = rgba.dimensions();
    let raw = rgba.as_raw();
    let upper = ident.to_ascii_uppercase();
    let mut out = format!(
        "pub const {upper}_WIDTH: u32 = {w};\npub const {upper}_HEIGHT: u32 = {h};\npub const {upper}_RGBA: &[u8] = &[\n"
    );
    for chunk in raw.chunks(16) {
        out.push_str("    ");
        for (i, byte) in chunk.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            let _ = write!(out, "0x{byte:02x}");
        }
        out.push_str(",\n");
    }
    out.push_str("];\n");
    (out, (w * h) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, Rgba, RgbaImage};
    use std::io::Cursor;

    fn sample_png() -> Vec<u8> {
        let mut img = RgbaImage::from_pixel(16, 16, Rgba([15, 23, 42, 255]));
        for y in 4..12 {
            for x in 4..12 {
                img.put_pixel(x, y, Rgba([249, 115, 22, 255]));
            }
        }
        let mut out = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(img)
            .write_to(&mut out, ImageFormat::Png)
            .expect("encode png");
        out.into_inner()
    }

    #[test]
    fn pixel_code_supports_all_six_formats() {
        let png = sample_png();

        for fmt in [
            PixelCodeFormat::SvgRectRle,
            PixelCodeFormat::CssBoxShadow,
            PixelCodeFormat::COled1Bit,
            PixelCodeFormat::CRgb565,
            PixelCodeFormat::RustRgba,
            PixelCodeFormat::DataUri,
        ] {
            let res = generate_pixel_code(
                "badge.png",
                "image/png",
                &png,
                PixelCodeOptions {
                    format: fmt,
                    target_width: 16,
                    ..PixelCodeOptions::default()
                },
            )
            .expect("generate pixel code");
            assert!(!res.code.is_empty());
            assert!(res.element_count >= 1);
        }
    }
}
