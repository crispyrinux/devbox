use serde::Serialize;
use serde_json::Value;

use crate::error::AppError;

pub const MAX_GLB_UPLOAD_BYTES: usize = 50 * 1024 * 1024;
const GLB_MAGIC: &[u8; 4] = b"glTF";
const CHUNK_TYPE_JSON: u32 = 0x4E4F_534A; // "JSON"
const CHUNK_TYPE_BIN: u32 = 0x004E_4942; // "BIN\0"

#[derive(Debug, Clone, Serialize)]
pub struct GlbInspectResponse {
    pub filename: String,
    pub file_bytes: usize,
    pub gltf_version: u32,
    pub generator: Option<String>,
    pub scene_count: usize,
    pub node_count: usize,
    pub mesh_count: usize,
    pub primitive_count: usize,
    pub total_vertices: u64,
    pub total_triangles: u64,
    pub material_count: usize,
    pub material_names: Vec<String>,
    pub texture_count: usize,
    pub image_count: usize,
    pub embedded_image_bytes: u64,
    pub animation_count: usize,
    pub animation_names: Vec<String>,
    pub bin_chunk_bytes: usize,
    pub extensions_used: Vec<String>,
    pub extensions_required: Vec<String>,
    pub bounds_min: Option<[f64; 3]>,
    pub bounds_max: Option<[f64; 3]>,
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

pub fn inspect_glb_bytes(filename: &str, bytes: &[u8]) -> Result<GlbInspectResponse, AppError> {
    if bytes.len() < 20 {
        return Err(AppError::Validation(
            "File is too small to be a valid binary glTF (.glb) asset.".to_string(),
        ));
    }
    if &bytes[..4] != GLB_MAGIC {
        return Err(AppError::Validation(
            "Invalid GLB magic header (expected binary glTF 'glTF').".to_string(),
        ));
    }

    let version = read_u32_le(bytes, 4)
        .ok_or_else(|| AppError::Validation("Missing GLB version header.".to_string()))?;
    if version != 2 {
        return Err(AppError::Validation(format!(
            "Unsupported GLB version {version}; only glTF 2.0 is supported."
        )));
    }

    let declared_len = read_u32_le(bytes, 8).unwrap_or(0) as usize;
    if declared_len > bytes.len() || declared_len < 20 {
        return Err(AppError::Validation(
            "GLB header length is truncated or corrupt.".to_string(),
        ));
    }

    let mut offset = 12usize;
    let mut json_chunk: Option<&[u8]> = None;
    let mut bin_chunk_bytes = 0usize;

    while offset + 8 <= declared_len {
        let chunk_len = read_u32_le(bytes, offset).unwrap_or(0) as usize;
        let chunk_type = read_u32_le(bytes, offset + 4).unwrap_or(0);
        let data_start = offset + 8;
        let data_end = data_start.saturating_add(chunk_len);
        if data_end > declared_len {
            return Err(AppError::Validation(
                "GLB chunk length extends past end of file.".to_string(),
            ));
        }

        if chunk_type == CHUNK_TYPE_JSON && json_chunk.is_none() {
            json_chunk = Some(&bytes[data_start..data_end]);
        } else if chunk_type == CHUNK_TYPE_BIN {
            bin_chunk_bytes = bin_chunk_bytes.saturating_add(chunk_len);
        }

        offset = data_end;
    }

    let json_raw = json_chunk.ok_or_else(|| {
        AppError::Validation("GLB archive is missing required JSON metadata chunk.".to_string())
    })?;
    let root: Value = serde_json::from_slice(json_raw)
        .map_err(|err| AppError::Validation(format!("Invalid glTF JSON chunk: {err}")))?;

    let generator = root["asset"]["generator"].as_str().map(str::to_string);
    let scene_count = root["scenes"].as_array().map(Vec::len).unwrap_or(0);
    let node_count = root["nodes"].as_array().map(Vec::len).unwrap_or(0);
    let accessors = root["accessors"].as_array();
    let buffer_views = root["bufferViews"].as_array();

    let meshes = root["meshes"].as_array();
    let mesh_count = meshes.map(Vec::len).unwrap_or(0);
    let mut primitive_count = 0usize;
    let mut total_vertices = 0u64;
    let mut total_triangles = 0u64;
    let mut bounds_min: Option<[f64; 3]> = None;
    let mut bounds_max: Option<[f64; 3]> = None;

    if let Some(mesh_list) = meshes {
        for mesh in mesh_list {
            let Some(prims) = mesh["primitives"].as_array() else {
                continue;
            };
            primitive_count += prims.len();
            for prim in prims {
                let mut prim_verts = 0u64;
                if let Some(pos_idx) = prim["attributes"]["POSITION"].as_u64() {
                    if let Some(acc) = accessors.and_then(|a| a.get(pos_idx as usize)) {
                        prim_verts = acc["count"].as_u64().unwrap_or(0);
                        total_vertices = total_vertices.saturating_add(prim_verts);
                        update_bounds(&mut bounds_min, &mut bounds_max, acc);
                    }
                }

                let mode = prim["mode"].as_u64().unwrap_or(4); // 4 = TRIANGLES
                if mode == 4 {
                    if let Some(idx_acc_id) = prim["indices"].as_u64() {
                        if let Some(acc) = accessors.and_then(|a| a.get(idx_acc_id as usize)) {
                            let idx_count = acc["count"].as_u64().unwrap_or(0);
                            total_triangles = total_triangles.saturating_add(idx_count / 3);
                        }
                    } else {
                        total_triangles = total_triangles.saturating_add(prim_verts / 3);
                    }
                }
            }
        }
    }

    let materials = root["materials"].as_array();
    let material_count = materials.map(Vec::len).unwrap_or(0);
    let material_names: Vec<String> = materials
        .map(|list| {
            list.iter()
                .enumerate()
                .take(25)
                .map(|(i, m)| {
                    m["name"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("Material #{i}"))
                })
                .collect()
        })
        .unwrap_or_default();

    let texture_count = root["textures"].as_array().map(Vec::len).unwrap_or(0);
    let images = root["images"].as_array();
    let image_count = images.map(Vec::len).unwrap_or(0);
    let mut embedded_image_bytes = 0u64;
    if let Some(img_list) = images {
        for img in img_list {
            if let Some(bv_idx) = img["bufferView"].as_u64() {
                if let Some(bv) = buffer_views.and_then(|list| list.get(bv_idx as usize)) {
                    embedded_image_bytes =
                        embedded_image_bytes.saturating_add(bv["byteLength"].as_u64().unwrap_or(0));
                }
            }
        }
    }

    let animations = root["animations"].as_array();
    let animation_count = animations.map(Vec::len).unwrap_or(0);
    let animation_names: Vec<String> = animations
        .map(|list| {
            list.iter()
                .enumerate()
                .take(25)
                .map(|(i, a)| {
                    a["name"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("Animation #{i}"))
                })
                .collect()
        })
        .unwrap_or_default();

    let extensions_used = extract_string_array(&root["extensionsUsed"]);
    let extensions_required = extract_string_array(&root["extensionsRequired"]);

    Ok(GlbInspectResponse {
        filename: filename.to_string(),
        file_bytes: bytes.len(),
        gltf_version: version,
        generator,
        scene_count,
        node_count,
        mesh_count,
        primitive_count,
        total_vertices,
        total_triangles,
        material_count,
        material_names,
        texture_count,
        image_count,
        embedded_image_bytes,
        animation_count,
        animation_names,
        bin_chunk_bytes,
        extensions_used,
        extensions_required,
        bounds_min,
        bounds_max,
    })
}

fn update_bounds(min_acc: &mut Option<[f64; 3]>, max_acc: &mut Option<[f64; 3]>, accessor: &Value) {
    if let Some(arr) = accessor["min"].as_array() {
        if arr.len() == 3 {
            if let (Some(x), Some(y), Some(z)) = (arr[0].as_f64(), arr[1].as_f64(), arr[2].as_f64())
            {
                *min_acc = Some(match *min_acc {
                    Some([mx, my, mz]) => [mx.min(x), my.min(y), mz.min(z)],
                    None => [x, y, z],
                });
            }
        }
    }
    if let Some(arr) = accessor["max"].as_array() {
        if arr.len() == 3 {
            if let (Some(x), Some(y), Some(z)) = (arr[0].as_f64(), arr[1].as_f64(), arr[2].as_f64())
            {
                *max_acc = Some(match *max_acc {
                    Some([mx, my, mz]) => [mx.max(x), my.max(y), mz.max(z)],
                    None => [x, y, z],
                });
            }
        }
    }
}

fn extract_string_array(val: &Value) -> Vec<String> {
    val.as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn build_minimal_triangle_glb() -> Vec<u8> {
        let json = r#"{"asset":{"version":"2.0","generator":"DevBox Test"},"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1}]}],"materials":[{"name":"ClayMat"}],"accessors":[{"count":3,"type":"VEC3","componentType":5126,"min":[0,0,0],"max":[1,1,0]},{"count":3,"type":"SCALAR","componentType":5123}]}"#;
        let mut json_bytes = json.as_bytes().to_vec();
        while !json_bytes.len().is_multiple_of(4) {
            json_bytes.push(b' ');
        }

        let total_len = 12 + 8 + json_bytes.len();
        let mut out = Vec::with_capacity(total_len);
        out.extend_from_slice(GLB_MAGIC);
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&(total_len as u32).to_le_bytes());
        out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&CHUNK_TYPE_JSON.to_le_bytes());
        out.extend_from_slice(&json_bytes);
        out
    }

    #[test]
    fn glb_inspector_parses_meshes_vertices_triangles_and_rejects_bad_magic() {
        let glb = build_minimal_triangle_glb();
        let info = inspect_glb_bytes("tri.glb", &glb).expect("inspect glb");
        assert_eq!(info.gltf_version, 2);
        assert_eq!(info.mesh_count, 1);
        assert_eq!(info.total_vertices, 3);
        assert_eq!(info.total_triangles, 1);
        assert_eq!(info.material_names, vec!["ClayMat"]);
        assert_eq!(info.bounds_max, Some([1.0, 1.0, 0.0]));

        assert!(matches!(
            inspect_glb_bytes("bad.glb", b"not a glb binary file"),
            Err(AppError::Validation(_))
        ));
    }
}
