// Disk Space Analyzer — interactive directory drill-down showing
// where disk space is actually being consumed.
//
// Design choice: instead of a full recursive scan up-front (which is
// slow for large drives and produces overwhelming output), we scan
// ONE level at a time. The user clicks into a directory and we
// compute that one directory's children and their total sizes.
//
// For each child directory, we DO recursively sum its total size —
// that's what makes the list useful ("this folder contains 12 GB").
// But we don't persist the recursive breakdown; we re-scan when
// the user drills in. Caching is future work.
//
// This approach is fast enough for interactive use on directories
// with up to ~50 immediate children, each containing thousands of
// files underneath. For truly huge directories (system32, winsxs)
// we cap the recursive walk at reasonable depths.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const MAX_RECURSION_DEPTH: usize = 10;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirectoryEntry {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub is_directory: bool,
    pub file_count: u64,      // files inside (recursive) if dir, 1 if file
    pub subdir_count: u64,    // nested subdirs if dir, 0 if file
    pub percent_of_parent: f64,
    pub is_system: bool,      // warn the user this is a protected location
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskAnalysis {
    pub path: String,
    pub display_name: String,
    pub parent_path: Option<String>,
    pub total_size: u64,
    pub total_files: u64,
    pub total_subdirs: u64,
    pub children: Vec<DirectoryEntry>,
    pub scan_time_ms: u64,
    pub truncated: bool, // did we stop early due to depth limit?
    pub breadcrumbs: Vec<Breadcrumb>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Breadcrumb {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriveInfo {
    pub mount_point: String,
    pub name: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub percent_used: f64,
    pub file_system: String,
    pub is_removable: bool,
}

// ── Public API ────────────────────────────────────────────────────

pub fn list_drives() -> Vec<DriveInfo> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let mut result = Vec::new();

    for disk in disks.list() {
        let total = disk.total_space();
        let avail = disk.available_space();
        let used = total.saturating_sub(avail);
        let percent_used = if total > 0 {
            (used as f64 / total as f64) * 100.0
        } else {
            0.0
        };

        result.push(DriveInfo {
            mount_point: disk.mount_point().to_string_lossy().to_string(),
            name: disk.name().to_string_lossy().to_string(),
            total_bytes: total,
            available_bytes: avail,
            used_bytes: used,
            percent_used,
            file_system: disk.file_system().to_string_lossy().to_string(),
            is_removable: disk.is_removable(),
        });
    }

    result.sort_by(|a, b| a.mount_point.cmp(&b.mount_point));
    result
}

pub fn analyze_directory(path: &str) -> Result<DiskAnalysis, String> {
    let start = std::time::Instant::now();
    let root = PathBuf::from(path);

    if !root.exists() {
        return Err(format!("Path does not exist: {}", path));
    }
    if !root.is_dir() {
        return Err(format!("Not a directory: {}", path));
    }

    // Enumerate immediate children
    let mut entries: Vec<(PathBuf, bool)> = Vec::new();
    match std::fs::read_dir(&root) {
        Ok(iter) => {
            for entry in iter.filter_map(|e| e.ok()) {
                let p = entry.path();
                let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                // Skip symlinks to avoid cycles
                if entry.file_type().map(|t| t.is_symlink()).unwrap_or(false) {
                    continue;
                }
                entries.push((p, is_dir));
            }
        }
        Err(e) => {
            return Err(format!("Cannot read directory: {}", e));
        }
    }

    let mut children: Vec<DirectoryEntry> = Vec::new();
    let mut total_size: u64 = 0;
    let mut total_files: u64 = 0;
    let mut total_subdirs: u64 = 0;
    let mut truncated = false;

    for (child_path, is_dir) in entries {
        let name = child_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "<unknown>".to_string());

        let (size, files, subdirs, was_truncated) = if is_dir {
            let stats = compute_directory_stats(&child_path);
            total_subdirs += 1;
            if stats.truncated {
                truncated = true;
            }
            (stats.total_size, stats.file_count, stats.subdir_count, stats.truncated)
        } else {
            let sz = child_path.metadata().map(|m| m.len()).unwrap_or(0);
            total_files += 1;
            (sz, 1, 0, false)
        };

        total_size += size;

        let is_system = is_system_path(&child_path);

        children.push(DirectoryEntry {
            name,
            path: child_path.to_string_lossy().to_string(),
            size_bytes: size,
            is_directory: is_dir,
            file_count: files,
            subdir_count: subdirs,
            percent_of_parent: 0.0, // computed below
            is_system,
        });

        let _ = was_truncated;
    }

    // Compute percent of parent
    for c in &mut children {
        c.percent_of_parent = if total_size > 0 {
            (c.size_bytes as f64 / total_size as f64) * 100.0
        } else {
            0.0
        };
    }

    // Sort biggest first
    children.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));

    // Roll up files inside subdirs into total_files count too
    total_files = children.iter().map(|c| c.file_count).sum();
    total_subdirs = children.iter().map(|c| c.subdir_count).sum::<u64>()
        + children.iter().filter(|c| c.is_directory).count() as u64;

    let parent_path = root
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .filter(|s| !s.is_empty());

    let display_name = root
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| root.to_string_lossy().to_string());

    let breadcrumbs = build_breadcrumbs(&root);

    Ok(DiskAnalysis {
        path: root.to_string_lossy().to_string(),
        display_name,
        parent_path,
        total_size,
        total_files,
        total_subdirs,
        children,
        scan_time_ms: start.elapsed().as_millis() as u64,
        truncated,
        breadcrumbs,
    })
}

// ── Internal ──────────────────────────────────────────────────────

struct DirStats {
    total_size: u64,
    file_count: u64,
    subdir_count: u64,
    truncated: bool,
}

fn compute_directory_stats(dir: &Path) -> DirStats {
    let mut total_size: u64 = 0;
    let mut file_count: u64 = 0;
    let mut subdir_count: u64 = 0;
    let mut truncated = false;
    let mut seen_depth = 0usize;

    for entry in WalkDir::new(dir)
        .follow_links(false)
        .max_depth(MAX_RECURSION_DEPTH)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.depth() == MAX_RECURSION_DEPTH {
            truncated = true;
        }
        seen_depth = seen_depth.max(entry.depth());

        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                total_size += meta.len();
                file_count += 1;
            }
        } else if entry.file_type().is_dir() && entry.depth() > 0 {
            subdir_count += 1;
        }
    }

    DirStats {
        total_size,
        file_count,
        subdir_count,
        truncated,
    }
}

fn is_system_path(path: &Path) -> bool {
    let lower = path.to_string_lossy().to_lowercase();
    let system_prefixes = [
        "c:\\windows",
        "c:\\program files",
        "c:\\programdata\\microsoft",
        "c:\\$recycle.bin",
        "c:\\system volume information",
        "/proc",
        "/sys",
        "/dev",
        "/boot",
        "/system",
        "/library/system",
    ];
    system_prefixes.iter().any(|p| lower.starts_with(p))
}

fn build_breadcrumbs(path: &Path) -> Vec<Breadcrumb> {
    let mut crumbs: Vec<Breadcrumb> = Vec::new();
    let mut current = Some(path.to_path_buf());

    while let Some(p) = current {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| p.to_string_lossy().to_string());
        crumbs.push(Breadcrumb {
            name,
            path: p.to_string_lossy().to_string(),
        });
        current = p.parent().map(|pp| pp.to_path_buf());
    }

    crumbs.reverse();
    crumbs
}

// ── Top consumers across a whole drive (alternative view) ────────

/// Find the N biggest directories anywhere under root, up to max_depth.
/// Useful for "show me where my disk space actually went" queries.
pub fn find_biggest_directories(root: &str, max_depth: usize, limit: usize) -> Vec<DirectoryEntry> {
    let root_path = PathBuf::from(root);
    if !root_path.exists() {
        return Vec::new();
    }

    // Walk and accumulate sizes per directory
    let mut sizes: HashMap<PathBuf, u64> = HashMap::new();

    for entry in WalkDir::new(&root_path)
        .follow_links(false)
        .max_depth(max_depth.min(MAX_RECURSION_DEPTH))
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() {
            if let Ok(meta) = entry.metadata() {
                let size = meta.len();
                // Attribute this file's size to every ancestor directory
                let mut current = entry.path().parent();
                while let Some(ancestor) = current {
                    *sizes.entry(ancestor.to_path_buf()).or_insert(0) += size;
                    if ancestor == root_path {
                        break;
                    }
                    current = ancestor.parent();
                }
            }
        }
    }

    // Remove the root itself from the list (we want things UNDER it)
    sizes.remove(&root_path);

    let mut entries: Vec<(PathBuf, u64)> = sizes.into_iter().collect();
    entries.sort_by(|a, b| b.1.cmp(&a.1));
    entries.truncate(limit);

    let total_root_size: u64 = entries.iter().map(|(_, s)| *s).max().unwrap_or(1);

    entries
        .into_iter()
        .map(|(path, size)| {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| path.to_string_lossy().to_string());
            let percent = (size as f64 / total_root_size as f64) * 100.0;
            DirectoryEntry {
                name,
                path: path.to_string_lossy().to_string(),
                size_bytes: size,
                is_directory: true,
                file_count: 0,
                subdir_count: 0,
                percent_of_parent: percent,
                is_system: is_system_path(&path),
            }
        })
        .collect()
}
