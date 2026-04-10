// Duplicate File Finder — finds byte-identical files in a given
// directory tree so the user can reclaim disk space.
//
// Algorithm:
//   1. Walk the directory tree (capped by max_depth to avoid symlink
//      loops and runaway scans).
//   2. Group files by size — two files with different sizes can never
//      be duplicates, so we can skip computing hashes for unique sizes.
//   3. For each size group with >1 file:
//      a. First pass: hash the first 4KB of each file (quick fingerprint).
//      b. Group by first-bytes hash.
//      c. For groups where the first-bytes hash matches, compute the
//         FULL SHA-256 and group by that.
//   4. Return the groups where file_count > 1.
//
// The two-pass approach avoids doing a full hash of every file when
// most same-size files aren't actually duplicates (common case).
//
// Safety: duplicates are NOT deleted. The UI lets the user pick which
// duplicates to remove, and every removal goes through the existing
// quarantine module so nothing is lost irrecoverably.

use crate::quarantine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const FIRST_BYTES_SIZE: usize = 4096;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateFile {
    pub path: String,
    pub name: String,
    pub parent_dir: String,
    pub modified: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub id: String,
    pub size_bytes: u64,
    pub file_count: usize,
    pub wasted_bytes: u64,
    pub sha256: String,
    pub files: Vec<DuplicateFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateScanResult {
    pub scanned_at: String,
    pub root_path: String,
    pub files_scanned: usize,
    pub files_hashed: usize,
    pub total_groups: usize,
    pub total_duplicate_files: usize,
    pub total_wasted_bytes: u64,
    pub groups: Vec<DuplicateGroup>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateCleanResult {
    pub files_quarantined: u32,
    pub files_failed: u32,
    pub bytes_freed: u64,
    pub errors: Vec<String>,
}

// ── Public API ────────────────────────────────────────────────────

pub fn scan_duplicates(root: &str, min_size_kb: u64) -> DuplicateScanResult {
    let root_path = PathBuf::from(root);
    let min_size = min_size_kb * 1024;

    let mut files_scanned = 0usize;
    let mut files_hashed = 0usize;

    // Phase 1: group all files by size
    let mut by_size: HashMap<u64, Vec<PathBuf>> = HashMap::new();

    for entry in WalkDir::new(&root_path)
        .follow_links(false)
        .max_depth(8)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let size = metadata.len();
        if size < min_size {
            continue;
        }
        files_scanned += 1;
        by_size.entry(size).or_default().push(entry.path().to_path_buf());
    }

    // Phase 2: for each size group with >1 file, compute first-bytes hash
    let mut by_first_bytes: HashMap<(u64, String), Vec<PathBuf>> = HashMap::new();

    for (size, paths) in by_size {
        if paths.len() < 2 {
            continue;
        }
        for path in paths {
            if let Some(fb_hash) = hash_first_bytes(&path) {
                files_hashed += 1;
                by_first_bytes
                    .entry((size, fb_hash))
                    .or_default()
                    .push(path);
            }
        }
    }

    // Phase 3: for each (size + first_bytes) group with >1 file, compute full SHA-256
    let mut by_full_hash: HashMap<String, Vec<PathBuf>> = HashMap::new();
    let mut full_hash_sizes: HashMap<String, u64> = HashMap::new();

    for ((size, _fb), paths) in by_first_bytes {
        if paths.len() < 2 {
            continue;
        }
        for path in paths {
            if let Some(full) = hash_full(&path) {
                full_hash_sizes.insert(full.clone(), size);
                by_full_hash.entry(full).or_default().push(path);
            }
        }
    }

    // Phase 4: build groups where count > 1
    let mut groups: Vec<DuplicateGroup> = Vec::new();

    for (hash, paths) in by_full_hash {
        if paths.len() < 2 {
            continue;
        }
        let size = full_hash_sizes.get(&hash).copied().unwrap_or(0);
        let file_count = paths.len();
        let wasted_bytes = size * (file_count as u64 - 1);

        let files: Vec<DuplicateFile> = paths
            .iter()
            .map(|p| DuplicateFile {
                path: p.to_string_lossy().to_string(),
                name: p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                parent_dir: p
                    .parent()
                    .map(|pp| pp.to_string_lossy().to_string())
                    .unwrap_or_default(),
                modified: p
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| {
                        let dt: chrono::DateTime<chrono::Local> = t.into();
                        Some(dt.format("%Y-%m-%d %H:%M").to_string())
                    })
                    .unwrap_or_else(|| "Unknown".to_string()),
            })
            .collect();

        groups.push(DuplicateGroup {
            id: format!("dup_{}", &hash[..16]),
            size_bytes: size,
            file_count,
            wasted_bytes,
            sha256: hash,
            files,
        });
    }

    // Sort groups by wasted bytes descending — biggest wins first
    groups.sort_by(|a, b| b.wasted_bytes.cmp(&a.wasted_bytes));

    let total_groups = groups.len();
    let total_duplicate_files = groups.iter().map(|g| g.file_count).sum();
    let total_wasted_bytes = groups.iter().map(|g| g.wasted_bytes).sum();

    DuplicateScanResult {
        scanned_at: chrono::Local::now()
            .format("%Y-%m-%d %H:%M:%S")
            .to_string(),
        root_path: root.to_string(),
        files_scanned,
        files_hashed,
        total_groups,
        total_duplicate_files,
        total_wasted_bytes,
        groups,
    }
}

pub fn quarantine_duplicates(paths: Vec<String>) -> DuplicateCleanResult {
    let mut files_quarantined = 0u32;
    let mut files_failed = 0u32;
    let mut bytes_freed = 0u64;
    let mut errors = Vec::new();

    for path_str in paths {
        let path = Path::new(&path_str);
        if !path.exists() || !path.is_file() {
            continue;
        }

        let size = path.metadata().map(|m| m.len()).unwrap_or(0);
        match quarantine::quarantine_file(path, "duplicate") {
            Ok(_) => {
                files_quarantined += 1;
                bytes_freed += size;
            }
            Err(e) => {
                files_failed += 1;
                errors.push(format!("{}: {}", path_str, e));
            }
        }
    }

    DuplicateCleanResult {
        files_quarantined,
        files_failed,
        bytes_freed,
        errors,
    }
}

// ── Hashing helpers ──────────────────────────────────────────────

fn hash_first_bytes(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut buf = [0u8; FIRST_BYTES_SIZE];
    let n = file.read(&mut buf).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(&buf[..n]);
    Some(hex::encode(hasher.finalize()))
}

fn hash_full(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hex::encode(hasher.finalize()))
}
