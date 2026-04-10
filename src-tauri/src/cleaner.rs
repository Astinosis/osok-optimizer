// System Cleaner — moves junk files into Quarantine instead of
// permanently deleting them. Files live in quarantine for 30 days
// before being auto-purged. Users can restore anything at any time
// from the Quarantine page.
//
// This module is intentionally thin: it's a wrapper around
// quarantine::quarantine_file that adds a second layer of path-safety
// checks (is_protected_path) so we can never accidentally touch
// system-critical files even if a bug in the scanner surfaces them.

use crate::quarantine;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize, Clone)]
pub struct CleanResult {
    pub category: String,
    pub files_quarantined: u32,
    pub bytes_quarantined: u64,
    pub errors: Vec<String>,
    pub skipped_protected: u32,
}

#[derive(Debug, Serialize, Clone)]
pub struct CleanSummary {
    pub results: Vec<CleanResult>,
    pub total_files_quarantined: u32,
    pub total_bytes_quarantined: u64,
    pub total_errors: u32,
    pub total_skipped: u32,
    pub quarantine_location: String,
}

pub fn quarantine_file_list(paths: &[String], category: &str) -> CleanResult {
    let mut files_quarantined: u32 = 0;
    let mut bytes_quarantined: u64 = 0;
    let mut errors = Vec::new();
    let mut skipped_protected: u32 = 0;

    for path_str in paths {
        let path = Path::new(path_str);
        if !path.exists() {
            // Not an error — file may have been cleaned up by another process
            continue;
        }

        // Hard safety net — second layer of "never touch this"
        if is_protected_path(path) {
            skipped_protected += 1;
            continue;
        }

        match quarantine::quarantine_file(path, category) {
            Ok(entry) => {
                files_quarantined += 1;
                bytes_quarantined += entry.size_bytes;
            }
            Err(e) => {
                errors.push(format!("{}: {}", path_str, e));
            }
        }
    }

    CleanResult {
        category: category.to_string(),
        files_quarantined,
        bytes_quarantined,
        errors,
        skipped_protected,
    }
}

pub fn clean_by_categories(
    temp_paths: &[String],
    cache_paths: &[String],
    log_paths: &[String],
    crash_paths: &[String],
    thumb_paths: &[String],
) -> CleanSummary {
    let mut results = Vec::new();

    if !temp_paths.is_empty() {
        results.push(quarantine_file_list(temp_paths, "temp"));
    }
    if !cache_paths.is_empty() {
        results.push(quarantine_file_list(cache_paths, "browser_cache"));
    }
    if !log_paths.is_empty() {
        results.push(quarantine_file_list(log_paths, "logs"));
    }
    if !crash_paths.is_empty() {
        results.push(quarantine_file_list(crash_paths, "crash_dumps"));
    }
    if !thumb_paths.is_empty() {
        results.push(quarantine_file_list(thumb_paths, "thumbnails"));
    }

    let total_files_quarantined = results.iter().map(|r| r.files_quarantined).sum();
    let total_bytes_quarantined = results.iter().map(|r| r.bytes_quarantined).sum();
    let total_errors: u32 = results.iter().map(|r| r.errors.len() as u32).sum();
    let total_skipped = results.iter().map(|r| r.skipped_protected).sum();

    // Run an expired-entry purge opportunistically so storage stays bounded
    let _ = quarantine::purge_expired();

    let quarantine_location = dirs::config_dir()
        .map(|p| {
            p.join("osok-sentinel")
                .join("quarantine")
                .to_string_lossy()
                .to_string()
        })
        .unwrap_or_else(|| "<unknown>".to_string());

    CleanSummary {
        results,
        total_files_quarantined,
        total_bytes_quarantined,
        total_errors,
        total_skipped,
        quarantine_location,
    }
}

/// Second layer of safety. Even if a scanner bug surfaces a system path,
/// is_protected_path will refuse to touch it. The scanners already skip
/// most of these, but belt-and-suspenders is the right call when the
/// downside is an unbootable Windows install.
fn is_protected_path(path: &Path) -> bool {
    let path_str = path.to_string_lossy().to_lowercase();

    // Never touch anything under these directories
    let protected_patterns = [
        "windows\\system32",
        "windows\\syswow64",
        "windows\\winsxs",
        "windows\\drivers",
        "windows\\fonts",
        "windows\\inf",
        "windows\\boot",
        "windows\\servicing",
        "windows\\appcompat",
        "program files\\",
        "program files (x86)\\",
        "programdata\\microsoft\\windows",
        "\\boot\\",
        "\\efi\\",
        "\\recovery\\",
        "\\$recycle.bin\\",
        "/usr/bin/",
        "/usr/lib/",
        "/usr/sbin/",
        "/bin/",
        "/sbin/",
        "/system/",
        "/applications/",
        "/library/",
    ];

    for pattern in &protected_patterns {
        if path_str.contains(pattern) {
            return true;
        }
    }

    // Never touch these file types even in a user directory
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        let dangerous_exts = [
            "exe", "dll", "sys", "drv", "msi", "inf", "cat", "mui", "reg",
        ];
        if dangerous_exts.iter().any(|e| ext.eq_ignore_ascii_case(e)) {
            return true;
        }
    }

    false
}
