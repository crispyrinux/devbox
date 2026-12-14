use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::error::AppError;

use super::guard::{display_clean_path, validate_local_directory};

const HEAVY_DEV_FOLDER_NAMES: &[&str] = &[
    "node_modules",
    "target",
    ".git",
    ".venv",
    "venv",
    "dist",
    "build",
    ".next",
    ".cache",
    "__pycache__",
];

#[derive(Debug, Deserialize)]
pub struct DiskUsageRequest {
    pub root_dir: String,
    #[serde(default)]
    pub max_depth: Option<usize>,
    #[serde(default)]
    pub top_n: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiskEntryItem {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub file_count: usize,
    pub percent_of_total: f32,
    pub is_heavy_cache: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiskUsageResponse {
    pub root_dir: String,
    pub total_bytes: u64,
    pub total_files: usize,
    pub total_dirs: usize,
    pub duration_ms: u64,
    pub entries: Vec<DiskEntryItem>,
    pub heavy_caches: Vec<DiskEntryItem>,
}

fn dir_size_and_files(path: &Path, max_depth: usize) -> (u64, usize, usize) {
    let mut bytes = 0u64;
    let mut files = 0usize;
    let mut dirs = 0usize;

    for entry in WalkDir::new(path)
        .follow_links(false)
        .max_depth(max_depth)
        .into_iter()
        .flatten()
    {
        if entry.file_type().is_file() {
            files += 1;
            if let Ok(meta) = entry.metadata() {
                bytes = bytes.saturating_add(meta.len());
            }
        } else if entry.file_type().is_dir() && entry.depth() > 0 {
            dirs += 1;
        }
    }

    (bytes, files, dirs)
}

pub fn analyze_disk_usage(req: &DiskUsageRequest) -> Result<DiskUsageResponse, AppError> {
    let started = Instant::now();
    let root = validate_local_directory(&req.root_dir)?;
    let max_depth = req.max_depth.unwrap_or(6).clamp(1, 20);
    let top_n = req.top_n.unwrap_or(30).clamp(5, 100);

    let mut direct_children: Vec<(String, PathBuf, bool)> = Vec::new();
    for entry_res in std::fs::read_dir(&root)? {
        let Ok(entry) = entry_res else {
            continue;
        };
        let path = entry.path();
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        direct_children.push((name, path, ft.is_dir()));
    }

    // Parallel sizing of top-level children via rayon
    let child_stats: Vec<(String, PathBuf, bool, u64, usize, usize)> = direct_children
        .into_par_iter()
        .map(|(name, path, is_dir)| {
            if is_dir {
                let (b, f, d) = dir_size_and_files(&path, max_depth);
                (name, path, true, b, f, d + 1)
            } else {
                let b = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                (name, path, false, b, 1, 0)
            }
        })
        .collect();

    let total_bytes: u64 = child_stats.iter().map(|c| c.3).sum();
    let total_files: usize = child_stats.iter().map(|c| c.4).sum();
    let total_dirs: usize = child_stats.iter().map(|c| c.5).sum();

    let mut entries: Vec<DiskEntryItem> = child_stats
        .into_iter()
        .map(|(name, path, is_dir, size_bytes, file_count, _)| {
            let pct = if total_bytes > 0 {
                (((size_bytes as f64 / total_bytes as f64) * 1000.0).round() / 10.0) as f32
            } else {
                0.0
            };
            let is_heavy_cache =
                is_dir && HEAVY_DEV_FOLDER_NAMES.contains(&name.to_ascii_lowercase().as_str());
            DiskEntryItem {
                name,
                path: display_clean_path(&path),
                is_dir,
                size_bytes,
                file_count,
                percent_of_total: pct,
                is_heavy_cache,
            }
        })
        .collect();

    entries.sort_by(|a, b| {
        b.size_bytes
            .cmp(&a.size_bytes)
            .then_with(|| a.name.cmp(&b.name))
    });
    entries.truncate(top_n);

    // Also locate nested heavy dev caches (node_modules, target, .venv, etc.)
    let mut cache_dirs: Vec<(String, PathBuf)> = Vec::new();
    let mut seen_cache_paths: HashMap<PathBuf, ()> = HashMap::new();
    let mut walker = WalkDir::new(&root)
        .follow_links(false)
        .max_depth(max_depth.min(5))
        .into_iter();
    while let Some(Ok(entry)) = walker.next() {
        if entry.depth() == 0 || !entry.file_type().is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if HEAVY_DEV_FOLDER_NAMES.contains(&name.to_ascii_lowercase().as_str()) {
            let p = entry.path().to_path_buf();
            if seen_cache_paths.insert(p.clone(), ()).is_none() {
                cache_dirs.push((name, p));
            }
            walker.skip_current_dir();
        }
    }

    let mut heavy_caches: Vec<DiskEntryItem> = cache_dirs
        .into_par_iter()
        .map(|(name, path)| {
            let (size_bytes, file_count, _) = dir_size_and_files(&path, 12);
            let pct = if total_bytes > 0 {
                (((size_bytes as f64 / total_bytes as f64) * 1000.0).round() / 10.0) as f32
            } else {
                0.0
            };
            DiskEntryItem {
                name,
                path: display_clean_path(&path),
                is_dir: true,
                size_bytes,
                file_count,
                percent_of_total: pct,
                is_heavy_cache: true,
            }
        })
        .collect();

    heavy_caches.sort_by_key(|a| std::cmp::Reverse(a.size_bytes));
    heavy_caches.truncate(20);

    Ok(DiskUsageResponse {
        root_dir: display_clean_path(&root),
        total_bytes,
        total_files,
        total_dirs,
        duration_ms: started.elapsed().as_millis() as u64,
        entries,
        heavy_caches,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_usage_analyzer_aggregates_sizes_and_highlights_heavy_caches() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let nm = tmp.path().join("node_modules");
        std::fs::create_dir_all(&nm).expect("mkdir");
        std::fs::write(nm.join("bundle.js"), vec![b'x'; 4096]).expect("write nm");
        std::fs::write(tmp.path().join("readme.md"), vec![b'y'; 512]).expect("write md");

        let res = analyze_disk_usage(&DiskUsageRequest {
            root_dir: tmp.path().to_string_lossy().into_owned(),
            max_depth: Some(4),
            top_n: Some(10),
        })
        .expect("analyze");

        assert_eq!(res.total_bytes, 4608);
        assert_eq!(res.total_files, 2);
        assert_eq!(res.entries[0].name, "node_modules");
        assert!(res.entries[0].is_heavy_cache);
        assert_eq!(res.heavy_caches.len(), 1);
        assert_eq!(res.heavy_caches[0].size_bytes, 4096);
    }
}
