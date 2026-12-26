use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Instant;

use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageFormat, Rgba, RgbaImage};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::AppError;
use crate::tools::docs::pdf_to_docx::sanitize_doc_stem;

pub const PREPROCESS_DIR_PREFIX: &str = "devbox_pre_";
pub const MIN_QUANTIZE_COLORS: u8 = 2;
pub const MAX_QUANTIZE_COLORS: u8 = 16;
pub const MAX_SMOOTH_RADIUS: u8 = 3;
pub const MAX_KNOCKOUT_TOLERANCE: u8 = 100;
pub const MAX_PALETTE_REMAP_RULES: usize = 32;
const REMAP_UNQUANTIZED_TOLERANCE_SQ: u32 = 16 * 16;
const MAX_SMOOTH_WORK_DIM: u32 = 2048;
const MAX_KMEANS_SAMPLES: usize = 24_000;
const KMEANS_ITERATIONS: usize = 12;
const MAX_RGB_DISTANCE: f64 = 441.672_955_930_063_7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CropRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnockoutMode {
    #[default]
    None,
    AutoCorners,
    PickColor,
    SoftAlpha,
}

impl KnockoutMode {
    pub fn from_form_str(raw: &str) -> Result<Self, AppError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "none" | "off" => Ok(Self::None),
            "auto_corners" | "auto" | "corners" => Ok(Self::AutoCorners),
            "pick_color" | "pick" | "color" => Ok(Self::PickColor),
            "soft_alpha" | "color_to_alpha" | "fade" => Ok(Self::SoftAlpha),
            other => Err(AppError::Validation(format!(
                "unsupported knockout_mode '{other}'; expected none, auto_corners, pick_color, or soft_alpha"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::AutoCorners => "auto_corners",
            Self::PickColor => "pick_color",
            Self::SoftAlpha => "soft_alpha",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteRemapRule {
    pub from: [u8; 3],
    pub to: [u8; 3],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreprocessOptions {
    pub crop: Option<CropRect>,
    pub knockout_mode: KnockoutMode,
    pub knockout_rgb: Option<[u8; 3]>,
    pub fade_ink_rgb: Option<[u8; 3]>,
    pub knockout_tolerance: u8,
    pub knockout_edge_only: bool,
    pub smooth_radius: u8,
    pub quantize_colors: Option<u8>,
    pub palette_remap: Vec<PaletteRemapRule>,
}

impl Default for PreprocessOptions {
    fn default() -> Self {
        Self {
            crop: None,
            knockout_mode: KnockoutMode::None,
            knockout_rgb: None,
            fade_ink_rgb: None,
            knockout_tolerance: 18,
            knockout_edge_only: true,
            smooth_radius: 1,
            quantize_colors: Some(6),
            palette_remap: Vec::new(),
        }
    }
}

impl PreprocessOptions {
    pub fn validate(&self) -> Result<(), AppError> {
        if let Some(rect) = self.crop {
            if rect.width == 0 || rect.height == 0 {
                return Err(AppError::Validation(
                    "Crop width and height must both be > 0.".to_string(),
                ));
            }
        }
        if self.knockout_tolerance > MAX_KNOCKOUT_TOLERANCE {
            return Err(AppError::Validation(format!(
                "knockout_tolerance must be between 0 and {MAX_KNOCKOUT_TOLERANCE}."
            )));
        }
        if self.knockout_mode == KnockoutMode::PickColor && self.knockout_rgb.is_none() {
            return Err(AppError::Validation(
                "knockout_color (#RRGGBB) is required when knockout_mode is pick_color."
                    .to_string(),
            ));
        }
        if self.knockout_mode == KnockoutMode::SoftAlpha {
            if let (Some(base), Some(ink)) = (self.knockout_rgb, self.fade_ink_rgb) {
                if base == ink {
                    return Err(AppError::Validation(
                        "fade_ink_color must differ from knockout_color when using soft_alpha mode."
                            .to_string(),
                    ));
                }
            }
        }
        if self.smooth_radius > MAX_SMOOTH_RADIUS {
            return Err(AppError::Validation(format!(
                "smooth_radius must be between 0 and {MAX_SMOOTH_RADIUS}."
            )));
        }
        if let Some(k) = self.quantize_colors {
            if !(MIN_QUANTIZE_COLORS..=MAX_QUANTIZE_COLORS).contains(&k) {
                return Err(AppError::Validation(format!(
                    "quantize_colors must be between {MIN_QUANTIZE_COLORS} and {MAX_QUANTIZE_COLORS}."
                )));
            }
        }
        if self.palette_remap.len() > MAX_PALETTE_REMAP_RULES {
            return Err(AppError::Validation(format!(
                "palette_remap supports at most {MAX_PALETTE_REMAP_RULES} color mapping rules."
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PaletteSwatch {
    pub hex: String,
    pub percent: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct PreprocessResponse {
    pub id: String,
    pub filename: String,
    pub source_width: u32,
    pub source_height: u32,
    pub output_width: u32,
    pub output_height: u32,
    pub knockout_mode: String,
    pub removed_bg_pixels: u64,
    pub soft_alpha_pixels: u64,
    pub detected_bg_hex: Option<String>,
    pub fade_ink_hex: Option<String>,
    pub smooth_radius: u8,
    pub quantize_colors: Option<u8>,
    pub remapped_pixels: u64,
    pub palette: Vec<PaletteSwatch>,
    pub byte_size: usize,
    pub duration_ms: u64,
    pub download_filename: String,
    pub preview_url: String,
    pub download_url: String,
}

pub struct PreprocessOutput {
    pub source_width: u32,
    pub source_height: u32,
    pub output_width: u32,
    pub output_height: u32,
    pub removed_bg_pixels: u64,
    pub soft_alpha_pixels: u64,
    pub detected_bg_hex: Option<String>,
    pub fade_ink_hex: Option<String>,
    pub remapped_pixels: u64,
    pub palette: Vec<PaletteSwatch>,
    pub png_bytes: Vec<u8>,
    pub duration_ms: u64,
}

pub fn parse_hex_rgb(raw: &str) -> Result<[u8; 3], AppError> {
    let hex = raw.trim().strip_prefix('#').unwrap_or(raw.trim());
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AppError::Validation(format!(
            "Invalid hex color '{raw}'. Expected #RRGGBB."
        )));
    }
    let r = u8::from_str_radix(&hex[0..2], 16)
        .map_err(|_| AppError::Validation(format!("Invalid red channel in '{raw}'.")))?;
    let g = u8::from_str_radix(&hex[2..4], 16)
        .map_err(|_| AppError::Validation(format!("Invalid green channel in '{raw}'.")))?;
    let b = u8::from_str_radix(&hex[4..6], 16)
        .map_err(|_| AppError::Validation(format!("Invalid blue channel in '{raw}'.")))?;
    Ok([r, g, b])
}

pub fn format_rgb_hex(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

#[derive(Debug, Deserialize)]
struct RemapPairInput {
    from: String,
    to: String,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RemapPayloadInput {
    Map(HashMap<String, String>),
    List(Vec<RemapPairInput>),
}

pub fn parse_palette_remap_json(raw: &str) -> Result<Vec<PaletteRemapRule>, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let parsed: RemapPayloadInput = serde_json::from_str(trimmed).map_err(|err| {
        AppError::Validation(format!(
            "Invalid palette_remap JSON (expected {{\"#src\":\"#dst\"}} or [{{\"from\":\"#src\",\"to\":\"#dst\"}}]): {err}"
        ))
    })?;

    let pairs: Vec<(String, String)> = match parsed {
        RemapPayloadInput::Map(map) => {
            let mut entries: Vec<(String, String)> = map.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            entries
        }
        RemapPayloadInput::List(list) => list.into_iter().map(|p| (p.from, p.to)).collect(),
    };

    if pairs.len() > MAX_PALETTE_REMAP_RULES {
        return Err(AppError::Validation(format!(
            "palette_remap supports at most {MAX_PALETTE_REMAP_RULES} color mapping rules."
        )));
    }

    let mut rules = Vec::with_capacity(pairs.len());
    for (src_hex, dst_hex) in pairs {
        let from = parse_hex_rgb(&src_hex)?;
        let to = parse_hex_rgb(&dst_hex)?;
        if from != to {
            rules.push(PaletteRemapRule { from, to });
        }
    }
    Ok(rules)
}

pub fn preprocess_image_bytes(
    bytes: &[u8],
    opts: PreprocessOptions,
) -> Result<PreprocessOutput, AppError> {
    opts.validate()?;
    let started = Instant::now();

    let decoded = image::load_from_memory(bytes)
        .map_err(|err| AppError::Validation(format!("Failed decoding image: {err}")))?;
    let (source_width, source_height) = decoded.dimensions();
    if source_width == 0 || source_height == 0 {
        return Err(AppError::Validation(
            "Image has zero width or height.".to_string(),
        ));
    }

    let cropped = match opts.crop {
        Some(rect) => {
            let right = rect.x.checked_add(rect.width).ok_or_else(|| {
                AppError::Validation("Crop horizontal bounds overflow.".to_string())
            })?;
            let bottom = rect.y.checked_add(rect.height).ok_or_else(|| {
                AppError::Validation("Crop vertical bounds overflow.".to_string())
            })?;
            if right > source_width || bottom > source_height {
                return Err(AppError::Validation(format!(
                    "Crop rectangle ({}, {}, {}x{}) exceeds image dimensions ({source_width}x{source_height}).",
                    rect.x, rect.y, rect.width, rect.height
                )));
            }
            decoded.crop_imm(rect.x, rect.y, rect.width, rect.height)
        }
        None => decoded,
    };

    // Cap working dimensions when median smoothing is enabled so large 4K inputs stay interactive.
    let working = if opts.smooth_radius > 0
        && (cropped.width() > MAX_SMOOTH_WORK_DIM || cropped.height() > MAX_SMOOTH_WORK_DIM)
    {
        cropped.resize(
            MAX_SMOOTH_WORK_DIM,
            MAX_SMOOTH_WORK_DIM,
            FilterType::Lanczos3,
        )
    } else {
        cropped
    };

    let mut rgba = working.to_rgba8();

    let (
        removed_bg_pixels,
        soft_alpha_pixels,
        detected_bg_hex,
        fade_ink_hex,
        mut palette,
        remapped_pixels,
    ) = if opts.knockout_mode == KnockoutMode::SoftAlpha {
        // Median smooth runs before alpha unmixing so JPEG grain is cleaned without breaking smooth alpha ramps.
        if opts.smooth_radius > 0 {
            rgba = median_filter_rgba(&rgba, opts.smooth_radius);
        }
        let base = opts
            .knockout_rgb
            .unwrap_or_else(|| detect_corner_backdrop(&rgba));
        let (removed, soft) =
            apply_soft_color_to_alpha(&mut rgba, base, opts.fade_ink_rgb, opts.knockout_tolerance);
        let remapped = if opts.palette_remap.is_empty() {
            0
        } else {
            apply_palette_remap(&mut rgba, &opts.palette_remap, false)
        };
        let pal = extract_alpha_weighted_palette(&rgba, 16);
        (
            removed,
            soft,
            Some(format_rgb_hex(base)),
            opts.fade_ink_rgb.map(format_rgb_hex),
            pal,
            remapped,
        )
    } else {
        let (removed_bg_pixels, detected_bg_hex) = match opts.knockout_mode {
            KnockoutMode::None | KnockoutMode::SoftAlpha => (0, None),
            KnockoutMode::AutoCorners => {
                let seed = detect_corner_backdrop(&rgba);
                let removed = apply_backdrop_knockout(
                    &mut rgba,
                    seed,
                    opts.knockout_tolerance,
                    opts.knockout_edge_only,
                );
                (removed, Some(format_rgb_hex(seed)))
            }
            KnockoutMode::PickColor => {
                let seed = opts.knockout_rgb.ok_or_else(|| {
                    AppError::Validation(
                        "knockout_color (#RRGGBB) is required when knockout_mode is pick_color."
                            .to_string(),
                    )
                })?;
                let removed = apply_backdrop_knockout(
                    &mut rgba,
                    seed,
                    opts.knockout_tolerance,
                    opts.knockout_edge_only,
                );
                (removed, Some(format_rgb_hex(seed)))
            }
        };

        if opts.smooth_radius > 0 {
            rgba = median_filter_rgba(&rgba, opts.smooth_radius);
        }

        let mut pal = match opts.quantize_colors {
            Some(k) => quantize_rgba_kmeans(&mut rgba, k),
            None => extract_dominant_palette(&rgba, 16),
        };

        let remapped = if opts.palette_remap.is_empty() {
            0
        } else {
            let changed = apply_palette_remap(
                &mut rgba,
                &opts.palette_remap,
                opts.quantize_colors.is_some(),
            );
            pal = extract_exact_or_dominant_palette(&rgba, 16);
            changed
        };

        (removed_bg_pixels, 0, detected_bg_hex, None, pal, remapped)
    };

    // Ensure palette is never mutated unnecessarily when SoftAlpha has no remap.
    let _ = &mut palette;

    let (output_width, output_height) = rgba.dimensions();
    let mut png_cursor = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(rgba)
        .write_to(&mut png_cursor, ImageFormat::Png)
        .map_err(|err| AppError::Internal(format!("Failed encoding preprocessed PNG: {err}")))?;

    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

    Ok(PreprocessOutput {
        source_width,
        source_height,
        output_width,
        output_height,
        removed_bg_pixels,
        soft_alpha_pixels,
        detected_bg_hex,
        fade_ink_hex,
        remapped_pixels,
        palette,
        png_bytes: png_cursor.into_inner(),
        duration_ms,
    })
}

fn color_dist_sq(a: [u8; 3], b: [u8; 3]) -> u32 {
    let dr = i32::from(a[0]) - i32::from(b[0]);
    let dg = i32::from(a[1]) - i32::from(b[1]);
    let db = i32::from(a[2]) - i32::from(b[2]);
    (dr * dr + dg * dg + db * db) as u32
}

fn detect_corner_backdrop(img: &RgbaImage) -> [u8; 3] {
    let (w, h) = img.dimensions();
    let patch_w = w.min(3);
    let patch_h = h.min(3);
    let origins = [
        (0, 0),
        (w.saturating_sub(patch_w), 0),
        (0, h.saturating_sub(patch_h)),
        (w.saturating_sub(patch_w), h.saturating_sub(patch_h)),
    ];

    let mut samples = [[0_u8; 3]; 4];
    for (idx, (ox, oy)) in origins.iter().enumerate() {
        let mut sum_r = 0_u64;
        let mut sum_g = 0_u64;
        let mut sum_b = 0_u64;
        let mut count = 0_u64;
        for dy in 0..patch_h {
            for dx in 0..patch_w {
                let px = img.get_pixel(ox + dx, oy + dy).0;
                if px[3] > 0 {
                    sum_r += u64::from(px[0]);
                    sum_g += u64::from(px[1]);
                    sum_b += u64::from(px[2]);
                    count += 1;
                }
            }
        }
        if let (Some(r), Some(g), Some(b)) = (
            sum_r.checked_div(count),
            sum_g.checked_div(count),
            sum_b.checked_div(count),
        ) {
            samples[idx] = [r as u8, g as u8, b as u8];
        }
    }

    // Pick the geometric medoid of the 4 corners so one corner touching artwork does not skew detection.
    let mut best_idx = 0;
    let mut best_cost = u64::MAX;
    for i in 0..4 {
        let mut cost = 0_u64;
        for j in 0..4 {
            cost += u64::from(color_dist_sq(samples[i], samples[j]));
        }
        if cost < best_cost {
            best_cost = cost;
            best_idx = i;
        }
    }
    samples[best_idx]
}

fn tolerance_to_dist_sq(tolerance: u8) -> u32 {
    let dist = (f64::from(tolerance) / 100.0) * MAX_RGB_DISTANCE;
    (dist * dist).round() as u32
}

fn apply_backdrop_knockout(
    img: &mut RgbaImage,
    seed: [u8; 3],
    tolerance: u8,
    edge_only: bool,
) -> u64 {
    let (w, h) = img.dimensions();
    let max_dist_sq = tolerance_to_dist_sq(tolerance);

    if !edge_only {
        let mut removed = 0_u64;
        for px in img.pixels_mut() {
            if px.0[3] > 0 && color_dist_sq([px.0[0], px.0[1], px.0[2]], seed) <= max_dist_sq {
                *px = Rgba([0, 0, 0, 0]);
                removed += 1;
            }
        }
        return removed;
    }

    let total = (w as usize).saturating_mul(h as usize);
    let mut visited = vec![false; total];
    let mut queue = VecDeque::new();

    let mut try_enqueue = |x: u32, y: u32, img: &RgbaImage, visited: &mut [bool]| {
        let idx = (y as usize) * (w as usize) + (x as usize);
        if visited[idx] {
            return;
        }
        let px = img.get_pixel(x, y).0;
        let matches = px[3] == 0 || color_dist_sq([px[0], px[1], px[2]], seed) <= max_dist_sq;
        if matches {
            visited[idx] = true;
            queue.push_back((x, y));
        }
    };

    for x in 0..w {
        try_enqueue(x, 0, img, &mut visited);
        if h > 1 {
            try_enqueue(x, h - 1, img, &mut visited);
        }
    }
    for y in 1..h.saturating_sub(1) {
        try_enqueue(0, y, img, &mut visited);
        if w > 1 {
            try_enqueue(w - 1, y, img, &mut visited);
        }
    }

    let mut removed = 0_u64;
    while let Some((x, y)) = queue.pop_front() {
        let px = img.get_pixel_mut(x, y);
        if px.0[3] > 0 {
            *px = Rgba([0, 0, 0, 0]);
            removed += 1;
        }

        let neighbors = [
            x.checked_sub(1).map(|nx| (nx, y)),
            (x + 1 < w).then_some((x + 1, y)),
            y.checked_sub(1).map(|ny| (x, ny)),
            (y + 1 < h).then_some((x, y + 1)),
        ];
        for (nx, ny) in neighbors.into_iter().flatten() {
            let idx = (ny as usize) * (w as usize) + (nx as usize);
            if visited[idx] {
                continue;
            }
            let npx = img.get_pixel(nx, ny).0;
            if npx[3] == 0 || color_dist_sq([npx[0], npx[1], npx[2]], seed) <= max_dist_sq {
                visited[idx] = true;
                queue.push_back((nx, ny));
            }
        }
    }

    removed
}

fn median_filter_rgba(src: &RgbaImage, radius: u8) -> RgbaImage {
    let (w, h) = src.dimensions();
    let r = i32::from(radius.min(MAX_SMOOTH_RADIUS));
    let src_raw = src.as_raw();
    let w_usize = w as usize;
    let row_bytes = w_usize * 4;
    let mut out_raw = vec![0_u8; src_raw.len()];

    out_raw
        .par_chunks_mut(row_bytes)
        .enumerate()
        .for_each(|(y_usize, out_row)| {
            let y = y_usize as i32;
            let y_min = (y - r).max(0);
            let y_max = (y + r).min(h as i32 - 1);

            // Stack-allocated buffers fit up to radius=3 (7x7 = 49 samples) with zero heap allocations.
            let mut rs = [0_u8; 49];
            let mut gs = [0_u8; 49];
            let mut bs = [0_u8; 49];

            for x_usize in 0..w_usize {
                let base = y_usize * row_bytes + x_usize * 4;
                let alpha = src_raw[base + 3];
                if alpha < 128 {
                    out_row[x_usize * 4..x_usize * 4 + 4].copy_from_slice(&src_raw[base..base + 4]);
                    continue;
                }

                let x = x_usize as i32;
                let x_min = (x - r).max(0);
                let x_max = (x + r).min(w as i32 - 1);
                let mut count = 0_usize;

                for ny in y_min..=y_max {
                    let row_offset = (ny as usize) * row_bytes;
                    for nx in x_min..=x_max {
                        let idx = row_offset + (nx as usize) * 4;
                        if src_raw[idx + 3] >= 128 {
                            rs[count] = src_raw[idx];
                            gs[count] = src_raw[idx + 1];
                            bs[count] = src_raw[idx + 2];
                            count += 1;
                        }
                    }
                }

                if count == 0 {
                    out_row[x_usize * 4..x_usize * 4 + 4].copy_from_slice(&src_raw[base..base + 4]);
                    continue;
                }

                let mid = count / 2;
                let (_, med_r, _) = rs[..count].select_nth_unstable(mid);
                let (_, med_g, _) = gs[..count].select_nth_unstable(mid);
                let (_, med_b, _) = bs[..count].select_nth_unstable(mid);

                let dst = x_usize * 4;
                out_row[dst] = *med_r;
                out_row[dst + 1] = *med_g;
                out_row[dst + 2] = *med_b;
                out_row[dst + 3] = alpha;
            }
        });

    RgbaImage::from_raw(w, h, out_raw).unwrap_or_else(|| src.clone())
}

fn quantize_rgba_kmeans(img: &mut RgbaImage, k: u8) -> Vec<PaletteSwatch> {
    let target_k = usize::from(k.clamp(MIN_QUANTIZE_COLORS, MAX_QUANTIZE_COLORS));
    let raw = img.as_raw();
    let total_pixels = raw.len() / 4;
    let stride = (total_pixels / MAX_KMEANS_SAMPLES).max(1);

    let mut samples: Vec<[u8; 3]> = Vec::with_capacity(MAX_KMEANS_SAMPLES.min(total_pixels));
    for i in (0..total_pixels).step_by(stride) {
        let base = i * 4;
        if raw[base + 3] >= 128 {
            samples.push([raw[base], raw[base + 1], raw[base + 2]]);
        }
    }

    if samples.is_empty() {
        return Vec::new();
    }

    // Deterministic farthest-first seeding preserves distinct small accents (badges, gold text).
    let mut centroids = seed_centroids_farthest_first(&samples, target_k);
    let actual_k = centroids.len();

    for _ in 0..KMEANS_ITERATIONS {
        let mut sums = vec![[0_u64; 3]; actual_k];
        let mut counts = vec![0_u64; actual_k];

        for &px in &samples {
            let idx = nearest_centroid_idx(px, &centroids);
            sums[idx][0] += u64::from(px[0]);
            sums[idx][1] += u64::from(px[1]);
            sums[idx][2] += u64::from(px[2]);
            counts[idx] += 1;
        }

        let mut moved = false;
        for i in 0..actual_k {
            let c = counts[i];
            if let (Some(r), Some(g), Some(b)) = (
                sums[i][0].checked_div(c),
                sums[i][1].checked_div(c),
                sums[i][2].checked_div(c),
            ) {
                let next = [r as u8, g as u8, b as u8];
                if next != centroids[i] {
                    centroids[i] = next;
                    moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }

    let mut cluster_counts = vec![0_u64; actual_k];
    let mut opaque_total = 0_u64;
    for px in img.pixels_mut() {
        if px.0[3] < 128 {
            px.0[3] = 0;
            continue;
        }
        let idx = nearest_centroid_idx([px.0[0], px.0[1], px.0[2]], &centroids);
        let c = centroids[idx];
        *px = Rgba([c[0], c[1], c[2], 255]);
        cluster_counts[idx] += 1;
        opaque_total += 1;
    }

    build_palette_swatches(&centroids, &cluster_counts, opaque_total)
}

fn seed_centroids_farthest_first(samples: &[[u8; 3]], target_k: usize) -> Vec<[u8; 3]> {
    let mut sum_r = 0_u64;
    let mut sum_g = 0_u64;
    let mut sum_b = 0_u64;
    for &px in samples {
        sum_r += u64::from(px[0]);
        sum_g += u64::from(px[1]);
        sum_b += u64::from(px[2]);
    }
    let count = samples.len() as u64;
    let mean = [
        (sum_r / count) as u8,
        (sum_g / count) as u8,
        (sum_b / count) as u8,
    ];

    let mut first = samples[0];
    let mut first_dist = u32::MAX;
    for &px in samples {
        let d = color_dist_sq(px, mean);
        if d < first_dist {
            first_dist = d;
            first = px;
        }
    }

    let mut centroids = Vec::with_capacity(target_k);
    centroids.push(first);
    let mut min_dists: Vec<u32> = samples.iter().map(|&p| color_dist_sq(p, first)).collect();

    while centroids.len() < target_k {
        let mut farthest_idx = None;
        let mut farthest_dist = 0_u32;
        for (idx, &d) in min_dists.iter().enumerate() {
            if d > farthest_dist {
                farthest_dist = d;
                farthest_idx = Some(idx);
            }
        }
        let Some(chosen_idx) = farthest_idx else {
            break;
        };
        let next_c = samples[chosen_idx];
        centroids.push(next_c);
        for (idx, &px) in samples.iter().enumerate() {
            let d = color_dist_sq(px, next_c);
            if d < min_dists[idx] {
                min_dists[idx] = d;
            }
        }
    }

    centroids
}

fn nearest_centroid_idx(px: [u8; 3], centroids: &[[u8; 3]]) -> usize {
    let mut best_idx = 0;
    let mut best_dist = u32::MAX;
    for (idx, &c) in centroids.iter().enumerate() {
        let d = color_dist_sq(px, c);
        if d < best_dist {
            best_dist = d;
            best_idx = idx;
        }
    }
    best_idx
}

fn build_palette_swatches(
    centroids: &[[u8; 3]],
    counts: &[u64],
    opaque_total: u64,
) -> Vec<PaletteSwatch> {
    if opaque_total == 0 {
        return Vec::new();
    }
    let mut merged: HashMap<[u8; 3], u64> = HashMap::new();
    for (&c, &cnt) in centroids.iter().zip(counts.iter()) {
        if cnt > 0 {
            *merged.entry(c).or_insert(0) += cnt;
        }
    }
    let mut pairs: Vec<([u8; 3], u64)> = merged.into_iter().collect();
    pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    pairs
        .into_iter()
        .map(|(rgb, cnt)| {
            let pct = ((cnt as f64 / opaque_total as f64) * 1000.0).round() / 10.0;
            PaletteSwatch {
                hex: format_rgb_hex(rgb),
                percent: pct as f32,
            }
        })
        .collect()
}

fn apply_palette_remap(img: &mut RgbaImage, rules: &[PaletteRemapRule], exact_only: bool) -> u64 {
    let mut lookup: HashMap<[u8; 3], [u8; 3]> = HashMap::with_capacity(rules.len());
    for rule in rules {
        lookup.insert(rule.from, rule.to);
    }

    let mut remapped = 0_u64;
    for px in img.pixels_mut() {
        if px.0[3] < 128 {
            continue;
        }
        let rgb = [px.0[0], px.0[1], px.0[2]];
        if let Some(&target) = lookup.get(&rgb) {
            px.0[0] = target[0];
            px.0[1] = target[1];
            px.0[2] = target[2];
            remapped += 1;
            continue;
        }
        if !exact_only {
            let mut best_target: Option<[u8; 3]> = None;
            let mut best_dist = REMAP_UNQUANTIZED_TOLERANCE_SQ;
            for rule in rules {
                let d = color_dist_sq(rgb, rule.from);
                if d <= best_dist {
                    best_dist = d;
                    best_target = Some(rule.to);
                }
            }
            if let Some(target) = best_target {
                px.0[0] = target[0];
                px.0[1] = target[1];
                px.0[2] = target[2];
                remapped += 1;
            }
        }
    }
    remapped
}

fn extract_exact_or_dominant_palette(img: &RgbaImage, limit: usize) -> Vec<PaletteSwatch> {
    let mut exact: HashMap<[u8; 3], u64> = HashMap::new();
    let mut opaque_total = 0_u64;
    let mut exceeded_exact_cap = false;

    for px in img.pixels() {
        if px.0[3] < 128 {
            continue;
        }
        opaque_total += 1;
        let rgb = [px.0[0], px.0[1], px.0[2]];
        if let Some(cnt) = exact.get_mut(&rgb) {
            *cnt += 1;
        } else if exact.len() < 64 {
            exact.insert(rgb, 1);
        } else {
            exceeded_exact_cap = true;
            break;
        }
    }

    if opaque_total == 0 {
        return Vec::new();
    }
    if exceeded_exact_cap {
        return extract_dominant_palette(img, limit);
    }

    let mut pairs: Vec<([u8; 3], u64)> = exact.into_iter().collect();
    pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    pairs
        .into_iter()
        .take(limit)
        .map(|(rgb, cnt)| {
            let pct = ((cnt as f64 / opaque_total as f64) * 1000.0).round() / 10.0;
            PaletteSwatch {
                hex: format_rgb_hex(rgb),
                percent: pct as f32,
            }
        })
        .collect()
}

fn channel_min_alpha(p: f64, b: f64) -> f64 {
    if p > b {
        let span = 255.0 - b;
        if span > 0.0 {
            (p - b) / span
        } else {
            1.0
        }
    } else if p < b {
        if b > 0.0 {
            (b - p) / b
        } else {
            1.0
        }
    } else {
        0.0
    }
}

/// Converts a base color into smooth transparency (`0..=255` alpha) for ink fades and smoky edges.
/// When `fade_ink` is set, projects pixels onto the `base -> ink` axis and emits clean uncontaminated ink RGB.
fn apply_soft_color_to_alpha(
    img: &mut RgbaImage,
    base: [u8; 3],
    fade_ink: Option<[u8; 3]>,
    tolerance: u8,
) -> (u64, u64) {
    let br = f64::from(base[0]);
    let bg = f64::from(base[1]);
    let bb = f64::from(base[2]);
    // Tolerance acts as a noise deadzone (0..45% of fade ramp) so JPEG ripples in the flat base become alpha=0.
    let deadzone = (f64::from(tolerance) / 100.0) * 0.45;
    let inv_span = (1.0 - deadzone).max(0.05);

    let ink_vec = fade_ink.and_then(|ink| {
        let dr = f64::from(ink[0]) - br;
        let dg = f64::from(ink[1]) - bg;
        let db = f64::from(ink[2]) - bb;
        let denom = dr * dr + dg * dg + db * db;
        if denom >= 1.0 {
            Some((ink, dr, dg, db, denom))
        } else {
            None
        }
    });

    let mut removed = 0_u64;
    let mut soft_alpha = 0_u64;

    for px in img.pixels_mut() {
        let orig_a = px.0[3];
        if orig_a == 0 {
            continue;
        }
        let orig_a_norm = f64::from(orig_a) / 255.0;
        let pr = f64::from(px.0[0]);
        let pg = f64::from(px.0[1]);
        let pb = f64::from(px.0[2]);

        if let Some((ink, dr, dg, db, denom)) = ink_vec {
            let t = (((pr - br) * dr + (pg - bg) * dg + (pb - bb) * db) / denom).clamp(0.0, 1.0);
            if t <= deadzone {
                *px = Rgba([0, 0, 0, 0]);
                removed += 1;
                continue;
            }
            let a = ((t - deadzone) / inv_span).clamp(0.0, 1.0);
            let final_a = (a * orig_a_norm * 255.0).round().clamp(0.0, 255.0) as u8;
            if final_a == 0 {
                *px = Rgba([0, 0, 0, 0]);
                removed += 1;
            } else {
                *px = Rgba([ink[0], ink[1], ink[2], final_a]);
                if final_a < 255 {
                    soft_alpha += 1;
                }
            }
        } else {
            let raw_a = channel_min_alpha(pr, br)
                .max(channel_min_alpha(pg, bg))
                .max(channel_min_alpha(pb, bb))
                .clamp(0.0, 1.0);
            if raw_a <= deadzone {
                *px = Rgba([0, 0, 0, 0]);
                removed += 1;
                continue;
            }
            let a = ((raw_a - deadzone) / inv_span).clamp(0.0, 1.0);
            let final_a = (a * orig_a_norm * 255.0).round().clamp(0.0, 255.0) as u8;
            if final_a == 0 {
                *px = Rgba([0, 0, 0, 0]);
                removed += 1;
            } else {
                // Reconstruct unmixed foreground color so removed base tint never leaves a colored halo.
                let ur = ((pr - (1.0 - raw_a) * br) / raw_a)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                let ug = ((pg - (1.0 - raw_a) * bg) / raw_a)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                let ub = ((pb - (1.0 - raw_a) * bb) / raw_a)
                    .round()
                    .clamp(0.0, 255.0) as u8;
                *px = Rgba([ur, ug, ub, final_a]);
                if final_a < 255 {
                    soft_alpha += 1;
                }
            }
        }
    }

    (removed, soft_alpha)
}

fn extract_alpha_weighted_palette(img: &RgbaImage, limit: usize) -> Vec<PaletteSwatch> {
    let mut buckets: HashMap<u16, (u64, u64, u64, u64)> = HashMap::new();
    let mut total_weight = 0_u64;

    for px in img.pixels() {
        let a = u64::from(px.0[3]);
        if a < 16 {
            continue;
        }
        total_weight += a;
        let key = (u16::from(px.0[0] >> 4) << 8)
            | (u16::from(px.0[1] >> 4) << 4)
            | u16::from(px.0[2] >> 4);
        let entry = buckets.entry(key).or_insert((0, 0, 0, 0));
        entry.0 += a;
        entry.1 += u64::from(px.0[0]) * a;
        entry.2 += u64::from(px.0[1]) * a;
        entry.3 += u64::from(px.0[2]) * a;
    }

    if total_weight == 0 {
        return Vec::new();
    }

    let mut ranked: Vec<(u64, [u8; 3])> = buckets
        .into_values()
        .filter_map(|(w, sr, sg, sb)| {
            Some((
                w,
                [
                    sr.checked_div(w)? as u8,
                    sg.checked_div(w)? as u8,
                    sb.checked_div(w)? as u8,
                ],
            ))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    ranked
        .into_iter()
        .take(limit)
        .map(|(w, rgb)| {
            let pct = ((w as f64 / total_weight as f64) * 1000.0).round() / 10.0;
            PaletteSwatch {
                hex: format_rgb_hex(rgb),
                percent: pct as f32,
            }
        })
        .collect()
}

fn extract_dominant_palette(img: &RgbaImage, limit: usize) -> Vec<PaletteSwatch> {
    let mut buckets: HashMap<u16, (u64, u64, u64, u64)> = HashMap::new();
    let mut opaque_total = 0_u64;

    for px in img.pixels() {
        if px.0[3] < 128 {
            continue;
        }
        opaque_total += 1;
        let key = (u16::from(px.0[0] >> 4) << 8)
            | (u16::from(px.0[1] >> 4) << 4)
            | u16::from(px.0[2] >> 4);
        let entry = buckets.entry(key).or_insert((0, 0, 0, 0));
        entry.0 += 1;
        entry.1 += u64::from(px.0[0]);
        entry.2 += u64::from(px.0[1]);
        entry.3 += u64::from(px.0[2]);
    }

    if opaque_total == 0 {
        return Vec::new();
    }

    let mut ranked: Vec<(u64, [u8; 3])> = buckets
        .into_values()
        .map(|(cnt, sr, sg, sb)| (cnt, [(sr / cnt) as u8, (sg / cnt) as u8, (sb / cnt) as u8]))
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    ranked
        .into_iter()
        .take(limit)
        .map(|(cnt, rgb)| {
            let pct = ((cnt as f64 / opaque_total as f64) * 1000.0).round() / 10.0;
            PaletteSwatch {
                hex: format_rgb_hex(rgb),
                percent: pct as f32,
            }
        })
        .collect()
}

pub fn save_preprocess_output(
    temp_dir: &Path,
    original_filename: &str,
    png_bytes: &[u8],
) -> Result<(String, String), AppError> {
    let id = Uuid::new_v4().to_string();
    let scoped = temp_dir.join(format!("{PREPROCESS_DIR_PREFIX}{id}"));
    std::fs::create_dir_all(&scoped)?;

    let stem = sanitize_doc_stem(original_filename, "preprocessed");
    let download_filename = format!("{stem}_clean.png");
    std::fs::write(scoped.join(&download_filename), png_bytes)?;
    Ok((id, download_filename))
}

pub fn resolve_preprocess_download(
    temp_dir: &Path,
    id: &str,
) -> Result<(PathBuf, String), AppError> {
    let parsed = Uuid::parse_str(id.trim())
        .map_err(|_| AppError::Validation("Invalid preprocess ID (expected UUID).".to_string()))?;
    let scoped = temp_dir.join(format!("{PREPROCESS_DIR_PREFIX}{parsed}"));
    if !scoped.is_dir() {
        return Err(AppError::NotFound(format!(
            "Preprocessed image '{parsed}' was not found or has expired."
        )));
    }

    for entry in std::fs::read_dir(&scoped)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("png") {
            let name = entry.file_name().to_string_lossy().into_owned();
            return Ok((path, name));
        }
    }

    Err(AppError::NotFound(format!(
        "Preprocessed PNG file for '{parsed}' is missing."
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};
    use tempfile::tempdir;

    fn encode_rgb_png(img: &RgbImage) -> Vec<u8> {
        let mut cursor = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(img.clone())
            .write_to(&mut cursor, ImageFormat::Png)
            .expect("encode png");
        cursor.into_inner()
    }

    #[test]
    fn crop_and_edge_knockout_preserve_interior_dark_island() {
        // Dark backdrop (#101010) around a red jersey square containing a dark interior island (#101010).
        let mut img = RgbImage::from_pixel(60, 60, Rgb([16, 16, 16]));
        for y in 10..50 {
            for x in 10..50 {
                img.put_pixel(x, y, Rgb([200, 30, 30]));
            }
        }
        for y in 24..36 {
            for x in 24..36 {
                img.put_pixel(x, y, Rgb([16, 16, 16]));
            }
        }

        let png = encode_rgb_png(&img);
        let out = preprocess_image_bytes(
            &png,
            PreprocessOptions {
                crop: Some(CropRect {
                    x: 4,
                    y: 4,
                    width: 52,
                    height: 52,
                }),
                knockout_mode: KnockoutMode::AutoCorners,
                knockout_rgb: None,
                fade_ink_rgb: None,
                knockout_tolerance: 10,
                knockout_edge_only: true,
                smooth_radius: 0,
                quantize_colors: None,
                palette_remap: Vec::new(),
            },
        )
        .expect("preprocess");

        assert_eq!(out.source_width, 60);
        assert_eq!(out.output_width, 52);
        assert_eq!(out.output_height, 52);
        assert_eq!(out.detected_bg_hex.as_deref(), Some("#101010"));
        assert!(out.removed_bg_pixels > 500);

        let decoded = image::load_from_memory(&out.png_bytes)
            .expect("decode output")
            .to_rgba8();
        // Outer corner must be transparent.
        assert_eq!(decoded.get_pixel(0, 0).0[3], 0);
        // Interior dark island (shifted by crop x=4,y=4 -> center at 26,26) must remain opaque.
        assert_eq!(decoded.get_pixel(26, 26).0[3], 255);
        // Red body remains opaque.
        assert_eq!(decoded.get_pixel(12, 12).0[3], 255);
    }

    #[test]
    fn smooth_and_quantize_flatten_shaded_gradient_to_k_colors() {
        let mut img = RgbImage::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                if x < 32 {
                    // Simulated red fabric shading gradient.
                    let shade = 150 + ((x + y) % 45) as u8;
                    img.put_pixel(x, y, Rgb([shade, 22, 22]));
                } else {
                    // Simulated dark sleeve shading gradient.
                    let shade = 18 + ((x + y) % 24) as u8;
                    img.put_pixel(x, y, Rgb([shade, shade, shade]));
                }
            }
        }
        // Single-pixel noise speckle inside red half.
        img.put_pixel(10, 10, Rgb([255, 255, 255]));

        let png = encode_rgb_png(&img);
        let out = preprocess_image_bytes(
            &png,
            PreprocessOptions {
                crop: None,
                knockout_mode: KnockoutMode::None,
                knockout_rgb: None,
                fade_ink_rgb: None,
                knockout_tolerance: 18,
                knockout_edge_only: true,
                smooth_radius: 1,
                quantize_colors: Some(2),
                palette_remap: Vec::new(),
            },
        )
        .expect("quantize");

        assert_eq!(out.palette.len(), 2);
        let decoded = image::load_from_memory(&out.png_bytes)
            .expect("decode")
            .to_rgba8();
        let mut unique = std::collections::HashSet::new();
        for px in decoded.pixels() {
            unique.insert(px.0);
        }
        assert_eq!(unique.len(), 2);
        // White speckle at (10,10) should be eliminated by median filter + quantization.
        assert_ne!(decoded.get_pixel(10, 10).0, [255, 255, 255, 255]);
    }

    #[test]
    fn validates_options_hex_and_uuid_download_isolation() {
        assert_eq!(parse_hex_rgb("#9a3412").expect("hex"), [154, 52, 18]);
        assert!(parse_hex_rgb("not-a-color").is_err());

        let bad_opts = PreprocessOptions {
            quantize_colors: Some(1),
            ..PreprocessOptions::default()
        };
        assert!(matches!(bad_opts.validate(), Err(AppError::Validation(_))));

        let dir = tempdir().expect("tempdir");
        let (id, name) = save_preprocess_output(dir.path(), "../jersey.jpg", b"png-bytes")
            .expect("save preprocess");
        assert!(name.ends_with("_clean.png"));
        let (resolved_path, resolved_name) =
            resolve_preprocess_download(dir.path(), &id).expect("resolve");
        assert_eq!(resolved_name, name);
        assert!(resolved_path.exists());

        assert!(matches!(
            resolve_preprocess_download(dir.path(), "../etc/passwd"),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn palette_remap_merges_shadow_shades_into_target_color() {
        let mut img = RgbImage::new(40, 40);
        for y in 0..40 {
            for x in 0..40 {
                let rgb = if x < 15 {
                    Rgb([200, 30, 30]) // main red #c81e1e
                } else if x < 30 {
                    Rgb([125, 47, 48]) // shadow red #7d2f30
                } else {
                    Rgb([20, 20, 20]) // black #141414
                };
                img.put_pixel(x, y, rgb);
            }
        }
        let png = encode_rgb_png(&img);
        let rules = parse_palette_remap_json(r##"{"#7d2f30": "#c81e1e"}"##).expect("parse remap");
        assert_eq!(rules.len(), 1);

        let out = preprocess_image_bytes(
            &png,
            PreprocessOptions {
                crop: None,
                knockout_mode: KnockoutMode::None,
                knockout_rgb: None,
                fade_ink_rgb: None,
                knockout_tolerance: 18,
                knockout_edge_only: true,
                smooth_radius: 0,
                quantize_colors: None,
                palette_remap: rules,
            },
        )
        .expect("remap preprocess");

        assert_eq!(out.remapped_pixels, 15 * 40);
        assert_eq!(out.palette.len(), 2);
        assert_eq!(out.palette[0].hex, "#c81e1e");
        assert_eq!(out.palette[1].hex, "#141414");
    }

    #[test]
    fn soft_alpha_extracts_smooth_black_to_red_fade_without_halo() {
        // Horizontal linear gradient from solid black ink (#121212) on the left to flat jersey red (#c81e1e) on the right.
        let mut img = RgbImage::new(64, 16);
        let ink = [18_u8, 18, 18];
        let base = [200_u8, 30, 30];
        for y in 0..16 {
            for x in 0..64 {
                let t = 1.0 - (f64::from(x) / 63.0);
                let r = (f64::from(ink[0]) * t + f64::from(base[0]) * (1.0 - t)).round() as u8;
                let g = (f64::from(ink[1]) * t + f64::from(base[1]) * (1.0 - t)).round() as u8;
                let b = (f64::from(ink[2]) * t + f64::from(base[2]) * (1.0 - t)).round() as u8;
                img.put_pixel(x, y, Rgb([r, g, b]));
            }
        }
        let png = encode_rgb_png(&img);
        let out = preprocess_image_bytes(
            &png,
            PreprocessOptions {
                crop: None,
                knockout_mode: KnockoutMode::SoftAlpha,
                knockout_rgb: Some(base),
                fade_ink_rgb: Some(ink),
                knockout_tolerance: 10,
                knockout_edge_only: false,
                smooth_radius: 0,
                quantize_colors: Some(6),
                palette_remap: Vec::new(),
            },
        )
        .expect("soft alpha fade");

        assert!(out.soft_alpha_pixels > 400);
        assert!(out.removed_bg_pixels > 0);
        assert_eq!(out.detected_bg_hex.as_deref(), Some("#c81e1e"));
        assert_eq!(out.fade_ink_hex.as_deref(), Some("#121212"));

        let decoded = image::load_from_memory(&out.png_bytes)
            .expect("decode soft alpha")
            .to_rgba8();
        let left_px = decoded.get_pixel(0, 8).0;
        let mid_px = decoded.get_pixel(31, 8).0;
        let right_px = decoded.get_pixel(63, 8).0;

        assert_eq!(left_px, [18, 18, 18, 255]);
        assert_eq!([mid_px[0], mid_px[1], mid_px[2]], [18, 18, 18]);
        assert!(mid_px[3] > 80 && mid_px[3] < 190);
        assert_eq!(right_px[3], 0);
    }

    #[test]
    fn soft_alpha_general_unmix_works_without_locked_ink_color() {
        let mut img = RgbImage::new(32, 8);
        let base = [200_u8, 30, 30];
        for y in 0..8 {
            for x in 0..32 {
                let t = 1.0 - (f64::from(x) / 31.0);
                // Blend black into red
                let r = (f64::from(base[0]) * (1.0 - t)).round() as u8;
                let g = (f64::from(base[1]) * (1.0 - t)).round() as u8;
                let b = (f64::from(base[2]) * (1.0 - t)).round() as u8;
                img.put_pixel(x, y, Rgb([r, g, b]));
            }
        }
        let png = encode_rgb_png(&img);
        let out = preprocess_image_bytes(
            &png,
            PreprocessOptions {
                crop: None,
                knockout_mode: KnockoutMode::SoftAlpha,
                knockout_rgb: Some(base),
                fade_ink_rgb: None,
                knockout_tolerance: 5,
                knockout_edge_only: false,
                smooth_radius: 0,
                quantize_colors: None,
                palette_remap: Vec::new(),
            },
        )
        .expect("general soft alpha");

        assert!(out.soft_alpha_pixels > 100);
        let decoded = image::load_from_memory(&out.png_bytes)
            .expect("decode general")
            .to_rgba8();
        assert_eq!(decoded.get_pixel(0, 4).0[3], 255);
        assert!(decoded.get_pixel(15, 4).0[3] > 80 && decoded.get_pixel(15, 4).0[3] < 190);
        assert_eq!(decoded.get_pixel(31, 4).0[3], 0);
    }
}
