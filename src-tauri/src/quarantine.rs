// Quarantine — the safety foundation for every destructive operation.
//
// Instead of permanently deleting files, we MOVE them into a dated folder
// inside %APPDATA%\osok-sentinel\quarantine\ and record metadata in a
// master index.json. Files live there for 30 days (configurable) before
// being automatically purged. Users can restore individual files or
// entire batches at any time from the Quarantine page.
//
// Storage layout:
//   %APPDATA%\osok-sentinel\quarantine\
//     index.json                          (master manifest)
//     2026-04-10\
//       1712745384_a1b2c3_somefile.tmp
//       1712745385_d4e5f6_cache.dat
//     2026-04-09\
//       ...
//
// Every entry in index.json records:
//   - A unique ID (timestamp + path-hash) that doubles as the filename
//   - The original file path (for restore)
//   - The quarantine path (where it lives now)
//   - Size, category, quarantined_at, expires_at
//
// Cross-drive moves are handled by copy+delete when fs::rename fails.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

const RETENTION_DAYS: i64 = 30;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarantineEntry {
    pub id: String,
    pub original_path: String,
    pub quarantine_path: String,
    pub original_name: String,
    pub size_bytes: u64,
    pub category: String,
    pub quarantined_at: String, // RFC3339
    pub expires_at: String,     // RFC3339
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QuarantineIndex {
    pub entries: Vec<QuarantineEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarantineStats {
    pub total_entries: usize,
    pub total_bytes: u64,
    pub oldest_quarantined_at: Option<String>,
    pub next_auto_purge_at: Option<String>,
    pub categories: Vec<(String, usize)>, // (category, count)
    pub by_date: Vec<(String, usize)>,    // (date, count)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestoreResult {
    pub id: String,
    pub original_path: String,
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurgeResult {
    pub total_purged: u32,
    pub bytes_freed: u64,
    pub errors: Vec<String>,
}

// ── Public API ────────────────────────────────────────────────────

/// Move a file into quarantine. The file is moved (not copied — unless
/// cross-drive) and the original path is recorded for restore.
pub fn quarantine_file(source: &Path, category: &str) -> Result<QuarantineEntry, String> {
    // Validate source
    let metadata = fs::metadata(source).map_err(|e| format!("Cannot read source: {}", e))?;
    if !metadata.is_file() {
        return Err("Source is not a regular file".to_string());
    }
    let size_bytes = metadata.len();

    // Build entry ID + paths
    let now = chrono::Local::now();
    let timestamp_micros = now.timestamp_micros();
    let path_hash = short_hash(&source.to_string_lossy());
    let id = format!("{}_{}", timestamp_micros, path_hash);

    let original_name = source
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "unknown".to_string());
    let safe_name = sanitize_filename(&original_name);
    let dest_filename = format!("{}_{}", id, safe_name);

    let date_folder = now.format("%Y-%m-%d").to_string();
    let quarantine_dir = quarantine_base_dir()?.join(&date_folder);
    fs::create_dir_all(&quarantine_dir)
        .map_err(|e| format!("Failed to create quarantine directory: {}", e))?;

    let dest_path = quarantine_dir.join(&dest_filename);

    // Move (or copy+delete for cross-drive)
    if let Err(rename_err) = fs::rename(source, &dest_path) {
        // Cross-drive fallback
        fs::copy(source, &dest_path).map_err(|e| {
            format!(
                "Failed to quarantine (rename: {}, copy: {})",
                rename_err, e
            )
        })?;
        fs::remove_file(source).map_err(|e| {
            // If we can't remove the source, try to back out by removing the copy
            let _ = fs::remove_file(&dest_path);
            format!("Failed to remove source after copy: {}", e)
        })?;
    }

    let quarantined_at = now.to_rfc3339();
    let expires_at = (now + chrono::Duration::days(RETENTION_DAYS)).to_rfc3339();

    let entry = QuarantineEntry {
        id: id.clone(),
        original_path: source.to_string_lossy().to_string(),
        quarantine_path: dest_path.to_string_lossy().to_string(),
        original_name,
        size_bytes,
        category: category.to_string(),
        quarantined_at,
        expires_at,
    };

    // Append to index atomically-ish
    let mut index = load_index();
    index.entries.push(entry.clone());
    save_index(&index)?;

    Ok(entry)
}

/// List every entry currently in quarantine, sorted newest-first.
pub fn list_quarantine() -> Vec<QuarantineEntry> {
    let mut index = load_index();
    // Filter out orphaned entries (file missing on disk)
    index.entries.retain(|e| Path::new(&e.quarantine_path).exists());
    index
        .entries
        .sort_by(|a, b| b.quarantined_at.cmp(&a.quarantined_at));
    index.entries
}

/// Statistics about what's currently in quarantine.
pub fn get_quarantine_stats() -> QuarantineStats {
    let entries = list_quarantine();
    let total_entries = entries.len();
    let total_bytes: u64 = entries.iter().map(|e| e.size_bytes).sum();

    let oldest = entries
        .iter()
        .map(|e| e.quarantined_at.clone())
        .min();

    let next_auto_purge_at = oldest.as_ref().and_then(|ts| {
        chrono::DateTime::parse_from_rfc3339(ts).ok().map(|dt| {
            let purge_time = dt + chrono::Duration::days(RETENTION_DAYS);
            purge_time.to_rfc3339()
        })
    });

    // Group by category
    let mut cat_map: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for e in &entries {
        *cat_map.entry(e.category.clone()).or_insert(0) += 1;
    }
    let categories: Vec<(String, usize)> = cat_map.into_iter().collect();

    // Group by date
    let mut date_map: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for e in &entries {
        let date = e.quarantined_at.split('T').next().unwrap_or("unknown").to_string();
        *date_map.entry(date).or_insert(0) += 1;
    }
    let mut by_date: Vec<(String, usize)> = date_map.into_iter().collect();
    by_date.sort_by(|a, b| b.0.cmp(&a.0)); // newest first

    QuarantineStats {
        total_entries,
        total_bytes,
        oldest_quarantined_at: oldest,
        next_auto_purge_at,
        categories,
        by_date,
    }
}

/// Restore a single quarantined file back to its original location.
/// Fails if something already exists at the original path (so we never
/// silently overwrite a user's newer file).
pub fn restore_entry(id: &str) -> RestoreResult {
    let mut index = load_index();
    let entry_pos = index.entries.iter().position(|e| e.id == id);

    let Some(pos) = entry_pos else {
        return RestoreResult {
            id: id.to_string(),
            original_path: String::new(),
            success: false,
            message: "Entry not found in quarantine index".to_string(),
        };
    };

    let entry = index.entries[pos].clone();
    let original = Path::new(&entry.original_path);
    let quarantine_path = Path::new(&entry.quarantine_path);

    // Never silently overwrite an existing file
    if original.exists() {
        return RestoreResult {
            id: entry.id.clone(),
            original_path: entry.original_path.clone(),
            success: false,
            message: format!(
                "A file already exists at the original location. Move or rename it first: {}",
                entry.original_path
            ),
        };
    }

    // Ensure parent directory exists
    if let Some(parent) = original.parent() {
        if let Err(e) = fs::create_dir_all(parent) {
            return RestoreResult {
                id: entry.id.clone(),
                original_path: entry.original_path.clone(),
                success: false,
                message: format!("Could not create parent directory: {}", e),
            };
        }
    }

    // Move back (with cross-drive fallback)
    if let Err(rename_err) = fs::rename(quarantine_path, original) {
        if let Err(copy_err) = fs::copy(quarantine_path, original) {
            return RestoreResult {
                id: entry.id.clone(),
                original_path: entry.original_path.clone(),
                success: false,
                message: format!(
                    "Failed to restore (rename: {}, copy: {})",
                    rename_err, copy_err
                ),
            };
        }
        let _ = fs::remove_file(quarantine_path);
    }

    // Remove from index
    index.entries.remove(pos);
    if let Err(e) = save_index(&index) {
        return RestoreResult {
            id: entry.id.clone(),
            original_path: entry.original_path.clone(),
            success: true,
            message: format!("Restored, but index update failed: {}", e),
        };
    }

    RestoreResult {
        id: entry.id.clone(),
        original_path: entry.original_path.clone(),
        success: true,
        message: "Restored to original location".to_string(),
    }
}

/// Permanently delete a single quarantined file (user-initiated purge).
pub fn purge_entry(id: &str) -> Result<(), String> {
    let mut index = load_index();
    let pos = index
        .entries
        .iter()
        .position(|e| e.id == id)
        .ok_or_else(|| "Entry not found".to_string())?;

    let entry = index.entries[pos].clone();
    let path = Path::new(&entry.quarantine_path);
    if path.exists() {
        fs::remove_file(path).map_err(|e| format!("Failed to delete: {}", e))?;
    }

    index.entries.remove(pos);
    save_index(&index)?;
    Ok(())
}

/// Permanently delete ALL quarantined files (explicit "empty quarantine").
pub fn purge_all() -> PurgeResult {
    let mut index = load_index();
    let mut total_purged = 0u32;
    let mut bytes_freed = 0u64;
    let mut errors = Vec::new();

    for entry in &index.entries {
        let path = Path::new(&entry.quarantine_path);
        if path.exists() {
            match fs::remove_file(path) {
                Ok(_) => {
                    total_purged += 1;
                    bytes_freed += entry.size_bytes;
                }
                Err(e) => errors.push(format!("{}: {}", entry.original_name, e)),
            }
        }
    }

    index.entries.clear();
    if let Err(e) = save_index(&index) {
        errors.push(format!("Index save failed: {}", e));
    }

    // Clean up empty date folders
    if let Ok(base) = quarantine_base_dir() {
        if let Ok(entries) = fs::read_dir(&base) {
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.is_dir() {
                    if fs::read_dir(&path).map(|i| i.count()).unwrap_or(1) == 0 {
                        let _ = fs::remove_dir(&path);
                    }
                }
            }
        }
    }

    PurgeResult {
        total_purged,
        bytes_freed,
        errors,
    }
}

/// Auto-purge any entries older than RETENTION_DAYS. Called on app startup
/// and after every quarantine operation to keep the storage bounded.
pub fn purge_expired() -> PurgeResult {
    let mut index = load_index();
    let now = chrono::Local::now();
    let mut total_purged = 0u32;
    let mut bytes_freed = 0u64;
    let mut errors = Vec::new();

    let mut to_remove = Vec::new();
    for (i, entry) in index.entries.iter().enumerate() {
        if let Ok(expires) = chrono::DateTime::parse_from_rfc3339(&entry.expires_at) {
            if now > expires {
                let path = Path::new(&entry.quarantine_path);
                if path.exists() {
                    match fs::remove_file(path) {
                        Ok(_) => {
                            total_purged += 1;
                            bytes_freed += entry.size_bytes;
                            to_remove.push(i);
                        }
                        Err(e) => {
                            errors.push(format!("{}: {}", entry.original_name, e));
                        }
                    }
                } else {
                    // File already missing — still remove from index
                    to_remove.push(i);
                }
            }
        }
    }

    // Remove in reverse order so indices stay valid
    for &i in to_remove.iter().rev() {
        index.entries.remove(i);
    }

    if let Err(e) = save_index(&index) {
        errors.push(format!("Index save failed: {}", e));
    }

    PurgeResult {
        total_purged,
        bytes_freed,
        errors,
    }
}

// ── Internal helpers ──────────────────────────────────────────────

fn quarantine_base_dir() -> Result<PathBuf, String> {
    let base = dirs::config_dir()
        .ok_or_else(|| "Cannot resolve config directory".to_string())?
        .join("osok-sentinel")
        .join("quarantine");
    Ok(base)
}

fn index_path() -> Result<PathBuf, String> {
    Ok(quarantine_base_dir()?.join("index.json"))
}

fn load_index() -> QuarantineIndex {
    let Ok(path) = index_path() else {
        return QuarantineIndex::default();
    };
    if !path.exists() {
        return QuarantineIndex::default();
    }
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_index(index: &QuarantineIndex) -> Result<(), String> {
    let base = quarantine_base_dir()?;
    fs::create_dir_all(&base).map_err(|e| format!("Failed to create quarantine dir: {}", e))?;
    let path = index_path()?;
    let json = serde_json::to_string_pretty(index)
        .map_err(|e| format!("Failed to serialize index: {}", e))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write index: {}", e))?;
    Ok(())
}

fn short_hash(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let digest = hasher.finalize();
    hex::encode(&digest[..4]) // 8-char hex prefix
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .take(100) // limit length
        .collect()
}
