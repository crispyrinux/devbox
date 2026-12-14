use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;
use fancy_regex::RegexBuilder;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use walkdir::WalkDir;

use crate::error::AppError;

use super::guard::{display_clean_path, validate_contained_file, validate_local_directory};

const MAX_RENAME_FILES: usize = 2_000;
const MAX_UNDO_BATCHES: usize = 20;

const RESERVED_WINDOWS_NAMES: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenamePair {
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UndoBatchSummary {
    pub undo_id: String,
    pub root_dir: String,
    pub created_at: String,
    pub file_count: usize,
}

#[derive(Debug, Clone)]
struct UndoBatch {
    undo_id: String,
    root_dir: String,
    created_at: String,
    pairs: Vec<RenamePair>,
}

#[derive(Debug, Default)]
pub struct FileUndoStore {
    batches: Mutex<Vec<UndoBatch>>,
}

impl FileUndoStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&self, root_dir: String, pairs: Vec<RenamePair>) -> UndoBatchSummary {
        let batch = UndoBatch {
            undo_id: Uuid::new_v4().to_string(),
            root_dir,
            created_at: Utc::now().to_rfc3339(),
            pairs,
        };
        let summary = UndoBatchSummary {
            undo_id: batch.undo_id.clone(),
            root_dir: batch.root_dir.clone(),
            created_at: batch.created_at.clone(),
            file_count: batch.pairs.len(),
        };

        if let Ok(mut guard) = self.batches.lock() {
            guard.push(batch);
            if guard.len() > MAX_UNDO_BATCHES {
                let overflow = guard.len() - MAX_UNDO_BATCHES;
                guard.drain(0..overflow);
            }
        }
        summary
    }

    pub fn list(&self) -> Vec<UndoBatchSummary> {
        let Ok(guard) = self.batches.lock() else {
            return Vec::new();
        };
        guard
            .iter()
            .rev()
            .map(|b| UndoBatchSummary {
                undo_id: b.undo_id.clone(),
                root_dir: b.root_dir.clone(),
                created_at: b.created_at.clone(),
                file_count: b.pairs.len(),
            })
            .collect()
    }

    fn take(&self, undo_id: &str) -> Option<UndoBatch> {
        let mut guard = self.batches.lock().ok()?;
        let pos = guard.iter().position(|b| b.undo_id == undo_id)?;
        Some(guard.remove(pos))
    }

    fn restore(&self, batch: UndoBatch) {
        if let Ok(mut guard) = self.batches.lock() {
            guard.push(batch);
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct RenamePreviewRequest {
    pub root_dir: String,
    #[serde(default)]
    pub include_subdirs: Option<bool>,
    #[serde(default)]
    pub find_pattern: Option<String>,
    #[serde(default)]
    pub replace_with: Option<String>,
    #[serde(default)]
    pub use_regex: Option<bool>,
    #[serde(default)]
    pub prefix: Option<String>,
    #[serde(default)]
    pub suffix: Option<String>,
    #[serde(default)]
    pub lowercase: Option<bool>,
    #[serde(default)]
    pub counter_start: Option<u32>,
    #[serde(default)]
    pub counter_pad: Option<u8>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RenamePreviewItem {
    pub from: String,
    pub to: String,
    pub original_name: String,
    pub new_name: String,
    pub changed: bool,
    pub collision: bool,
    pub invalid_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RenamePreviewResponse {
    pub root_dir: String,
    pub total_scanned: usize,
    pub changed_count: usize,
    pub collision_count: usize,
    pub invalid_count: usize,
    pub items: Vec<RenamePreviewItem>,
}

#[derive(Debug, Deserialize)]
pub struct RenameApplyRequest {
    pub root_dir: String,
    pub operations: Vec<RenamePair>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RenameApplyResponse {
    pub undo_id: String,
    pub root_dir: String,
    pub renamed_count: usize,
}

#[derive(Debug, Deserialize)]
pub struct RenameUndoRequest {
    pub undo_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RenameUndoResponse {
    pub undo_id: String,
    pub restored_count: usize,
}

fn validate_filename(name: &str) -> Option<String> {
    if name.trim().is_empty() {
        return Some("Resulting filename is empty.".to_string());
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Some("Filename cannot end with a dot or space on Windows.".to_string());
    }
    if name.chars().any(|c| {
        c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
    }) {
        return Some("Filename contains illegal filesystem characters.".to_string());
    }
    let stem_lower = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(name)
        .to_ascii_lowercase();
    if RESERVED_WINDOWS_NAMES.contains(&stem_lower.as_str()) {
        return Some(format!("'{name}' is a reserved Windows device filename."));
    }
    None
}

pub fn preview_batch_rename(req: &RenamePreviewRequest) -> Result<RenamePreviewResponse, AppError> {
    let root = validate_local_directory(&req.root_dir)?;
    let max_depth = if req.include_subdirs.unwrap_or(false) {
        6
    } else {
        1
    };

    let compiled_regex = if req.use_regex.unwrap_or(false) {
        let pat = req.find_pattern.as_deref().unwrap_or("");
        if pat.is_empty() {
            None
        } else {
            let re = RegexBuilder::new(pat)
                .backtrack_limit(100_000)
                .build()
                .map_err(|err| AppError::Validation(format!("Invalid regex pattern: {err}")))?;
            Some(re)
        }
    } else {
        None
    };

    let mut files: Vec<PathBuf> = WalkDir::new(&root)
        .follow_links(false)
        .max_depth(max_depth)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .collect();
    files.sort();
    if files.len() > MAX_RENAME_FILES {
        return Err(AppError::Validation(format!(
            "Directory contains more than {MAX_RENAME_FILES} files for batch rename; pick a narrower folder."
        )));
    }

    let find_plain = req.find_pattern.as_deref().unwrap_or("");
    let replace_with = req.replace_with.as_deref().unwrap_or("");
    let prefix = req.prefix.as_deref().unwrap_or("");
    let suffix = req.suffix.as_deref().unwrap_or("");
    let lowercase = req.lowercase.unwrap_or(false);
    let counter_start = req.counter_start;
    let counter_pad = req.counter_pad.unwrap_or(3).clamp(1, 8) as usize;

    let mut existing_in_dir: HashMap<PathBuf, HashSet<String>> = HashMap::new();
    for path in &files {
        if let (Some(parent), Some(name)) = (path.parent(), path.file_name()) {
            existing_in_dir
                .entry(parent.to_path_buf())
                .or_default()
                .insert(name.to_string_lossy().to_ascii_lowercase());
        }
    }

    let mut draft_items: Vec<RenamePreviewItem> = Vec::with_capacity(files.len());
    let mut target_counts: HashMap<String, usize> = HashMap::new();
    let mut moving_sources: HashSet<String> = HashSet::new();

    for (idx, path) in files.iter().enumerate() {
        let Some(parent) = path.parent() else {
            continue;
        };
        let original_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();

        let (stem_raw, ext_with_dot) = match original_name.rfind('.') {
            Some(pos) if pos > 0 => (
                original_name[..pos].to_string(),
                original_name[pos..].to_string(),
            ),
            _ => (original_name.clone(), String::new()),
        };

        let replaced_stem = if let Some(re) = compiled_regex.as_ref() {
            re.replace_all(&stem_raw, replace_with).into_owned()
        } else if !find_plain.is_empty() {
            stem_raw.replace(find_plain, replace_with)
        } else {
            stem_raw
        };

        let mut new_stem = format!("{prefix}{replaced_stem}{suffix}");
        if let Some(start) = counter_start {
            let num = start.saturating_add(idx as u32);
            new_stem.push_str(&format!("_{num:0counter_pad$}"));
        }

        let mut new_name = format!("{new_stem}{ext_with_dot}");
        if lowercase {
            new_name = new_name.to_ascii_lowercase();
        }

        let from_str = display_clean_path(path);
        let to_path = parent.join(&new_name);
        let to_str = display_clean_path(&to_path);
        let changed = original_name != new_name;
        let invalid_reason = if changed {
            validate_filename(&new_name)
        } else {
            None
        };

        if changed {
            moving_sources.insert(from_str.to_ascii_lowercase());
            *target_counts
                .entry(to_str.to_ascii_lowercase())
                .or_insert(0) += 1;
        }

        draft_items.push(RenamePreviewItem {
            from: from_str,
            to: to_str,
            original_name,
            new_name,
            changed,
            collision: false,
            invalid_reason,
        });
    }

    let mut collision_count = 0usize;
    let mut invalid_count = 0usize;
    let mut changed_count = 0usize;

    for item in &mut draft_items {
        if item.changed {
            changed_count += 1;
            let key = item.to.to_ascii_lowercase();
            let dup_target = target_counts.get(&key).copied().unwrap_or(0) > 1;
            let parent = Path::new(&item.to).parent().map(Path::to_path_buf);
            let exists_untouched =
                parent
                    .and_then(|p| existing_in_dir.get(&p))
                    .is_some_and(|set| {
                        set.contains(&item.new_name.to_ascii_lowercase())
                            && !moving_sources.contains(&key)
                    });

            if dup_target || exists_untouched {
                item.collision = true;
                collision_count += 1;
            }
            if item.invalid_reason.is_some() {
                invalid_count += 1;
            }
        }
    }

    Ok(RenamePreviewResponse {
        root_dir: display_clean_path(&root),
        total_scanned: draft_items.len(),
        changed_count,
        collision_count,
        invalid_count,
        items: draft_items,
    })
}

pub fn apply_batch_rename(
    req: &RenameApplyRequest,
    undo_store: &FileUndoStore,
) -> Result<RenameApplyResponse, AppError> {
    if req.operations.is_empty() {
        return Err(AppError::Validation(
            "No rename operations selected to apply.".to_string(),
        ));
    }
    if req.operations.len() > MAX_RENAME_FILES {
        return Err(AppError::Validation(format!(
            "Cannot apply more than {MAX_RENAME_FILES} renames at once."
        )));
    }

    let root = validate_local_directory(&req.root_dir)?;
    let mut validated_pairs: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(req.operations.len());
    let mut seen_from: HashSet<String> = HashSet::new();
    let mut seen_to: HashSet<String> = HashSet::new();

    for pair in &req.operations {
        let from_canonical = validate_contained_file(&root, &pair.from)?;
        let to_path = PathBuf::from(pair.to.trim());
        let to_parent = to_path.parent().ok_or_else(|| {
            AppError::Validation(
                "Target rename path must have a valid parent directory.".to_string(),
            )
        })?;
        let canonical_to_parent = std::fs::canonicalize(to_parent).map_err(|_| {
            AppError::Validation("Target rename parent directory does not exist.".to_string())
        })?;
        if !canonical_to_parent.starts_with(&root) {
            return Err(AppError::Validation(
                "Target rename path escapes authorized root directory.".to_string(),
            ));
        }

        let new_name = to_path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| AppError::Validation("Invalid target filename.".to_string()))?;
        if let Some(reason) = validate_filename(new_name) {
            return Err(AppError::Validation(reason));
        }

        let final_to = canonical_to_parent.join(new_name);
        if from_canonical == final_to {
            continue;
        }

        let from_key = display_clean_path(&from_canonical).to_ascii_lowercase();
        let to_key = display_clean_path(&final_to).to_ascii_lowercase();
        if !seen_from.insert(from_key) {
            return Err(AppError::Validation(
                "Duplicate source file in rename operations.".to_string(),
            ));
        }
        if !seen_to.insert(to_key) {
            return Err(AppError::Validation(
                "Filename collision detected in rename batch; resolve conflicts before applying."
                    .to_string(),
            ));
        }

        validated_pairs.push((from_canonical, final_to));
    }

    if validated_pairs.is_empty() {
        return Err(AppError::Validation(
            "All selected files already match their target names.".to_string(),
        ));
    }

    // Ensure no destination overwrites an existing file that is not also being moved
    for (_, to_path) in &validated_pairs {
        let to_key = display_clean_path(to_path).to_ascii_lowercase();
        if to_path.exists() && !seen_from.contains(&to_key) {
            return Err(AppError::Conflict(format!(
                "Target file already exists and would be overwritten: {}",
                display_clean_path(to_path)
            )));
        }
    }

    // Two-phase rename via unique temporary names so case-only or swap renames never clobber
    let mut staged: Vec<(PathBuf, PathBuf, PathBuf)> = Vec::with_capacity(validated_pairs.len());
    for (from, to) in &validated_pairs {
        let parent = from.parent().unwrap_or(&root);
        let temp_name = format!(".devbox_rename_{}.tmp", Uuid::new_v4());
        let temp_path = parent.join(temp_name);
        std::fs::rename(from, &temp_path)?;
        staged.push((from.clone(), temp_path, to.clone()));
    }

    let mut applied_pairs: Vec<RenamePair> = Vec::with_capacity(staged.len());
    for (orig_from, temp_path, final_to) in staged {
        if let Err(err) = std::fs::rename(&temp_path, &final_to) {
            let _ = std::fs::rename(&temp_path, &orig_from);
            return Err(AppError::Io(err));
        }
        applied_pairs.push(RenamePair {
            from: display_clean_path(&orig_from),
            to: display_clean_path(&final_to),
        });
    }

    let summary = undo_store.push(display_clean_path(&root), applied_pairs);
    Ok(RenameApplyResponse {
        undo_id: summary.undo_id,
        root_dir: summary.root_dir,
        renamed_count: summary.file_count,
    })
}

pub fn undo_batch_rename(
    req: &RenameUndoRequest,
    undo_store: &FileUndoStore,
) -> Result<RenameUndoResponse, AppError> {
    let batch = undo_store
        .take(req.undo_id.trim())
        .ok_or_else(|| AppError::NotFound("Undo batch not found or already undone.".to_string()))?;

    let root = match validate_local_directory(&batch.root_dir) {
        Ok(r) => r,
        Err(err) => {
            undo_store.restore(batch);
            return Err(err);
        }
    };

    let mut validated: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(batch.pairs.len());
    for pair in &batch.pairs {
        let current_path = match validate_contained_file(&root, &pair.to) {
            Ok(p) => p,
            Err(err) => {
                undo_store.restore(batch);
                return Err(err);
            }
        };
        let restore_path = PathBuf::from(&pair.from);
        validated.push((current_path, restore_path));
    }

    let mut staged: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(validated.len());
    for (current, target) in validated {
        let parent = current.parent().unwrap_or(&root);
        let temp_path = parent.join(format!(".devbox_undo_{}.tmp", Uuid::new_v4()));
        std::fs::rename(&current, &temp_path)?;
        staged.push((temp_path, target));
    }

    let restored_count = staged.len();
    for (temp_path, target) in staged {
        std::fs::rename(&temp_path, &target)?;
    }

    Ok(RenameUndoResponse {
        undo_id: batch.undo_id,
        restored_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_rename_preview_collision_apply_and_undo_work() {
        let tmp = tempfile::tempdir().expect("tempdir");
        std::fs::write(tmp.path().join("photo_a.jpg"), b"1").expect("w1");
        std::fs::write(tmp.path().join("photo_b.jpg"), b"2").expect("w2");

        let root_str = tmp.path().to_string_lossy().into_owned();
        let preview = preview_batch_rename(&RenamePreviewRequest {
            root_dir: root_str.clone(),
            include_subdirs: Some(false),
            find_pattern: Some("photo_".to_string()),
            replace_with: Some("img_".to_string()),
            use_regex: Some(false),
            prefix: Some("2026_".to_string()),
            suffix: None,
            lowercase: Some(true),
            counter_start: Some(1),
            counter_pad: Some(2),
        })
        .expect("preview");

        assert_eq!(preview.total_scanned, 2);
        assert_eq!(preview.changed_count, 2);
        assert_eq!(preview.collision_count, 0);
        assert_eq!(preview.items[0].new_name, "2026_img_a_01.jpg");
        assert_eq!(preview.items[1].new_name, "2026_img_b_02.jpg");

        let store = FileUndoStore::new();
        let ops: Vec<RenamePair> = preview
            .items
            .iter()
            .map(|i| RenamePair {
                from: i.from.clone(),
                to: i.to.clone(),
            })
            .collect();

        let applied = apply_batch_rename(
            &RenameApplyRequest {
                root_dir: root_str.clone(),
                operations: ops,
            },
            &store,
        )
        .expect("apply");
        assert_eq!(applied.renamed_count, 2);
        assert!(tmp.path().join("2026_img_a_01.jpg").is_file());
        assert!(!tmp.path().join("photo_a.jpg").exists());

        let undone = undo_batch_rename(
            &RenameUndoRequest {
                undo_id: applied.undo_id,
            },
            &store,
        )
        .expect("undo");
        assert_eq!(undone.restored_count, 2);
        assert!(tmp.path().join("photo_a.jpg").is_file());
        assert!(tmp.path().join("photo_b.jpg").is_file());
    }

    #[test]
    fn batch_rename_preview_flags_collisions() {
        let tmp = tempfile::tempdir().expect("tempdir");
        std::fs::write(tmp.path().join("a.txt"), b"1").expect("w1");
        std::fs::write(tmp.path().join("b.txt"), b"2").expect("w2");

        let preview = preview_batch_rename(&RenamePreviewRequest {
            root_dir: tmp.path().to_string_lossy().into_owned(),
            include_subdirs: Some(false),
            find_pattern: Some("[ab]".to_string()),
            replace_with: Some("same".to_string()),
            use_regex: Some(true),
            prefix: None,
            suffix: None,
            lowercase: None,
            counter_start: None,
            counter_pad: None,
        })
        .expect("preview");

        assert_eq!(preview.collision_count, 2);
    }
}
