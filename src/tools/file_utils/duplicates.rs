use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::error::AppError;

use super::guard::{display_clean_path, validate_contained_file, validate_local_directory};

const MAX_SCAN_FILES: usize = 50_000;
const PREFIX_HASH_BYTES: usize = 4096;
const STREAM_BUF_BYTES: usize = 64 * 1024;
const MAX_GROUPS_RETURNED: usize = 200;

#[derive(Debug, Deserialize)]
pub struct DuplicateScanRequest {
    pub root_dir: String,
    #[serde(default)]
    pub min_size_bytes: Option<u64>,
    #[serde(default)]
    pub max_depth: Option<usize>,
    #[serde(default)]
    pub include_hidden: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DuplicateGroup {
    pub blake3_hex: String,
    pub size_bytes: u64,
    pub reclaimable_bytes: u64,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DuplicateScanResponse {
    pub root_dir: String,
    pub scanned_files: usize,
    pub size_candidates: usize,
    pub prefix_candidates: usize,
    pub duplicate_groups: usize,
    pub total_reclaimable_bytes: u64,
    pub truncated: bool,
    pub duration_ms: u64,
    pub groups: Vec<DuplicateGroup>,
}

#[derive(Debug, Deserialize)]
pub struct TrashFilesRequest {
    pub root_dir: String,
    pub paths: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TrashFilesResponse {
    pub root_dir: String,
    pub trashed_count: usize,
    pub trashed_paths: Vec<String>,
}

fn is_hidden_name(name: &str) -> bool {
    name.starts_with('.')
}

fn hash_prefix_blake3(path: &Path) -> Option<[u8; 32]> {
    let mut file = File::open(path).ok()?;
    let mut buf = [0u8; PREFIX_HASH_BYTES];
    let n = file.read(&mut buf).ok()?;
    Some(*blake3::hash(&buf[..n]).as_bytes())
}

fn hash_full_blake3(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; STREAM_BUF_BYTES];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hasher.finalize().to_hex().to_string())
}

pub fn scan_duplicates(req: &DuplicateScanRequest) -> Result<DuplicateScanResponse, AppError> {
    let started = Instant::now();
    let root = validate_local_directory(&req.root_dir)?;
    let min_size = req.min_size_bytes.unwrap_or(1).max(1);
    let max_depth = req.max_depth.unwrap_or(8).clamp(1, 20);
    let include_hidden = req.include_hidden.unwrap_or(false);

    // Stage 1: Zero-read grouping by exact byte size
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut scanned_files = 0usize;
    let mut truncated = false;

    let walker = WalkDir::new(&root)
        .follow_links(false)
        .max_depth(max_depth)
        .into_iter()
        .filter_entry(|entry| {
            if entry.depth() == 0 {
                return true;
            }
            if !include_hidden {
                let name = entry.file_name().to_string_lossy();
                if is_hidden_name(&name) {
                    return false;
                }
            }
            true
        });

    for entry in walker.flatten() {
        if !entry.file_type().is_file() {
            continue;
        }
        if scanned_files >= MAX_SCAN_FILES {
            truncated = true;
            break;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let len = meta.len();
        if len < min_size {
            continue;
        }
        scanned_files += 1;
        by_size.entry(len).or_default().push(entry.into_path());
    }

    let size_collision_items: Vec<(u64, PathBuf)> = by_size
        .into_iter()
        .filter(|(_, paths)| paths.len() >= 2)
        .flat_map(|(size, paths)| paths.into_iter().map(move |p| (size, p)))
        .collect();
    let size_candidates = size_collision_items.len();

    // Stage 2: Parallel 4 KiB prefix BLAKE3 filter
    let prefix_hashed: Vec<(u64, [u8; 32], PathBuf)> = size_collision_items
        .into_par_iter()
        .filter_map(|(size, path)| hash_prefix_blake3(&path).map(|h| (size, h, path)))
        .collect();

    let mut by_prefix: HashMap<(u64, [u8; 32]), Vec<PathBuf>> = HashMap::new();
    for (size, h, path) in prefix_hashed {
        by_prefix.entry((size, h)).or_default().push(path);
    }

    let full_hash_items: Vec<(u64, PathBuf)> = by_prefix
        .into_iter()
        .filter(|(_, paths)| paths.len() >= 2)
        .flat_map(|((size, _), paths)| paths.into_iter().map(move |p| (size, p)))
        .collect();
    let prefix_candidates = full_hash_items.len();

    // Stage 3: Parallel full streaming BLAKE3 hash
    let full_hashed: Vec<(u64, String, PathBuf)> = full_hash_items
        .into_par_iter()
        .filter_map(|(size, path)| hash_full_blake3(&path).map(|h| (size, h, path)))
        .collect();

    let mut by_full: HashMap<(u64, String), Vec<String>> = HashMap::new();
    for (size, h, path) in full_hashed {
        by_full
            .entry((size, h))
            .or_default()
            .push(display_clean_path(&path));
    }

    let mut groups: Vec<DuplicateGroup> = by_full
        .into_iter()
        .filter(|(_, paths)| paths.len() >= 2)
        .map(|((size_bytes, blake3_hex), mut paths)| {
            paths.sort();
            let reclaimable_bytes = size_bytes.saturating_mul((paths.len() - 1) as u64);
            DuplicateGroup {
                blake3_hex,
                size_bytes,
                reclaimable_bytes,
                paths,
            }
        })
        .collect();

    groups.sort_by(|a, b| {
        b.reclaimable_bytes
            .cmp(&a.reclaimable_bytes)
            .then_with(|| a.blake3_hex.cmp(&b.blake3_hex))
    });

    let duplicate_groups = groups.len();
    let total_reclaimable_bytes: u64 = groups.iter().map(|g| g.reclaimable_bytes).sum();
    groups.truncate(MAX_GROUPS_RETURNED);

    Ok(DuplicateScanResponse {
        root_dir: display_clean_path(&root),
        scanned_files,
        size_candidates,
        prefix_candidates,
        duplicate_groups,
        total_reclaimable_bytes,
        truncated,
        duration_ms: started.elapsed().as_millis() as u64,
        groups,
    })
}

pub fn move_files_to_recycle_bin(req: &TrashFilesRequest) -> Result<TrashFilesResponse, AppError> {
    if req.paths.is_empty() {
        return Err(AppError::Validation(
            "Select at least one duplicate file to move to the Recycle Bin.".to_string(),
        ));
    }
    if req.paths.len() > 500 {
        return Err(AppError::Validation(
            "Move at most 500 files per confirmation batch.".to_string(),
        ));
    }

    let root = validate_local_directory(&req.root_dir)?;
    let mut validated: Vec<PathBuf> = Vec::with_capacity(req.paths.len());
    for raw in &req.paths {
        let canonical = validate_contained_file(&root, raw)?;
        if !validated.contains(&canonical) {
            validated.push(canonical);
        }
    }

    let mut trashed_paths = Vec::with_capacity(validated.len());
    for path in validated {
        trash::delete(&path).map_err(|err| {
            AppError::External(format!(
                "Failed moving '{}' to Recycle Bin: {err}",
                display_clean_path(&path)
            ))
        })?;
        trashed_paths.push(display_clean_path(&path));
    }

    Ok(TrashFilesResponse {
        root_dir: display_clean_path(&root),
        trashed_count: trashed_paths.len(),
        trashed_paths,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_scanner_finds_exact_blake3_matches_and_ignores_same_size_diffs() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let payload_a = vec![b'A'; 8192];
        let mut payload_same_size_diff_tail = vec![b'A'; 8192];
        payload_same_size_diff_tail[8191] = b'B';

        std::fs::write(tmp.path().join("dup1.bin"), &payload_a).expect("w1");
        std::fs::write(tmp.path().join("dup2.bin"), &payload_a).expect("w2");
        std::fs::write(
            tmp.path().join("different.bin"),
            &payload_same_size_diff_tail,
        )
        .expect("w3");
        std::fs::write(tmp.path().join("unique.txt"), b"unique short").expect("w4");

        let res = scan_duplicates(&DuplicateScanRequest {
            root_dir: tmp.path().to_string_lossy().into_owned(),
            min_size_bytes: Some(1),
            max_depth: Some(4),
            include_hidden: Some(false),
        })
        .expect("scan");

        assert_eq!(res.scanned_files, 4);
        assert_eq!(res.size_candidates, 3);
        assert_eq!(res.prefix_candidates, 3);
        assert_eq!(res.duplicate_groups, 1);
        assert_eq!(res.total_reclaimable_bytes, 8192);
        assert_eq!(res.groups[0].paths.len(), 2);
    }
}
