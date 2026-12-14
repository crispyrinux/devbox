use std::collections::HashSet;
use std::io::{Cursor, Write};
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageFormat, Rgb, RgbImage};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::error::AppError;

pub const ALLOWED_IMAGE_MIMES: [&str; 3] = ["image/png", "image/jpeg", "image/webp"];
pub const MAX_BATCH_FILES: usize = 20;
pub const MAX_BATCH_TOTAL_BYTES: usize = 50 * 1024 * 1024;
const MIN_DIMENSION: u32 = 16;
const MAX_DIMENSION: u32 = 16_384;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputImageFormat {
    Webp,
    Png,
    Jpg,
    Keep,
}

impl OutputImageFormat {
    pub fn from_form_str(raw: &str) -> Result<Self, AppError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "webp" | "" => Ok(Self::Webp),
            "png" => Ok(Self::Png),
            "jpg" | "jpeg" => Ok(Self::Jpg),
            "keep" | "original" => Ok(Self::Keep),
            other => Err(AppError::Validation(format!(
                "unsupported output format '{other}'; expected webp, png, jpg, or keep"
            ))),
        }
    }

    fn resolve_for_mime(self, mime: &str) -> Result<ResolvedFormat, AppError> {
        match self {
            Self::Webp => Ok(ResolvedFormat::Webp),
            Self::Png => Ok(ResolvedFormat::Png),
            Self::Jpg => Ok(ResolvedFormat::Jpg),
            Self::Keep => match mime {
                "image/png" => Ok(ResolvedFormat::Png),
                "image/jpeg" => Ok(ResolvedFormat::Jpg),
                "image/webp" => Ok(ResolvedFormat::Webp),
                other => Err(AppError::Validation(format!(
                    "cannot keep unsupported MIME '{other}'"
                ))),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResolvedFormat {
    Webp,
    Png,
    Jpg,
}

impl ResolvedFormat {
    fn extension(self) -> &'static str {
        match self {
            Self::Webp => "webp",
            Self::Png => "png",
            Self::Jpg => "jpg",
        }
    }

    fn mime(self) -> &'static str {
        match self {
            Self::Webp => "image/webp",
            Self::Png => "image/png",
            Self::Jpg => "image/jpeg",
        }
    }

    fn label(self) -> &'static str {
        self.extension()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ProcessOptions {
    pub format: OutputImageFormat,
    pub quality: u8,
    pub max_width: Option<u32>,
    pub max_height: Option<u32>,
}

impl ProcessOptions {
    pub fn validate(&self) -> Result<(), AppError> {
        if !(1..=100).contains(&self.quality) {
            return Err(AppError::Validation(
                "quality must be between 1 and 100".to_string(),
            ));
        }
        if let Some(w) = self.max_width {
            if !(MIN_DIMENSION..=MAX_DIMENSION).contains(&w) {
                return Err(AppError::Validation(format!(
                    "max_width must be between {MIN_DIMENSION} and {MAX_DIMENSION}"
                )));
            }
        }
        if let Some(h) = self.max_height {
            if !(MIN_DIMENSION..=MAX_DIMENSION).contains(&h) {
                return Err(AppError::Validation(format!(
                    "max_height must be between {MIN_DIMENSION} and {MAX_DIMENSION}"
                )));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct InputImage {
    pub filename: String,
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessedItemReport {
    pub original_name: String,
    pub output_name: String,
    pub original_bytes: usize,
    pub output_bytes: usize,
    pub original_width: u32,
    pub original_height: u32,
    pub output_width: u32,
    pub output_height: u32,
    pub output_format: String,
    pub exif_stripped: bool,
}

#[derive(Debug)]
pub struct ProcessedArtifact {
    pub download_filename: String,
    pub download_mime: &'static str,
    pub archive_bytes: Vec<u8>,
    pub is_zip: bool,
    pub total_original_bytes: usize,
    pub total_output_bytes: usize,
    pub items: Vec<ProcessedItemReport>,
}

struct SingleOutput {
    report: ProcessedItemReport,
    encoded_bytes: Vec<u8>,
    resolved_format: ResolvedFormat,
}

pub fn process_batch_sync(
    inputs: &[InputImage],
    options: ProcessOptions,
) -> Result<ProcessedArtifact, AppError> {
    process_batch_with_limits(inputs, options, MAX_BATCH_FILES, MAX_BATCH_TOTAL_BYTES, 4)
}

pub fn process_batch_with_limits(
    inputs: &[InputImage],
    options: ProcessOptions,
    max_files: usize,
    max_total_bytes: usize,
    parallel_chunk: usize,
) -> Result<ProcessedArtifact, AppError> {
    options.validate()?;
    if inputs.is_empty() {
        return Err(AppError::Validation(
            "at least one image file is required".to_string(),
        ));
    }
    if inputs.len() > max_files {
        return Err(AppError::Validation(format!(
            "batch exceeds maximum of {max_files} images"
        )));
    }

    let total_bytes: usize = inputs.iter().map(|item| item.bytes.len()).sum();
    if total_bytes > max_total_bytes {
        return Err(AppError::Validation(format!(
            "batch exceeds maximum total size of {} MiB",
            max_total_bytes / (1024 * 1024)
        )));
    }

    // Bounded parallel chunks cap simultaneous decoded RGBA bitmaps in RAM on large photo batches.
    let chunk_size = parallel_chunk.clamp(1, 16);
    let mut processed: Vec<SingleOutput> = Vec::with_capacity(inputs.len());
    for chunk in inputs.chunks(chunk_size) {
        let mut chunk_out: Vec<SingleOutput> = chunk
            .par_iter()
            .map(|input| process_single(input, options))
            .collect::<Result<Vec<_>, _>>()?;
        processed.append(&mut chunk_out);
    }

    deduplicate_output_names(&mut processed);

    let total_original_bytes: usize = processed.iter().map(|p| p.report.original_bytes).sum();
    let total_output_bytes: usize = processed.iter().map(|p| p.report.output_bytes).sum();

    if processed.len() == 1 {
        let single = processed
            .pop()
            .ok_or_else(|| AppError::Internal("expected single processed image".to_string()))?;
        return Ok(ProcessedArtifact {
            download_filename: single.report.output_name.clone(),
            download_mime: single.resolved_format.mime(),
            archive_bytes: single.encoded_bytes,
            is_zip: false,
            total_original_bytes,
            total_output_bytes,
            items: vec![single.report],
        });
    }

    let archive_bytes = build_zip_archive(&processed)?;
    let reports = processed.into_iter().map(|p| p.report).collect();

    Ok(ProcessedArtifact {
        download_filename: "devbox-images.zip".to_string(),
        download_mime: "application/zip",
        archive_bytes,
        is_zip: true,
        total_original_bytes,
        total_output_bytes,
        items: reports,
    })
}

fn process_single(input: &InputImage, options: ProcessOptions) -> Result<SingleOutput, AppError> {
    let resolved_format = options.format.resolve_for_mime(input.mime)?;
    let decoded = image::load_from_memory(&input.bytes).map_err(|err| {
        AppError::Validation(format!("failed to decode '{}': {err}", input.filename))
    })?;

    let (orig_w, orig_h) = decoded.dimensions();
    let resized = resize_if_needed(decoded, options.max_width, options.max_height);
    let (out_w, out_h) = resized.dimensions();

    // Fresh encoding from pixel buffers omits source APP1/EXIF/XMP metadata chunks.
    let encoded_bytes = encode_image(&resized, resolved_format, options.quality)?;
    let stem = sanitize_stem(&input.filename);
    let output_name = format!("{stem}.{}", resolved_format.extension());

    Ok(SingleOutput {
        report: ProcessedItemReport {
            original_name: input.filename.clone(),
            output_name,
            original_bytes: input.bytes.len(),
            output_bytes: encoded_bytes.len(),
            original_width: orig_w,
            original_height: orig_h,
            output_width: out_w,
            output_height: out_h,
            output_format: resolved_format.label().to_string(),
            exif_stripped: true,
        },
        encoded_bytes,
        resolved_format,
    })
}

fn resize_if_needed(
    img: DynamicImage,
    max_width: Option<u32>,
    max_height: Option<u32>,
) -> DynamicImage {
    if max_width.is_none() && max_height.is_none() {
        return img;
    }

    let target_w = max_width.unwrap_or(u32::MAX);
    let target_h = max_height.unwrap_or(u32::MAX);
    let (orig_w, orig_h) = img.dimensions();

    if orig_w <= target_w && orig_h <= target_h {
        return img;
    }

    img.resize(target_w, target_h, FilterType::Lanczos3)
}

fn encode_image(
    img: &DynamicImage,
    format: ResolvedFormat,
    quality: u8,
) -> Result<Vec<u8>, AppError> {
    let mut out = Vec::new();
    match format {
        ResolvedFormat::Png => {
            img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
                .map_err(|err| AppError::Internal(format!("png encode failed: {err}")))?;
        }
        ResolvedFormat::Webp => {
            img.write_to(&mut Cursor::new(&mut out), ImageFormat::WebP)
                .map_err(|err| AppError::Internal(format!("webp encode failed: {err}")))?;
        }
        ResolvedFormat::Jpg => {
            let rgb = flatten_alpha_to_rgb8(img);
            let mut encoder = JpegEncoder::new_with_quality(&mut out, quality);
            encoder
                .encode_image(&rgb)
                .map_err(|err| AppError::Internal(format!("jpeg encode failed: {err}")))?;
        }
    }
    Ok(out)
}

fn flatten_alpha_to_rgb8(img: &DynamicImage) -> RgbImage {
    if !img.color().has_alpha() {
        return img.to_rgb8();
    }

    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut rgb = RgbImage::new(width, height);

    for (x, y, px) in rgba.enumerate_pixels() {
        let alpha = u16::from(px[3]);
        let inv_alpha = 255 - alpha;
        let r = ((u16::from(px[0]) * alpha + 255 * inv_alpha) / 255) as u8;
        let g = ((u16::from(px[1]) * alpha + 255 * inv_alpha) / 255) as u8;
        let b = ((u16::from(px[2]) * alpha + 255 * inv_alpha) / 255) as u8;
        rgb.put_pixel(x, y, Rgb([r, g, b]));
    }

    rgb
}

fn sanitize_stem(filename: &str) -> String {
    let raw_stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");

    let mut clean = String::with_capacity(raw_stem.len().min(64));
    for ch in raw_stem.chars() {
        if clean.len() >= 64 {
            break;
        }
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            clean.push(ch);
        } else if !clean.ends_with('_') {
            clean.push('_');
        }
    }

    let trimmed = clean.trim_matches('_');
    if trimmed.is_empty() {
        "image".to_string()
    } else {
        trimmed.to_string()
    }
}

fn deduplicate_output_names(items: &mut [SingleOutput]) {
    let mut seen: HashSet<String> = HashSet::with_capacity(items.len());
    for item in items {
        let initial = item.report.output_name.clone();
        if seen.insert(initial.clone()) {
            continue;
        }

        let ext = item.resolved_format.extension();
        let stem = Path::new(&initial)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("image");

        let mut counter = 2usize;
        loop {
            let candidate = format!("{stem}-{counter}.{ext}");
            if seen.insert(candidate.clone()) {
                item.report.output_name = candidate;
                break;
            }
            counter += 1;
        }
    }
}

fn build_zip_archive(items: &[SingleOutput]) -> Result<Vec<u8>, AppError> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut writer = ZipWriter::new(&mut cursor);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

        for item in items {
            writer
                .start_file(&item.report.output_name, options)
                .map_err(|err| AppError::Internal(format!("zip start_file failed: {err}")))?;
            writer
                .write_all(&item.encoded_bytes)
                .map_err(|err| AppError::Internal(format!("zip write failed: {err}")))?;
        }

        writer
            .finish()
            .map_err(|err| AppError::Internal(format!("zip finish failed: {err}")))?;
    }
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};
    use zip::ZipArchive;

    fn sample_png_bytes(width: u32, height: u32) -> Vec<u8> {
        let img = ImageBuffer::from_fn(width, height, |x, y| {
            Rgba([(x % 255) as u8, (y % 255) as u8, 128, 255])
        });
        let dyn_img = DynamicImage::ImageRgba8(img);
        let mut out = Vec::new();
        dyn_img
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .expect("encode sample png");
        out
    }

    #[test]
    fn single_image_resizes_and_converts_to_webp() {
        let input = InputImage {
            filename: "photo one.png".to_string(),
            mime: "image/png",
            bytes: sample_png_bytes(240, 120),
        };

        let result = process_batch_sync(
            &[input],
            ProcessOptions {
                format: OutputImageFormat::Webp,
                quality: 82,
                max_width: Some(120),
                max_height: None,
            },
        )
        .expect("single image process succeeds");

        assert!(!result.is_zip);
        assert_eq!(result.download_filename, "photo_one.webp");
        assert_eq!(result.download_mime, "image/webp");
        assert_eq!(result.items.len(), 1);
        assert_eq!(result.items[0].original_width, 240);
        assert_eq!(result.items[0].original_height, 120);
        assert_eq!(result.items[0].output_width, 120);
        assert_eq!(result.items[0].output_height, 60);
        assert!(result.items[0].exif_stripped);

        let decoded = image::load_from_memory(&result.archive_bytes).expect("valid webp output");
        assert_eq!(decoded.dimensions(), (120, 60));
    }

    #[test]
    fn multi_image_batch_creates_zip_with_deduplicated_names() {
        let inputs = vec![
            InputImage {
                filename: "banner.png".to_string(),
                mime: "image/png",
                bytes: sample_png_bytes(100, 100),
            },
            InputImage {
                filename: "banner.jpg".to_string(),
                mime: "image/png",
                bytes: sample_png_bytes(80, 40),
            },
        ];

        let result = process_batch_sync(
            &inputs,
            ProcessOptions {
                format: OutputImageFormat::Jpg,
                quality: 80,
                max_width: None,
                max_height: None,
            },
        )
        .expect("batch jpeg zip succeeds");

        assert!(result.is_zip);
        assert_eq!(result.download_filename, "devbox-images.zip");
        assert_eq!(result.download_mime, "application/zip");
        assert_eq!(result.items[0].output_name, "banner.jpg");
        assert_eq!(result.items[1].output_name, "banner-2.jpg");

        let mut archive = ZipArchive::new(Cursor::new(&result.archive_bytes)).expect("valid zip");
        assert_eq!(archive.len(), 2);
        assert!(archive.by_name("banner.jpg").is_ok());
        assert!(archive.by_name("banner-2.jpg").is_ok());
    }

    #[test]
    fn rejects_invalid_quality_and_dimensions() {
        let input = InputImage {
            filename: "tiny.png".to_string(),
            mime: "image/png",
            bytes: sample_png_bytes(32, 32),
        };

        let bad_quality = process_batch_sync(
            std::slice::from_ref(&input),
            ProcessOptions {
                format: OutputImageFormat::Png,
                quality: 0,
                max_width: None,
                max_height: None,
            },
        );
        assert!(matches!(bad_quality, Err(AppError::Validation(_))));

        let bad_width = process_batch_sync(
            &[input],
            ProcessOptions {
                format: OutputImageFormat::Png,
                quality: 85,
                max_width: Some(8),
                max_height: None,
            },
        );
        assert!(matches!(bad_width, Err(AppError::Validation(_))));
    }
}
