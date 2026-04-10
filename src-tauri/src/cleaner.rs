use serde::Serialize;
use std::fs;
use std::path::Path;

#[derive(Debug, Serialize, Clone)]
pub struct CleanResult {
    pub category: String,
    pub files_deleted: u32,
    pub bytes_freed: u64,
    pub errors: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct CleanSummary {
    pub results: Vec<CleanResult>,
    pub total_files_deleted: u32,
    pub total_bytes_freed: u64,
    pub total_errors: u32,
}

pub fn clean_files(paths: &[String], category: &str) -> CleanResult {
    let mut files_deleted: u32 = 0;
    let mut bytes_freed: u64 = 0;
    let mut errors = Vec::new();

    for path_str in paths {
        let path = Path::new(path_str);
        if !path.exists() {
            continue;
        }

        // Safety: skip system-critical files
        if is_protected_path(path) {
            errors.push(format!("Skipped protected path: {}", path_str));
            continue;
        }

        match fs::metadata(path) {
            Ok(metadata) => {
                let size = metadata.len();
                match fs::remove_file(path) {
                    Ok(_) => {
                        files_deleted += 1;
                        bytes_freed += size;
                    }
                    Err(e) => {
                        errors.push(format!("Failed to delete {}: {}", path_str, e));
                    }
                }
            }
            Err(e) => {
                errors.push(format!("Cannot read {}: {}", path_str, e));
            }
        }
    }

    CleanResult {
        category: category.to_string(),
        files_deleted,
        bytes_freed,
        errors,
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
        results.push(clean_files(temp_paths, "temp"));
    }
    if !cache_paths.is_empty() {
        results.push(clean_files(cache_paths, "browser_cache"));
    }
    if !log_paths.is_empty() {
        results.push(clean_files(log_paths, "logs"));
    }
    if !crash_paths.is_empty() {
        results.push(clean_files(crash_paths, "crash_dumps"));
    }
    if !thumb_paths.is_empty() {
        results.push(clean_files(thumb_paths, "thumbnails"));
    }

    let total_files_deleted = results.iter().map(|r| r.files_deleted).sum();
    let total_bytes_freed = results.iter().map(|r| r.bytes_freed).sum();
    let total_errors = results.iter().map(|r| r.errors.len() as u32).sum();

    CleanSummary {
        results,
        total_files_deleted,
        total_bytes_freed,
        total_errors,
    }
}

fn is_protected_path(path: &Path) -> bool {
    let path_str = path.to_string_lossy().to_lowercase();

    // Never delete system-critical files
    let protected_patterns = [
        "windows\\system32",
        "windows\\syswow64",
        "program files",
        "/usr/bin",
        "/usr/lib",
        "/usr/sbin",
        "/bin",
        "/sbin",
        "/system",
        "/applications",
        "\\windows\\winsxs",
    ];

    for pattern in &protected_patterns {
        if path_str.contains(pattern) {
            return true;
        }
    }

    // Never delete DLLs, executables, or system files
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        let dangerous_exts = ["exe", "dll", "sys", "drv", "msi", "inf"];
        if dangerous_exts.iter().any(|e| ext.eq_ignore_ascii_case(e)) {
            return true;
        }
    }

    false
}
