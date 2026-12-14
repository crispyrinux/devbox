use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, ObjectId, Stream};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::AppError;
use crate::tools::docs::pdf_to_docx::sanitize_doc_stem;

pub const MAX_PDF_UTILS_UPLOAD_BYTES: usize = 50 * 1024 * 1024;
pub const MAX_MERGE_FILES: usize = 20;
pub const MAX_WATERMARK_CHARS: usize = 80;
pub const PDF_UTILS_DIR_PREFIX: &str = "devbox_pdf_";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WatermarkPosition {
    #[default]
    Center,
    Top,
    Bottom,
}

impl WatermarkPosition {
    pub fn from_form_str(raw: &str) -> Result<Self, AppError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "" | "center" | "diagonal" => Ok(Self::Center),
            "top" => Ok(Self::Top),
            "bottom" => Ok(Self::Bottom),
            other => Err(AppError::Validation(format!(
                "unsupported watermark position '{other}'; expected center, top, or bottom"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PdfPageInfo {
    pub page: u32,
    pub width_pt: f32,
    pub height_pt: f32,
    pub rotation: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PdfInspectResponse {
    pub filename: String,
    pub version: String,
    pub file_bytes: usize,
    pub page_count: usize,
    pub title: Option<String>,
    pub author: Option<String>,
    pub creator: Option<String>,
    pub pages: Vec<PdfPageInfo>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OrganizePageSpec {
    pub page: u32,
    #[serde(default)]
    pub rotate: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PdfToolResponse {
    pub operation: String,
    pub id: String,
    pub input_bytes: usize,
    pub output_bytes: usize,
    pub saved_pct: Option<f32>,
    pub page_count: usize,
    pub download_filename: String,
    pub download_url: String,
    pub inline_preview_url: String,
}

pub fn parse_page_ranges(expr: &str, total_pages: u32) -> Result<Vec<u32>, AppError> {
    if total_pages == 0 {
        return Err(AppError::Validation(
            "PDF contains no pages to process.".to_string(),
        ));
    }

    let trimmed = expr.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(
            "Page range cannot be empty (example: 1-3, 5).".to_string(),
        ));
    }

    let mut selected = BTreeSet::new();
    for raw_part in trimmed.split(',') {
        let part = raw_part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((start_s, end_s)) = part.split_once('-') {
            let start: u32 = start_s.trim().parse().map_err(|_| {
                AppError::Validation(format!("Invalid page range start '{start_s}'."))
            })?;
            let end: u32 = end_s
                .trim()
                .parse()
                .map_err(|_| AppError::Validation(format!("Invalid page range end '{end_s}'.")))?;
            if start == 0 || end == 0 || start > end || end > total_pages {
                return Err(AppError::Validation(format!(
                    "Page range '{part}' is out of bounds (valid pages: 1..={total_pages})."
                )));
            }
            for p in start..=end {
                selected.insert(p);
            }
        } else {
            let page: u32 = part
                .parse()
                .map_err(|_| AppError::Validation(format!("Invalid page number '{part}'.")))?;
            if page == 0 || page > total_pages {
                return Err(AppError::Validation(format!(
                    "Page {page} is out of bounds (valid pages: 1..={total_pages})."
                )));
            }
            selected.insert(page);
        }
    }

    if selected.is_empty() {
        return Err(AppError::Validation(
            "Specify at least one valid page number.".to_string(),
        ));
    }

    Ok(selected.into_iter().collect())
}

pub fn validate_rotation_angle(raw: i64) -> Result<i64, AppError> {
    match raw {
        90 | 180 | 270 => Ok(raw),
        other => Err(AppError::Validation(format!(
            "Unsupported rotation angle {other}; allowed angles are 90, 180, or 270."
        ))),
    }
}

pub fn sanitize_watermark_text(raw: &str) -> Result<String, AppError> {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii() && !c.is_ascii_control())
        .collect::<String>()
        .trim()
        .to_string();

    if cleaned.is_empty() {
        return Err(AppError::Validation(
            "Watermark text must contain at least one printable ASCII character.".to_string(),
        ));
    }
    if cleaned.len() > MAX_WATERMARK_CHARS {
        return Err(AppError::Validation(format!(
            "Watermark text exceeds {MAX_WATERMARK_CHARS} character limit."
        )));
    }
    Ok(cleaned)
}

fn read_info_string(doc: &Document, key: &[u8]) -> Option<String> {
    let info_obj = doc.trailer.get(b"Info").ok()?;
    let info_dict = match info_obj {
        Object::Reference(id) => doc.get_dictionary(*id).ok()?,
        Object::Dictionary(d) => d,
        _ => return None,
    };
    let val = info_dict.get(key).ok()?;
    match val {
        Object::String(bytes, _) => {
            let text = String::from_utf8_lossy(bytes).trim().to_string();
            if text.is_empty() {
                None
            } else {
                Some(text)
            }
        }
        _ => None,
    }
}

fn number_to_f32(obj: &Object) -> Option<f32> {
    match obj {
        Object::Integer(i) => Some(*i as f32),
        Object::Real(r) => Some(*r),
        _ => None,
    }
}

fn page_dimensions_and_rotation(doc: &Document, page_id: ObjectId) -> (f32, f32, i64) {
    let Ok(dict) = doc.get_dictionary(page_id) else {
        return (612.0, 792.0, 0);
    };

    let rotation = dict
        .get(b"Rotate")
        .ok()
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0);

    let media_box = dict
        .get(b"MediaBox")
        .ok()
        .and_then(|o| match o {
            Object::Reference(id) => doc.get_object(*id).ok(),
            other => Some(other),
        })
        .and_then(|o| o.as_array().ok());

    if let Some(arr) = media_box {
        if arr.len() == 4 {
            let x0 = number_to_f32(&arr[0]).unwrap_or(0.0);
            let y0 = number_to_f32(&arr[1]).unwrap_or(0.0);
            let x1 = number_to_f32(&arr[2]).unwrap_or(612.0);
            let y1 = number_to_f32(&arr[3]).unwrap_or(792.0);
            return ((x1 - x0).abs(), (y1 - y0).abs(), rotation);
        }
    }

    (612.0, 792.0, rotation)
}

pub fn inspect_pdf(filename: &str, bytes: &[u8]) -> Result<PdfInspectResponse, AppError> {
    let doc = Document::load_mem(bytes)
        .map_err(|err| AppError::Validation(format!("Failed to parse PDF: {err}")))?;

    let pages_map = doc.get_pages();
    let mut pages = Vec::with_capacity(pages_map.len());
    for (page_num, page_id) in pages_map {
        let (width_pt, height_pt, rotation) = page_dimensions_and_rotation(&doc, page_id);
        pages.push(PdfPageInfo {
            page: page_num,
            width_pt: (width_pt * 10.0).round() / 10.0,
            height_pt: (height_pt * 10.0).round() / 10.0,
            rotation,
        });
    }

    Ok(PdfInspectResponse {
        filename: filename.to_string(),
        version: doc.version.clone(),
        file_bytes: bytes.len(),
        page_count: pages.len(),
        title: read_info_string(&doc, b"Title"),
        author: read_info_string(&doc, b"Author"),
        creator: read_info_string(&doc, b"Creator"),
        pages,
    })
}

pub fn merge_pdfs(pdf_list: &[Vec<u8>]) -> Result<(Vec<u8>, usize), AppError> {
    if pdf_list.len() < 2 {
        return Err(AppError::Validation(
            "Upload at least 2 PDF files to merge.".to_string(),
        ));
    }

    let mut max_id: u32 = 1;
    let mut ordered_pages: Vec<(ObjectId, Object)> = Vec::new();
    let mut all_objects: BTreeMap<ObjectId, Object> = BTreeMap::new();

    for (idx, bytes) in pdf_list.iter().enumerate() {
        let mut doc = Document::load_mem(bytes).map_err(|err| {
            AppError::Validation(format!("Failed to parse PDF #{}: {err}", idx + 1))
        })?;
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;

        for (_page_num, page_id) in doc.get_pages() {
            if let Ok(obj) = doc.get_object(page_id) {
                ordered_pages.push((page_id, obj.to_owned()));
            }
        }
        all_objects.extend(doc.objects);
    }

    if ordered_pages.is_empty() {
        return Err(AppError::Validation(
            "Uploaded PDFs contain no mergeable pages.".to_string(),
        ));
    }

    let mut merged = Document::with_version("1.5");
    let pages_id = (max_id, 0);
    max_id += 1;
    let catalog_id = (max_id, 0);

    for (obj_id, obj) in all_objects {
        let skip = matches!(
            obj.type_name().ok(),
            Some("Catalog" | "Pages" | "Page" | "Outlines" | "Outline")
        );
        if !skip {
            merged.objects.insert(obj_id, obj);
        }
    }

    let mut kids: Vec<Object> = Vec::with_capacity(ordered_pages.len());
    for (page_id, mut page_obj) in ordered_pages {
        if let Ok(dict) = page_obj.as_dict_mut() {
            dict.set("Parent", pages_id);
        }
        merged.objects.insert(page_id, page_obj);
        kids.push(Object::Reference(page_id));
    }

    let page_count = kids.len();
    merged.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => page_count as i64,
        }),
    );
    merged.objects.insert(
        catalog_id,
        Object::Dictionary(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        }),
    );
    merged.trailer.set("Root", catalog_id);
    merged.max_id = catalog_id.0;
    merged.renumber_objects();

    let mut out = Vec::new();
    merged
        .save_to(&mut out)
        .map_err(|err| AppError::Internal(format!("Failed writing merged PDF: {err}")))?;
    Ok((out, page_count))
}

pub fn split_pdf(bytes: &[u8], range_expr: &str) -> Result<(Vec<u8>, usize), AppError> {
    let mut doc = Document::load_mem(bytes)
        .map_err(|err| AppError::Validation(format!("Failed to parse PDF: {err}")))?;

    let pages_map = doc.get_pages();
    let total_pages = pages_map.len() as u32;
    let keep_list = parse_page_ranges(range_expr, total_pages)?;
    let keep_set: BTreeSet<u32> = keep_list.iter().copied().collect();

    let to_delete: Vec<u32> = pages_map
        .keys()
        .copied()
        .filter(|p| !keep_set.contains(p))
        .collect();

    if !to_delete.is_empty() {
        doc.delete_pages(&to_delete);
    }
    doc.prune_objects();
    doc.renumber_objects();

    let final_count = doc.get_pages().len();
    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|err| AppError::Internal(format!("Failed saving split PDF: {err}")))?;
    Ok((out, final_count))
}

pub fn rotate_pdf(
    bytes: &[u8],
    angle: i64,
    pages_expr: Option<&str>,
) -> Result<(Vec<u8>, usize), AppError> {
    let delta = validate_rotation_angle(angle)?;
    let mut doc = Document::load_mem(bytes)
        .map_err(|err| AppError::Validation(format!("Failed to parse PDF: {err}")))?;

    let pages_map = doc.get_pages();
    let total_pages = pages_map.len() as u32;
    if total_pages == 0 {
        return Err(AppError::Validation(
            "PDF contains no pages to rotate.".to_string(),
        ));
    }

    let targets: BTreeSet<u32> = match pages_expr.map(str::trim).filter(|s| !s.is_empty()) {
        Some(expr) => parse_page_ranges(expr, total_pages)?.into_iter().collect(),
        None => pages_map.keys().copied().collect(),
    };

    for (page_num, page_id) in pages_map {
        if !targets.contains(&page_num) {
            continue;
        }
        if let Ok(dict) = doc.get_dictionary_mut(page_id) {
            let current = dict
                .get(b"Rotate")
                .ok()
                .and_then(|o| o.as_i64().ok())
                .unwrap_or(0);
            let next = (current + delta).rem_euclid(360);
            dict.set("Rotate", next);
        }
    }

    let final_count = doc.get_pages().len();
    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|err| AppError::Internal(format!("Failed saving rotated PDF: {err}")))?;
    Ok((out, final_count))
}

pub fn organize_pdf(bytes: &[u8], plan: &[OrganizePageSpec]) -> Result<(Vec<u8>, usize), AppError> {
    if plan.is_empty() {
        return Err(AppError::Validation(
            "Keep at least one page in the organized PDF.".to_string(),
        ));
    }
    if plan.len() > 2000 {
        return Err(AppError::Validation(
            "Organized PDF exceeds maximum of 2000 pages.".to_string(),
        ));
    }

    let doc = Document::load_mem(bytes)
        .map_err(|err| AppError::Validation(format!("Failed to parse PDF: {err}")))?;

    let pages_map = doc.get_pages();
    let total_pages = pages_map.len() as u32;
    if total_pages == 0 {
        return Err(AppError::Validation(
            "PDF contains no pages to organize.".to_string(),
        ));
    }

    // Validate all requested pages and rotation deltas upfront
    let mut resolved_specs: Vec<(ObjectId, i64)> = Vec::with_capacity(plan.len());
    for item in plan {
        if item.page == 0 || item.page > total_pages {
            return Err(AppError::Validation(format!(
                "Requested page {} is out of bounds (valid pages: 1..={total_pages}).",
                item.page
            )));
        }
        let delta = match item.rotate.rem_euclid(360) {
            0 => 0,
            90 => 90,
            180 => 180,
            270 => 270,
            _ => {
                return Err(AppError::Validation(format!(
                    "Invalid page rotation {} (expected multiple of 90).",
                    item.rotate
                )));
            }
        };
        let page_id = *pages_map.get(&item.page).ok_or_else(|| {
            AppError::Validation(format!("Page {} was not found in PDF.", item.page))
        })?;
        resolved_specs.push((page_id, delta));
    }

    let mut max_id = doc.max_id.saturating_add(1);
    let pages_id = (max_id, 0);
    max_id = max_id.saturating_add(1);
    let catalog_id = (max_id, 0);
    max_id = max_id.saturating_add(1);

    let mut organized = Document::with_version(doc.version.clone());

    for (&obj_id, obj) in &doc.objects {
        let skip = matches!(
            obj.type_name().ok(),
            Some("Catalog" | "Pages" | "Page" | "Outlines" | "Outline")
        );
        if !skip {
            organized.objects.insert(obj_id, obj.clone());
        }
    }

    // Build ordered (and optionally duplicated/rotated) Page dictionaries
    let mut kids: Vec<Object> = Vec::with_capacity(resolved_specs.len());
    for (src_page_id, delta) in resolved_specs {
        let mut page_obj = doc
            .get_object(src_page_id)
            .map_err(|err| AppError::Validation(format!("Missing PDF page object: {err}")))?
            .to_owned();

        let new_page_id = (max_id, 0);
        max_id = max_id.saturating_add(1);

        if let Ok(dict) = page_obj.as_dict_mut() {
            dict.set("Parent", pages_id);
            if delta != 0 {
                let current = dict
                    .get(b"Rotate")
                    .ok()
                    .and_then(|o| o.as_i64().ok())
                    .unwrap_or(0);
                dict.set("Rotate", (current + delta).rem_euclid(360));
            }
        }
        organized.objects.insert(new_page_id, page_obj);
        kids.push(Object::Reference(new_page_id));
    }

    let final_count = kids.len();
    organized.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => final_count as i64,
        }),
    );
    organized.objects.insert(
        catalog_id,
        Object::Dictionary(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        }),
    );
    organized.trailer.set("Root", catalog_id);
    organized.max_id = max_id;
    organized.prune_objects();
    organized.renumber_objects();

    let mut out = Vec::new();
    organized
        .save_to(&mut out)
        .map_err(|err| AppError::Internal(format!("Failed saving organized PDF: {err}")))?;
    Ok((out, final_count))
}

pub fn watermark_pdf(
    bytes: &[u8],
    raw_text: &str,
    font_size: u16,
    position: WatermarkPosition,
    pages_expr: Option<&str>,
) -> Result<(Vec<u8>, usize), AppError> {
    let text = sanitize_watermark_text(raw_text)?;
    let clamped_size = font_size.clamp(14, 96);

    let mut doc = Document::load_mem(bytes)
        .map_err(|err| AppError::Validation(format!("Failed to parse PDF: {err}")))?;

    let pages_map = doc.get_pages();
    let total_pages = pages_map.len() as u32;
    if total_pages == 0 {
        return Err(AppError::Validation(
            "PDF contains no pages to watermark.".to_string(),
        ));
    }

    let targets: BTreeSet<u32> = match pages_expr.map(str::trim).filter(|s| !s.is_empty()) {
        Some(expr) => parse_page_ranges(expr, total_pages)?.into_iter().collect(),
        None => pages_map.keys().copied().collect(),
    };

    let wm_font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica-Bold",
    });

    for (page_num, page_id) in pages_map {
        if !targets.contains(&page_num) {
            continue;
        }

        let (width_pt, height_pt, _) = page_dimensions_and_rotation(&doc, page_id);
        attach_watermark_font(&mut doc, page_id, wm_font_id)?;

        let ops = build_watermark_ops(&text, clamped_size, width_pt, height_pt, position);
        let encoded = Content { operations: ops }.encode().map_err(|err| {
            AppError::Internal(format!("Failed encoding watermark stream: {err}"))
        })?;
        let wm_stream_id = doc.add_object(Stream::new(dictionary! {}, encoded));

        append_content_stream(&mut doc, page_id, wm_stream_id)?;
    }

    let final_count = doc.get_pages().len();
    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|err| AppError::Internal(format!("Failed saving watermarked PDF: {err}")))?;
    Ok((out, final_count))
}

fn attach_watermark_font(
    doc: &mut Document,
    page_id: ObjectId,
    font_id: ObjectId,
) -> Result<(), AppError> {
    let existing_res = doc
        .get_dictionary(page_id)
        .ok()
        .and_then(|d| d.get(b"Resources").ok().cloned());

    match existing_res {
        Some(Object::Reference(res_id)) => {
            let font_ref = doc
                .get_dictionary(res_id)
                .ok()
                .and_then(|d| d.get(b"Font").ok().cloned());
            match font_ref {
                Some(Object::Reference(font_dict_id)) => {
                    if let Ok(fd) = doc.get_dictionary_mut(font_dict_id) {
                        fd.set("DevBoxWM", font_id);
                    }
                }
                Some(Object::Dictionary(mut fd)) => {
                    fd.set("DevBoxWM", font_id);
                    if let Ok(res_dict) = doc.get_dictionary_mut(res_id) {
                        res_dict.set("Font", fd);
                    }
                }
                _ => {
                    if let Ok(res_dict) = doc.get_dictionary_mut(res_id) {
                        res_dict.set("Font", dictionary! { "DevBoxWM" => font_id });
                    }
                }
            }
        }
        Some(Object::Dictionary(mut res_dict)) => {
            let font_entry = res_dict.get(b"Font").ok().cloned();
            match font_entry {
                Some(Object::Reference(font_dict_id)) => {
                    if let Ok(fd) = doc.get_dictionary_mut(font_dict_id) {
                        fd.set("DevBoxWM", font_id);
                    }
                }
                Some(Object::Dictionary(mut fd)) => {
                    fd.set("DevBoxWM", font_id);
                    res_dict.set("Font", fd);
                }
                _ => {
                    res_dict.set("Font", dictionary! { "DevBoxWM" => font_id });
                }
            }
            if let Ok(page_dict) = doc.get_dictionary_mut(page_id) {
                page_dict.set("Resources", res_dict);
            }
        }
        _ => {
            if let Ok(page_dict) = doc.get_dictionary_mut(page_id) {
                page_dict.set(
                    "Resources",
                    dictionary! {
                        "Font" => dictionary! { "DevBoxWM" => font_id },
                    },
                );
            }
        }
    }

    Ok(())
}

fn append_content_stream(
    doc: &mut Document,
    page_id: ObjectId,
    stream_id: ObjectId,
) -> Result<(), AppError> {
    let page_dict = doc
        .get_dictionary_mut(page_id)
        .map_err(|err| AppError::Internal(format!("Invalid PDF page dictionary: {err}")))?;

    match page_dict.get(b"Contents").ok().cloned() {
        Some(Object::Reference(existing_id)) => {
            page_dict.set(
                "Contents",
                Object::Array(vec![
                    Object::Reference(existing_id),
                    Object::Reference(stream_id),
                ]),
            );
        }
        Some(Object::Array(mut arr)) => {
            arr.push(Object::Reference(stream_id));
            page_dict.set("Contents", Object::Array(arr));
        }
        _ => {
            page_dict.set("Contents", Object::Reference(stream_id));
        }
    }
    Ok(())
}

fn build_watermark_ops(
    text: &str,
    font_size: u16,
    width_pt: f32,
    height_pt: f32,
    position: WatermarkPosition,
) -> Vec<Operation> {
    let approx_text_w = (text.len() as f32) * (font_size as f32) * 0.52;
    let mut ops = vec![
        Operation::new("q", vec![]),
        Operation::new(
            "rg",
            vec![0.72_f32.into(), 0.72_f32.into(), 0.72_f32.into()],
        ),
        Operation::new("BT", vec![]),
        Operation::new("Tf", vec!["DevBoxWM".into(), (font_size as i64).into()]),
    ];

    match position {
        WatermarkPosition::Center => {
            // 35-degree diagonal matrix centered on page
            let angle = 35.0_f32.to_radians();
            let cos_a = angle.cos();
            let sin_a = angle.sin();
            let tx = ((width_pt - approx_text_w * cos_a) * 0.5).max(36.0);
            let ty = ((height_pt - approx_text_w * sin_a) * 0.5).max(72.0);
            ops.push(Operation::new(
                "Tm",
                vec![
                    cos_a.into(),
                    sin_a.into(),
                    (-sin_a).into(),
                    cos_a.into(),
                    tx.into(),
                    ty.into(),
                ],
            ));
        }
        WatermarkPosition::Top => {
            let tx = ((width_pt - approx_text_w) * 0.5).max(36.0);
            let ty = (height_pt - (font_size as f32) - 36.0).max(36.0);
            ops.push(Operation::new("Td", vec![tx.into(), ty.into()]));
        }
        WatermarkPosition::Bottom => {
            let tx = ((width_pt - approx_text_w) * 0.5).max(36.0);
            let ty = 36.0_f32;
            ops.push(Operation::new("Td", vec![tx.into(), ty.into()]));
        }
    }

    ops.push(Operation::new("Tj", vec![Object::string_literal(text)]));
    ops.push(Operation::new("ET", vec![]));
    ops.push(Operation::new("Q", vec![]));
    ops
}

pub fn compress_pdf(bytes: &[u8]) -> Result<(Vec<u8>, usize), AppError> {
    let mut doc = Document::load_mem(bytes)
        .map_err(|err| AppError::Validation(format!("Failed to parse PDF: {err}")))?;

    doc.prune_objects();
    doc.delete_zero_length_streams();
    doc.compress();
    doc.renumber_objects();

    let final_count = doc.get_pages().len();
    let mut out = Vec::new();
    doc.save_to(&mut out)
        .map_err(|err| AppError::Internal(format!("Failed saving compressed PDF: {err}")))?;
    Ok((out, final_count))
}

pub fn save_pdf_output(
    temp_dir: &Path,
    stem_hint: &str,
    suffix: &str,
    pdf_bytes: &[u8],
) -> Result<(String, String), AppError> {
    let id = Uuid::new_v4().to_string();
    let scoped_dir = temp_dir.join(format!("{PDF_UTILS_DIR_PREFIX}{id}"));
    std::fs::create_dir_all(&scoped_dir)?;

    let stem = sanitize_doc_stem(stem_hint, "document");
    let filename = format!("{stem}-{suffix}.pdf");
    let path = scoped_dir.join(&filename);
    std::fs::write(&path, pdf_bytes)?;
    Ok((id, filename))
}

pub fn resolve_pdf_download(temp_dir: &Path, id: &str) -> Result<(PathBuf, String), AppError> {
    let parsed_id = Uuid::parse_str(id.trim()).map_err(|_| {
        AppError::Validation("Invalid PDF download id (expected UUID).".to_string())
    })?;

    let scoped_dir = temp_dir.join(format!("{PDF_UTILS_DIR_PREFIX}{parsed_id}"));
    if !scoped_dir.is_dir() {
        return Err(AppError::NotFound(
            "PDF output not found or expired.".to_string(),
        ));
    }

    let canonical_root = std::fs::canonicalize(temp_dir)?;
    let mut found: Option<(PathBuf, String)> = None;
    for entry_res in std::fs::read_dir(&scoped_dir)? {
        let entry = entry_res?;
        let path = entry.path();
        if path.is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            found = Some((path, name));
            break;
        }
    }

    let (path, filename) =
        found.ok_or_else(|| AppError::NotFound("PDF output file unavailable.".to_string()))?;
    let canonical_file = std::fs::canonicalize(&path)?;
    if !canonical_file.starts_with(&canonical_root) {
        return Err(AppError::Validation(
            "Output path escaped temporary workspace.".to_string(),
        ));
    }
    Ok((canonical_file, filename))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pdf_with_pages(page_texts: &[&str]) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });

        let mut kids = Vec::new();
        for text in page_texts {
            let content = Content {
                operations: vec![
                    Operation::new("BT", vec![]),
                    Operation::new("Tf", vec!["F1".into(), 12.into()]),
                    Operation::new("Td", vec![72.into(), 720.into()]),
                    Operation::new("Tj", vec![Object::string_literal(*text)]),
                    Operation::new("ET", vec![]),
                ],
            };
            let content_id = doc.add_object(Stream::new(
                dictionary! {},
                content.encode().expect("encode"),
            ));
            let page_id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
                "Contents" => content_id,
                "Resources" => resources_id,
            });
            kids.push(page_id.into());
        }

        let pages = dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => page_texts.len() as i64,
        };
        doc.objects.insert(pages_id, Object::Dictionary(pages));
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);

        let mut out = Vec::new();
        doc.save_to(&mut out).expect("save pdf");
        out
    }

    #[test]
    fn parse_page_ranges_validates_syntax_and_bounds() {
        assert_eq!(
            parse_page_ranges("1-3, 5", 6).expect("ok"),
            vec![1, 2, 3, 5]
        );
        assert!(matches!(
            parse_page_ranges("0-2", 5),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            parse_page_ranges("4-2", 5),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            parse_page_ranges("1, 9", 5),
            Err(AppError::Validation(_))
        ));
    }

    #[test]
    fn merge_split_rotate_watermark_and_compress_round_trip_cleanly() {
        let pdf_a = make_pdf_with_pages(&["Alpha Page One", "Alpha Page Two"]);
        let pdf_b = make_pdf_with_pages(&["Beta Page Three", "Beta Page Four"]);

        // Merge
        let (merged_bytes, merged_pages) = merge_pdfs(&[pdf_a, pdf_b]).expect("merge");
        assert_eq!(merged_pages, 4);
        let inspected = inspect_pdf("merged.pdf", &merged_bytes).expect("inspect merged");
        assert_eq!(inspected.page_count, 4);

        // Split pages 1, 3-4
        let (split_bytes, split_pages) = split_pdf(&merged_bytes, "1, 3-4").expect("split");
        assert_eq!(split_pages, 3);
        let split_doc = Document::load_mem(&split_bytes).expect("load split");
        let p1 = split_doc.extract_text(&[1]).unwrap_or_default();
        let p2 = split_doc.extract_text(&[2]).unwrap_or_default();
        assert!(p1.contains("Alpha Page One"));
        assert!(p2.contains("Beta Page Three"));

        // Rotate page 2 by 90 degrees
        let (rot_bytes, rot_pages) = rotate_pdf(&split_bytes, 90, Some("2")).expect("rotate");
        assert_eq!(rot_pages, 3);
        let rot_info = inspect_pdf("rot.pdf", &rot_bytes).expect("inspect rot");
        assert_eq!(rot_info.pages[0].rotation, 0);
        assert_eq!(rot_info.pages[1].rotation, 90);

        // Watermark
        let (wm_bytes, wm_pages) = watermark_pdf(
            &rot_bytes,
            "CONFIDENTIAL",
            36,
            WatermarkPosition::Center,
            None,
        )
        .expect("watermark");
        assert_eq!(wm_pages, 3);
        let wm_doc = Document::load_mem(&wm_bytes).expect("load wm");
        assert!(wm_doc
            .extract_text(&[1])
            .unwrap_or_default()
            .contains("CONFIDENTIAL"));

        // Compress
        let (comp_bytes, comp_pages) = compress_pdf(&wm_bytes).expect("compress");
        assert_eq!(comp_pages, 3);
        assert!(comp_bytes.starts_with(b"%PDF-"));

        // Organize: reorder [3, 1, 1] with independent per-page rotation
        let plan = vec![
            OrganizePageSpec {
                page: 3,
                rotate: 90,
            },
            OrganizePageSpec { page: 1, rotate: 0 },
            OrganizePageSpec {
                page: 1,
                rotate: 180,
            },
        ];
        let (org_bytes, org_pages) = organize_pdf(&split_bytes, &plan).expect("organize");
        assert_eq!(org_pages, 3);
        let org_info = inspect_pdf("org.pdf", &org_bytes).expect("inspect org");
        assert_eq!(org_info.pages[0].rotation, 90);
        assert_eq!(org_info.pages[1].rotation, 0);
        assert_eq!(org_info.pages[2].rotation, 180);
    }
}
