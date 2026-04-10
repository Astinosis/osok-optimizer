use serde::Serialize;
use std::path::PathBuf;
use sysinfo::System;
use walkdir::WalkDir;

#[derive(Debug, Serialize, Clone)]
pub struct SystemInfo {
    pub cpu_name: String,
    pub cpu_usage: f32,
    pub cpu_cores: usize,
    pub total_memory_mb: u64,
    pub used_memory_mb: u64,
    pub memory_percent: f32,
    pub total_disk_gb: f64,
    pub used_disk_gb: f64,
    pub free_disk_gb: f64,
    pub disk_percent: f32,
    pub uptime_seconds: u64,
    pub os_name: String,
    pub os_version: String,
    pub hostname: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct JunkFile {
    pub path: String,
    pub size_bytes: u64,
    pub category: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct JunkScanResult {
    pub temp_files: Vec<JunkFile>,
    pub browser_cache: Vec<JunkFile>,
    pub log_files: Vec<JunkFile>,
    pub crash_dumps: Vec<JunkFile>,
    pub thumbnails: Vec<JunkFile>,
    pub total_size_bytes: u64,
}

#[derive(Debug, Serialize, Clone)]
pub struct LargeFile {
    pub path: String,
    pub size_bytes: u64,
    pub size_display: String,
    pub modified: String,
}

pub fn get_system_info() -> SystemInfo {
    let mut sys = System::new_all();
    sys.refresh_all();

    let cpu_name = sys
        .cpus()
        .first()
        .map(|c| c.brand().to_string())
        .unwrap_or_else(|| "Unknown".to_string());

    let cpu_usage = sys.global_cpu_usage();
    let cpu_cores = sys.cpus().len();

    let total_memory_mb = sys.total_memory() / 1024 / 1024;
    let used_memory_mb = sys.used_memory() / 1024 / 1024;
    let memory_percent = if total_memory_mb > 0 {
        (used_memory_mb as f32 / total_memory_mb as f32) * 100.0
    } else {
        0.0
    };

    let mut total_disk: u64 = 0;
    let mut free_disk: u64 = 0;
    let disks = sysinfo::Disks::new_with_refreshed_list();
    for disk in disks.list() {
        total_disk += disk.total_space();
        free_disk += disk.available_space();
    }
    let used_disk = total_disk - free_disk;
    let total_disk_gb = total_disk as f64 / 1_073_741_824.0;
    let used_disk_gb = used_disk as f64 / 1_073_741_824.0;
    let free_disk_gb = free_disk as f64 / 1_073_741_824.0;
    let disk_percent = if total_disk > 0 {
        (used_disk as f32 / total_disk as f32) * 100.0
    } else {
        0.0
    };

    let uptime_seconds = System::uptime();
    let os_name = System::name().unwrap_or_else(|| "Unknown".to_string());
    let os_version = System::os_version().unwrap_or_else(|| "Unknown".to_string());
    let hostname = System::host_name().unwrap_or_else(|| "Unknown".to_string());

    SystemInfo {
        cpu_name,
        cpu_usage,
        cpu_cores,
        total_memory_mb,
        used_memory_mb,
        memory_percent,
        total_disk_gb,
        used_disk_gb,
        free_disk_gb,
        disk_percent,
        uptime_seconds,
        os_name,
        os_version,
        hostname,
    }
}

fn scan_directory(dir: &str, category: &str, extensions: Option<&[&str]>) -> Vec<JunkFile> {
    let mut files = Vec::new();
    let path = PathBuf::from(dir);
    if !path.exists() {
        return files;
    }

    for entry in WalkDir::new(dir).max_depth(5).into_iter().filter_map(|e| e.ok()) {
        if entry.file_type().is_file() {
            let file_path = entry.path();
            let matches = match extensions {
                Some(exts) => file_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| exts.iter().any(|ext| e.eq_ignore_ascii_case(ext)))
                    .unwrap_or(false),
                None => true,
            };

            if matches {
                if let Ok(metadata) = entry.metadata() {
                    files.push(JunkFile {
                        path: file_path.to_string_lossy().to_string(),
                        size_bytes: metadata.len(),
                        category: category.to_string(),
                    });
                }
            }
        }
    }
    files
}

pub fn scan_junk_files() -> JunkScanResult {
    let mut temp_files = Vec::new();
    let mut browser_cache = Vec::new();
    let mut log_files = Vec::new();
    let mut crash_dumps = Vec::new();
    let mut thumbnails = Vec::new();

    // Temp directories
    #[cfg(target_os = "windows")]
    {
        if let Ok(temp) = std::env::var("TEMP") {
            temp_files.extend(scan_directory(&temp, "temp", None));
        }
        if let Ok(tmp) = std::env::var("TMP") {
            temp_files.extend(scan_directory(&tmp, "temp", None));
        }
        temp_files.extend(scan_directory("C:\\Windows\\Temp", "temp", None));
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = dirs_home() {
            temp_files.extend(scan_directory(
                &format!("{}/Library/Caches", home),
                "temp",
                None,
            ));
        }
        temp_files.extend(scan_directory("/tmp", "temp", None));
        temp_files.extend(scan_directory("/private/var/folders", "temp", None));
    }

    #[cfg(target_os = "linux")]
    {
        temp_files.extend(scan_directory("/tmp", "temp", None));
        temp_files.extend(scan_directory("/var/tmp", "temp", None));
        if let Some(home) = dirs_home() {
            temp_files.extend(scan_directory(
                &format!("{}/.cache", home),
                "temp",
                None,
            ));
        }
    }

    // Browser cache
    if let Some(home) = dirs_home() {
        #[cfg(target_os = "windows")]
        {
            let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
            browser_cache.extend(scan_directory(
                &format!("{}\\Google\\Chrome\\User Data\\Default\\Cache", local),
                "browser_cache",
                None,
            ));
            browser_cache.extend(scan_directory(
                &format!("{}\\Mozilla\\Firefox\\Profiles", local),
                "browser_cache",
                Some(&["cache", "cache2"]),
            ));
            browser_cache.extend(scan_directory(
                &format!("{}\\Microsoft\\Edge\\User Data\\Default\\Cache", local),
                "browser_cache",
                None,
            ));
        }

        #[cfg(target_os = "macos")]
        {
            browser_cache.extend(scan_directory(
                &format!("{}/Library/Caches/Google/Chrome", home),
                "browser_cache",
                None,
            ));
            browser_cache.extend(scan_directory(
                &format!("{}/Library/Caches/Firefox", home),
                "browser_cache",
                None,
            ));
        }

        #[cfg(target_os = "linux")]
        {
            browser_cache.extend(scan_directory(
                &format!("{}/.cache/google-chrome", home),
                "browser_cache",
                None,
            ));
            browser_cache.extend(scan_directory(
                &format!("{}/.cache/mozilla/firefox", home),
                "browser_cache",
                None,
            ));
            browser_cache.extend(scan_directory(
                &format!("{}/.cache/microsoft-edge", home),
                "browser_cache",
                None,
            ));
        }

        let _ = home; // suppress unused warning on some platforms
    }

    // Log files
    #[cfg(target_os = "windows")]
    {
        log_files.extend(scan_directory("C:\\Windows\\Logs", "logs", Some(&["log", "etl"])));
        log_files.extend(scan_directory(
            "C:\\Windows\\System32\\LogFiles",
            "logs",
            Some(&["log"]),
        ));
    }

    #[cfg(target_os = "linux")]
    {
        log_files.extend(scan_directory("/var/log", "logs", Some(&["log", "gz", "old"])));
    }

    #[cfg(target_os = "macos")]
    {
        log_files.extend(scan_directory("/var/log", "logs", Some(&["log", "gz"])));
        if let Some(home) = dirs_home() {
            log_files.extend(scan_directory(
                &format!("{}/Library/Logs", home),
                "logs",
                Some(&["log"]),
            ));
        }
    }

    // Crash dumps
    #[cfg(target_os = "windows")]
    {
        crash_dumps.extend(scan_directory(
            "C:\\Windows\\Minidump",
            "crash_dumps",
            Some(&["dmp"]),
        ));
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            crash_dumps.extend(scan_directory(
                &format!("{}\\CrashDumps", local),
                "crash_dumps",
                Some(&["dmp"]),
            ));
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = dirs_home() {
            crash_dumps.extend(scan_directory(
                &format!("{}/Library/Logs/DiagnosticReports", home),
                "crash_dumps",
                Some(&["crash", "ips"]),
            ));
        }
    }

    #[cfg(target_os = "linux")]
    {
        crash_dumps.extend(scan_directory(
            "/var/crash",
            "crash_dumps",
            Some(&["crash"]),
        ));
    }

    // Thumbnails
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            thumbnails.extend(scan_directory(
                &format!("{}\\Microsoft\\Windows\\Explorer", local),
                "thumbnails",
                Some(&["db"]),
            ));
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(home) = dirs_home() {
            thumbnails.extend(scan_directory(
                &format!("{}/.cache/thumbnails", home),
                "thumbnails",
                None,
            ));
        }
    }

    let total_size_bytes = temp_files.iter().map(|f| f.size_bytes).sum::<u64>()
        + browser_cache.iter().map(|f| f.size_bytes).sum::<u64>()
        + log_files.iter().map(|f| f.size_bytes).sum::<u64>()
        + crash_dumps.iter().map(|f| f.size_bytes).sum::<u64>()
        + thumbnails.iter().map(|f| f.size_bytes).sum::<u64>();

    JunkScanResult {
        temp_files,
        browser_cache,
        log_files,
        crash_dumps,
        thumbnails,
        total_size_bytes,
    }
}

pub fn find_large_files(root: &str, min_size_mb: u64) -> Vec<LargeFile> {
    let min_bytes = min_size_mb * 1024 * 1024;
    let mut large_files = Vec::new();

    for entry in WalkDir::new(root)
        .max_depth(6)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.file_type().is_file() {
            if let Ok(metadata) = entry.metadata() {
                if metadata.len() >= min_bytes {
                    let modified = metadata
                        .modified()
                        .ok()
                        .and_then(|t| {
                            let datetime: chrono::DateTime<chrono::Local> = t.into();
                            Some(datetime.format("%Y-%m-%d %H:%M").to_string())
                        })
                        .unwrap_or_else(|| "Unknown".to_string());

                    large_files.push(LargeFile {
                        path: entry.path().to_string_lossy().to_string(),
                        size_bytes: metadata.len(),
                        size_display: format_size(metadata.len()),
                        modified,
                    });
                }
            }
        }
    }

    large_files.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    large_files.truncate(100);
    large_files
}

fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.2} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

fn dirs_home() -> Option<String> {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .ok()
}
