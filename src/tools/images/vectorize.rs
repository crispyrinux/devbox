use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use image::imageops::FilterType;
use image::GenericImageView;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vtracer::{ColorImage, ColorMode, Config, Hierarchical, Preset};

use crate::error::AppError;
use crate::tools::docs::pdf_to_docx::sanitize_doc_stem;

pub const SVG_DIR_PREFIX: &str = "devbox_svg_";
pub const MIN_TRACE_DIM: u32 = 256;
pub const MAX_TRACE_DIM: u32 = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VectorizePreset {
    #[default]
    Logo,
    Poster,
    Binary,
    Photo,
}

impl VectorizePreset {
    pub fn from_form_str(raw: &str) -> Result<Self, AppError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "logo" => Ok(Self::Logo),
            "poster" => Ok(Self::Poster),
            "binary" | "bw" => Ok(Self::Binary),
            "photo" => Ok(Self::Photo),
            other => Err(AppError::Validation(format!(
                "unsupported vectorize preset '{other}'; expected logo, poster, binary, or photo"
            ))),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Logo => "logo",
            Self::Poster => "poster",
            Self::Binary => "binary",
            Self::Photo => "photo",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct VectorizeOptions {
    pub preset: VectorizePreset,
    pub color_precision: Option<i32>,
    pub filter_speckle: Option<usize>,
    pub corner_threshold: Option<i32>,
    pub layer_difference: Option<i32>,
    pub max_trace_dim: u32,
    pub group_by_color: bool,
}

impl Default for VectorizeOptions {
    fn default() -> Self {
        Self {
            preset: VectorizePreset::Logo,
            color_precision: None,
            filter_speckle: None,
            corner_threshold: None,
            layer_difference: None,
            max_trace_dim: 1024,
            group_by_color: true,
        }
    }
}

impl VectorizeOptions {
    pub fn validate(&self) -> Result<(), AppError> {
        if !(MIN_TRACE_DIM..=MAX_TRACE_DIM).contains(&self.max_trace_dim) {
            return Err(AppError::Validation(format!(
                "max_trace_dim must be between {MIN_TRACE_DIM} and {MAX_TRACE_DIM}"
            )));
        }
        if let Some(cp) = self.color_precision {
            if !(1..=8).contains(&cp) {
                return Err(AppError::Validation(
                    "color_precision must be between 1 and 8".to_string(),
                ));
            }
        }
        if let Some(fs) = self.filter_speckle {
            if fs > 64 {
                return Err(AppError::Validation(
                    "filter_speckle must be between 0 and 64".to_string(),
                ));
            }
        }
        if let Some(ct) = self.corner_threshold {
            if !(0..=180).contains(&ct) {
                return Err(AppError::Validation(
                    "corner_threshold must be between 0 and 180".to_string(),
                ));
            }
        }
        if let Some(ld) = self.layer_difference {
            if !(1..=128).contains(&ld) {
                return Err(AppError::Validation(
                    "layer_difference must be between 1 and 128".to_string(),
                ));
            }
        }
        Ok(())
    }

    fn to_vtracer_config(self) -> Config {
        let mut cfg = match self.preset {
            VectorizePreset::Logo => Config {
                color_mode: ColorMode::Color,
                hierarchical: Hierarchical::Stacked,
                filter_speckle: 4,
                color_precision: 6,
                layer_difference: 20,
                corner_threshold: 60,
                ..Config::default()
            },
            VectorizePreset::Poster => Config::from_preset(Preset::Poster),
            VectorizePreset::Binary => Config::from_preset(Preset::Bw),
            VectorizePreset::Photo => Config::from_preset(Preset::Photo),
        };

        if let Some(cp) = self.color_precision {
            cfg.color_precision = cp;
        }
        if let Some(fs) = self.filter_speckle {
            cfg.filter_speckle = fs;
        }
        if let Some(ct) = self.corner_threshold {
            cfg.corner_threshold = ct;
        }
        if let Some(ld) = self.layer_difference {
            cfg.layer_difference = ld;
        }
        if self.group_by_color {
            // Non-overlapping Cutout geometry guarantees lossless visual order when paths are grouped by fill color.
            cfg.hierarchical = Hierarchical::Cutout;
        }
        cfg
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct VectorizeResponse {
    pub id: String,
    pub filename: String,
    pub preset: String,
    pub source_width: u32,
    pub source_height: u32,
    pub traced_width: u32,
    pub traced_height: u32,
    pub path_count: usize,
    pub grouped_by_color: bool,
    pub color_groups: usize,
    pub byte_size: usize,
    pub duration_ms: u64,
    pub svg: String,
    pub download_filename: String,
    pub download_url: String,
}

pub struct VectorizeOutput {
    pub source_width: u32,
    pub source_height: u32,
    pub traced_width: u32,
    pub traced_height: u32,
    pub path_count: usize,
    pub grouped_by_color: bool,
    pub color_groups: usize,
    pub duration_ms: u64,
    pub svg: String,
}

pub fn vectorize_image_bytes(
    bytes: &[u8],
    opts: VectorizeOptions,
) -> Result<VectorizeOutput, AppError> {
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

    let prepared = if source_width > opts.max_trace_dim || source_height > opts.max_trace_dim {
        decoded.resize(opts.max_trace_dim, opts.max_trace_dim, FilterType::Lanczos3)
    } else {
        decoded
    };

    let (traced_width, traced_height) = prepared.dimensions();
    let rgba = prepared.to_rgba8();
    let color_image = ColorImage {
        pixels: rgba.into_raw(),
        width: traced_width as usize,
        height: traced_height as usize,
    };

    let config = opts.to_vtracer_config();
    let svg_file = vtracer::convert(color_image, config)
        .map_err(|err| AppError::Internal(format!("vtracer conversion failed: {err}")))?;
    let raw_svg = svg_file.to_string();
    let (svg, color_groups) = if opts.group_by_color {
        group_svg_paths_by_fill_color(&raw_svg, traced_width, traced_height)
    } else {
        (ensure_svg_viewbox(&raw_svg, traced_width, traced_height), 0)
    };
    let path_count = svg.matches("<path").count();
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);

    Ok(VectorizeOutput {
        source_width,
        source_height,
        traced_width,
        traced_height,
        path_count,
        grouped_by_color: opts.group_by_color,
        color_groups,
        duration_ms,
        svg,
    })
}

fn ensure_svg_viewbox(svg: &str, width: u32, height: u32) -> String {
    let Some(svg_start) = svg.find("<svg") else {
        return svg.to_string();
    };
    let Some(rel_end) = svg[svg_start..].find('>') else {
        return svg.to_string();
    };
    let tag_end = svg_start + rel_end;
    let open_tag = &svg[svg_start..=tag_end];
    if open_tag.contains("viewBox=") {
        return svg.to_string();
    }
    let mut out = String::with_capacity(svg.len() + 32);
    out.push_str(&svg[..tag_end]);
    out.push_str(&format!(" viewBox=\"0 0 {width} {height}\""));
    out.push_str(&svg[tag_end..]);
    out
}

fn extract_fill_attr(tag: &str) -> String {
    let Some(pos) = tag.find("fill=\"") else {
        return "unfilled".to_string();
    };
    let rest = &tag[pos + 6..];
    let Some(end) = rest.find('"') else {
        return "unfilled".to_string();
    };
    let val = rest[..end].trim();
    if val.is_empty() {
        "unfilled".to_string()
    } else {
        val.to_ascii_uppercase()
    }
}

fn sanitize_color_group_id(fill: &str) -> String {
    let mut slug = String::with_capacity(fill.len() + 6);
    slug.push_str("color_");
    for ch in fill.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
        }
    }
    if slug == "color_" {
        slug.push_str("unknown");
    }
    slug
}

/// Group flat `<path .../>` tags emitted by vtracer into `<g id="color_RRGGBB">` layers
/// so CorelDRAW, Figma, and Illustrator import editable per-color layers immediately.
pub fn group_svg_paths_by_fill_color(raw_svg: &str, width: u32, height: u32) -> (String, usize) {
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<&str>> = HashMap::new();

    let mut cursor = 0_usize;
    while let Some(rel) = raw_svg[cursor..].find("<path") {
        let start = cursor + rel;
        let Some(end_rel) = raw_svg[start..].find("/>") else {
            break;
        };
        let end = start + end_rel + 2;
        let path_tag = &raw_svg[start..end];
        let fill = extract_fill_attr(path_tag);
        if !groups.contains_key(&fill) {
            order.push(fill.clone());
        }
        groups.entry(fill).or_default().push(path_tag);
        cursor = end;
    }

    if order.is_empty() {
        return (ensure_svg_viewbox(raw_svg, width, height), 0);
    }

    let mut out = String::with_capacity(raw_svg.len() + order.len() * 48);
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    out.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">\n"
    ));
    for fill in &order {
        let gid = sanitize_color_group_id(fill);
        out.push_str(&format!("  <g id=\"{gid}\" data-fill=\"{fill}\">\n"));
        if let Some(paths) = groups.get(fill) {
            for p in paths {
                out.push_str("    ");
                out.push_str(p);
                out.push('\n');
            }
        }
        out.push_str("  </g>\n");
    }
    out.push_str("</svg>\n");
    (out, order.len())
}

pub fn save_svg_output(
    temp_dir: &Path,
    original_filename: &str,
    svg: &str,
) -> Result<(String, String), AppError> {
    let id = Uuid::new_v4().to_string();
    let scoped = temp_dir.join(format!("{SVG_DIR_PREFIX}{id}"));
    std::fs::create_dir_all(&scoped)?;

    let stem = sanitize_doc_stem(original_filename, "vectorized");
    let download_filename = format!("{stem}.svg");
    std::fs::write(scoped.join(&download_filename), svg.as_bytes())?;
    Ok((id, download_filename))
}

pub fn resolve_svg_download(temp_dir: &Path, id: &str) -> Result<(PathBuf, String), AppError> {
    let parsed = Uuid::parse_str(id.trim()).map_err(|_| {
        AppError::Validation("Invalid SVG download ID (expected UUID).".to_string())
    })?;
    let scoped = temp_dir.join(format!("{SVG_DIR_PREFIX}{parsed}"));
    if !scoped.is_dir() {
        return Err(AppError::NotFound(format!(
            "Vectorized SVG '{parsed}' was not found or has expired."
        )));
    }

    for entry in std::fs::read_dir(&scoped)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("svg") {
            let name = entry.file_name().to_string_lossy().into_owned();
            return Ok((path, name));
        }
    }

    Err(AppError::NotFound(format!(
        "Vectorized SVG file for '{parsed}' is missing."
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, Rgb, RgbImage};
    use std::io::Cursor;

    fn build_two_color_logo_png() -> Vec<u8> {
        let mut img = RgbImage::from_pixel(64, 64, Rgb([250, 249, 245]));
        for y in 12..52 {
            for x in 12..52 {
                img.put_pixel(x, y, Rgb([194, 65, 12]));
            }
        }
        let mut out = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut out, ImageFormat::Png)
            .expect("encode png");
        out.into_inner()
    }

    #[test]
    fn vectorize_converts_logo_png_into_valid_svg_with_paths() {
        let png = build_two_color_logo_png();
        let res = vectorize_image_bytes(&png, VectorizeOptions::default()).expect("vectorize");
        assert_eq!(res.source_width, 64);
        assert_eq!(res.traced_width, 64);
        assert!(res.svg.contains("<svg"));
        assert!(res.svg.contains("viewBox=\"0 0 64 64\""));
        assert!(res.svg.contains("<g id=\"color_"));
        assert!(res.svg.contains("</svg>"));
        assert!(res.grouped_by_color);
        assert!(res.color_groups >= 1);
        assert!(res.path_count >= 1);

        let ungrouped = vectorize_image_bytes(
            &png,
            VectorizeOptions {
                group_by_color: false,
                ..VectorizeOptions::default()
            },
        )
        .expect("ungrouped vectorize");
        assert!(!ungrouped.grouped_by_color);
        assert_eq!(ungrouped.color_groups, 0);
        assert!(ungrouped.svg.contains("viewBox=\"0 0 64 64\""));

        let bad = vectorize_image_bytes(
            &png,
            VectorizeOptions {
                color_precision: Some(99),
                ..VectorizeOptions::default()
            },
        );
        assert!(matches!(bad, Err(AppError::Validation(_))));
    }
}
