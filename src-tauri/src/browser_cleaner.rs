// Browser Data Cleaner — moves browser history, cookies, cache, and
// tracking data to quarantine (same 30-day restore flow as System
// Cleaner). Browsers recreate clean databases on next launch.
//
// We don't edit SQLite databases directly because:
//   1. It requires a SQLite dependency and careful transaction handling
//   2. Browsers hold exclusive locks on the DBs while running
//   3. The "move file + let browser recreate" approach is bulletproof
//      and gives the same user-facing result
//
// What we clean per browser:
//   - Browsing history  (you lose history, nothing else)
//   - Cookies           (you get logged out of websites)
//   - Cache             (safe, just rebuilt on next visit)
//   - Code Cache        (Chromium JIT cache — safe)
//   - Download history  (the list, not the files)
//   - Form autofill     (you lose remembered form entries)
//   - Site settings     (you lose per-site permissions)
//   - Session storage   (temporary tab data)
//   - Local storage     (lose saved data in web apps)
//
// Every cleanable item has a user-facing "warning" string explaining
// the consequence in plain English so novices know what they're
// opting into before clicking.

use crate::quarantine;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanableItem {
    pub id: String,
    pub name: String,
    pub description: String,
    pub path: String,
    pub size_bytes: u64,
    pub item_type: String, // "file" | "directory"
    pub warning: Option<String>,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserProfile {
    pub id: String,
    pub browser: String,
    pub profile: String,
    pub is_running: bool,
    pub items: Vec<CleanableItem>,
    pub total_size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserCleanResult {
    pub items_moved: u32,
    pub items_failed: u32,
    pub bytes_quarantined: u64,
    pub errors: Vec<String>,
    pub running_browsers_detected: Vec<String>,
}

// ── Public API ────────────────────────────────────────────────────

pub fn scan_browser_data() -> Vec<BrowserProfile> {
    let mut profiles = Vec::new();
    let running = get_running_browser_names();

    // Chrome
    if let Some(base) = chromium_user_data("Google\\Chrome", "google-chrome", "Google/Chrome") {
        profiles.extend(scan_chromium_profiles(&base, "Chrome", &running));
    }

    // Edge
    if let Some(base) = chromium_user_data("Microsoft\\Edge", "microsoft-edge", "Microsoft Edge")
    {
        profiles.extend(scan_chromium_profiles(&base, "Edge", &running));
    }

    // Brave
    if let Some(base) = chromium_user_data(
        "BraveSoftware\\Brave-Browser",
        "BraveSoftware/Brave-Browser",
        "BraveSoftware/Brave-Browser",
    ) {
        profiles.extend(scan_chromium_profiles(&base, "Brave", &running));
    }

    // Firefox
    profiles.extend(scan_firefox_profiles(&running));

    profiles
}

/// Move the given paths to quarantine. Refuses to touch anything while
/// the associated browser is still running (would fail or cause DB
/// corruption).
pub fn clean_browser_items(paths: Vec<String>) -> BrowserCleanResult {
    let running = get_running_browser_names();

    let mut items_moved = 0u32;
    let mut items_failed = 0u32;
    let mut bytes_quarantined = 0u64;
    let mut errors = Vec::new();

    for path_str in paths {
        let path = Path::new(&path_str);
        if !path.exists() {
            continue;
        }

        // Check if any browser that owns this path is currently running
        let lower = path_str.to_lowercase();
        let owned_by_running = running.iter().any(|proc_name| {
            let n = proc_name.to_lowercase();
            (n.contains("chrome") && lower.contains("chrome"))
                || (n.contains("msedge") && lower.contains("edge"))
                || (n.contains("brave") && lower.contains("brave"))
                || (n.contains("firefox") && lower.contains("firefox"))
        });

        if owned_by_running {
            errors.push(format!(
                "Skipped (browser is running — close it first): {}",
                path_str
            ));
            items_failed += 1;
            continue;
        }

        // Compute size before move
        let size = if path.is_dir() {
            directory_size(path)
        } else {
            path.metadata().map(|m| m.len()).unwrap_or(0)
        };

        // Files go through quarantine::quarantine_file.
        // Directories get moved as-is (not supported by quarantine
        // directly — we copy each file inside to quarantine individually).
        if path.is_file() {
            match quarantine::quarantine_file(path, "browser_data") {
                Ok(_) => {
                    items_moved += 1;
                    bytes_quarantined += size;
                }
                Err(e) => {
                    items_failed += 1;
                    errors.push(format!("{}: {}", path_str, e));
                }
            }
        } else if path.is_dir() {
            // Quarantine every file inside, one at a time
            let mut dir_files = 0;
            let mut dir_bytes = 0;
            let mut dir_errors = Vec::new();

            let files: Vec<PathBuf> = WalkDir::new(path)
                .into_iter()
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().is_file())
                .map(|e| e.path().to_path_buf())
                .collect();

            for file in files {
                let file_size = file.metadata().map(|m| m.len()).unwrap_or(0);
                match quarantine::quarantine_file(&file, "browser_data") {
                    Ok(_) => {
                        dir_files += 1;
                        dir_bytes += file_size;
                    }
                    Err(e) => {
                        dir_errors.push(format!("{}: {}", file.display(), e));
                    }
                }
            }

            items_moved += dir_files;
            bytes_quarantined += dir_bytes;
            if !dir_errors.is_empty() {
                items_failed += dir_errors.len() as u32;
                errors.extend(dir_errors);
            }

            // Try to remove now-empty directory
            let _ = std::fs::remove_dir_all(path);
        }
    }

    BrowserCleanResult {
        items_moved,
        items_failed,
        bytes_quarantined,
        errors,
        running_browsers_detected: running,
    }
}

// ── Running browser detection ─────────────────────────────────────

fn get_running_browser_names() -> Vec<String> {
    use sysinfo::System;
    // System::new_all() already refreshes all system info including processes
    let sys = System::new_all();

    let mut names: Vec<String> = sys
        .processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_string().to_lowercase())
        .filter(|n| {
            n.contains("chrome")
                || n.contains("msedge")
                || n.contains("brave")
                || n.contains("firefox")
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

// ── Chromium scanner ──────────────────────────────────────────────

fn chromium_user_data(
    windows_rel: &str,
    linux_name: &str,
    macos_name: &str,
) -> Option<PathBuf> {
    // Suppress unused-parameter warnings for the platforms that don't
    // consume a given arg — each platform only uses one of them.
    let _ = (windows_rel, linux_name, macos_name);

    #[cfg(target_os = "windows")]
    {
        let local = std::env::var("LOCALAPPDATA").ok()?;
        let path = PathBuf::from(local).join(windows_rel).join("User Data");
        if path.exists() {
            return Some(path);
        }
        None
    }
    #[cfg(target_os = "linux")]
    {
        let home = std::env::var("HOME").ok()?;
        let path = PathBuf::from(home).join(".config").join(linux_name);
        if path.exists() {
            return Some(path);
        }
        None
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var("HOME").ok()?;
        let path = PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join(macos_name);
        if path.exists() {
            return Some(path);
        }
        None
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        let _ = (windows_rel, linux_name, macos_name);
        None
    }
}

fn scan_chromium_profiles(
    user_data: &Path,
    browser: &str,
    running: &[String],
) -> Vec<BrowserProfile> {
    let mut profiles = Vec::new();
    let Ok(entries) = std::fs::read_dir(user_data) else {
        return profiles;
    };

    let lowered_running: Vec<String> = running.iter().map(|s| s.to_lowercase()).collect();
    let browser_lower = browser.to_lowercase();
    let is_running = lowered_running.iter().any(|p| {
        p.contains(&browser_lower)
            || (browser == "Edge" && p.contains("msedge"))
            || (browser == "Brave" && p.contains("brave"))
    });

    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !(name == "Default" || name.starts_with("Profile ")) {
            continue;
        }

        let items = collect_chromium_items(&path, browser);
        let total_size_bytes: u64 = items.iter().map(|i| i.size_bytes).sum();

        if items.is_empty() {
            continue;
        }

        profiles.push(BrowserProfile {
            id: format!("{}_{}", browser.to_lowercase(), name),
            browser: browser.to_string(),
            profile: name,
            is_running,
            items,
            total_size_bytes,
        });
    }

    profiles
}

fn collect_chromium_items(profile: &Path, browser: &str) -> Vec<CleanableItem> {
    let mut items = Vec::new();

    let make_file_item = |id: &str,
                          name: &str,
                          desc: &str,
                          rel: &str,
                          warning: Option<&str>,
                          category: &str|
     -> Option<CleanableItem> {
        let full = profile.join(rel);
        if !full.exists() || !full.is_file() {
            return None;
        }
        let size = full.metadata().map(|m| m.len()).unwrap_or(0);
        Some(CleanableItem {
            id: format!("{}_{}_{}", browser.to_lowercase(), id, rel.replace('\\', "_")),
            name: name.to_string(),
            description: desc.to_string(),
            path: full.to_string_lossy().to_string(),
            size_bytes: size,
            item_type: "file".to_string(),
            warning: warning.map(String::from),
            category: category.to_string(),
        })
    };

    let make_dir_item = |id: &str,
                         name: &str,
                         desc: &str,
                         rel: &str,
                         warning: Option<&str>,
                         category: &str|
     -> Option<CleanableItem> {
        let full = profile.join(rel);
        if !full.exists() || !full.is_dir() {
            return None;
        }
        let size = directory_size(&full);
        Some(CleanableItem {
            id: format!("{}_{}_{}", browser.to_lowercase(), id, rel.replace('\\', "_")),
            name: name.to_string(),
            description: desc.to_string(),
            path: full.to_string_lossy().to_string(),
            size_bytes: size,
            item_type: "directory".to_string(),
            warning: warning.map(String::from),
            category: category.to_string(),
        })
    };

    // History DB (Chromium stores history, downloads, keyword search in one file)
    if let Some(item) = make_file_item(
        "history",
        "Browsing History",
        "Every URL you've visited, autocomplete suggestions, and your download history.",
        "History",
        Some("You will lose your browsing history and download list."),
        "tracking",
    ) {
        items.push(item);
    }

    // Cookies (in "Network" subdirectory in newer Chromium)
    if let Some(item) = make_file_item(
        "cookies_new",
        "Cookies",
        "Login cookies, session tokens, and tracking cookies from every site you've visited.",
        "Network\\Cookies",
        Some("You will be logged out of all websites."),
        "tracking",
    ) {
        items.push(item);
    }
    // Legacy cookie location (older Chromium)
    if let Some(item) = make_file_item(
        "cookies_old",
        "Cookies (legacy location)",
        "Legacy cookie database from older Chromium versions.",
        "Cookies",
        Some("You will be logged out of all websites."),
        "tracking",
    ) {
        items.push(item);
    }

    // Cache directory
    if let Some(item) = make_dir_item(
        "cache",
        "Browser Cache",
        "Cached HTML, CSS, JavaScript, and images from every site you visit. Speeds up repeat visits but grows indefinitely.",
        "Cache",
        None,
        "cache",
    ) {
        items.push(item);
    }

    // Code Cache (Chromium JavaScript bytecode cache)
    if let Some(item) = make_dir_item(
        "code_cache",
        "Code Cache",
        "Compiled JavaScript bytecode. Gets rebuilt automatically.",
        "Code Cache",
        None,
        "cache",
    ) {
        items.push(item);
    }

    // GPU Cache
    if let Some(item) = make_dir_item(
        "gpu_cache",
        "GPU Cache",
        "Compiled shaders and GPU resource cache.",
        "GPUCache",
        None,
        "cache",
    ) {
        items.push(item);
    }

    // Web Data (form autofill, autocomplete, payment cards)
    if let Some(item) = make_file_item(
        "web_data",
        "Form Autofill & Autocomplete",
        "Names, addresses, phone numbers, and other form data the browser has remembered.",
        "Web Data",
        Some("You will lose saved form data (addresses, names, autofill suggestions)."),
        "tracking",
    ) {
        items.push(item);
    }

    // Site preferences (permissions granted to sites)
    if let Some(item) = make_file_item(
        "preferences_site",
        "Site Permissions",
        "Which sites have permission to use your camera, microphone, location, notifications, etc.",
        "Preferences",
        Some("You will lose saved site permissions and will be re-prompted by sites."),
        "settings",
    ) {
        items.push(item);
    }

    // Session data (open tabs, session restore)
    if let Some(item) = make_file_item(
        "session_current",
        "Current Session Data",
        "Data about currently open tabs. Safe to remove when the browser is closed.",
        "Current Session",
        Some("You will lose the ability to 'Restore last session' after this."),
        "tracking",
    ) {
        items.push(item);
    }

    // Local Storage
    if let Some(item) = make_dir_item(
        "local_storage",
        "Local Storage",
        "Data saved by websites (game saves, app preferences, cached data).",
        "Local Storage",
        Some("You may lose progress in web games and settings in web apps."),
        "storage",
    ) {
        items.push(item);
    }

    // IndexedDB
    if let Some(item) = make_dir_item(
        "indexeddb",
        "IndexedDB Data",
        "Database storage used by web apps for offline data.",
        "IndexedDB",
        Some("You may lose data in web apps that work offline."),
        "storage",
    ) {
        items.push(item);
    }

    // Service Workers
    if let Some(item) = make_dir_item(
        "service_workers",
        "Service Worker Cache",
        "Background workers that let websites run offline and push notifications.",
        "Service Worker",
        None,
        "cache",
    ) {
        items.push(item);
    }

    items
}

// ── Firefox scanner ───────────────────────────────────────────────

fn scan_firefox_profiles(running: &[String]) -> Vec<BrowserProfile> {
    let mut profiles = Vec::new();

    let Some(base) = firefox_profiles_base() else {
        return profiles;
    };

    let is_running = running.iter().any(|n| n.contains("firefox"));

    let Ok(entries) = std::fs::read_dir(&base) else {
        return profiles;
    };

    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();

        let items = collect_firefox_items(&path);
        if items.is_empty() {
            continue;
        }
        let total_size_bytes: u64 = items.iter().map(|i| i.size_bytes).sum();

        profiles.push(BrowserProfile {
            id: format!("firefox_{}", name),
            browser: "Firefox".to_string(),
            profile: name,
            is_running,
            items,
            total_size_bytes,
        });
    }

    profiles
}

fn firefox_profiles_base() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let appdata = std::env::var("APPDATA").ok()?;
        let path = PathBuf::from(appdata)
            .join("Mozilla")
            .join("Firefox")
            .join("Profiles");
        if path.exists() {
            return Some(path);
        }
        None
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

fn collect_firefox_items(profile: &Path) -> Vec<CleanableItem> {
    let mut items = Vec::new();

    let file_item = |id: &str,
                     name: &str,
                     desc: &str,
                     rel: &str,
                     warning: Option<&str>,
                     category: &str|
     -> Option<CleanableItem> {
        let full = profile.join(rel);
        if !full.exists() || !full.is_file() {
            return None;
        }
        let size = full.metadata().map(|m| m.len()).unwrap_or(0);
        Some(CleanableItem {
            id: format!("firefox_{}_{}", id, rel),
            name: name.to_string(),
            description: desc.to_string(),
            path: full.to_string_lossy().to_string(),
            size_bytes: size,
            item_type: "file".to_string(),
            warning: warning.map(String::from),
            category: category.to_string(),
        })
    };

    let dir_item = |id: &str,
                    name: &str,
                    desc: &str,
                    rel: &str,
                    warning: Option<&str>,
                    category: &str|
     -> Option<CleanableItem> {
        let full = profile.join(rel);
        if !full.exists() || !full.is_dir() {
            return None;
        }
        let size = directory_size(&full);
        Some(CleanableItem {
            id: format!("firefox_{}_{}", id, rel),
            name: name.to_string(),
            description: desc.to_string(),
            path: full.to_string_lossy().to_string(),
            size_bytes: size,
            item_type: "directory".to_string(),
            warning: warning.map(String::from),
            category: category.to_string(),
        })
    };

    if let Some(item) = file_item(
        "history",
        "Browsing History & Bookmarks DB",
        "Firefox stores history, bookmarks, and download history in one SQLite file. Bookmarks WILL be affected — export them first if you care about them.",
        "places.sqlite",
        Some("You will lose browsing history AND bookmarks. Export bookmarks first!"),
        "tracking",
    ) {
        items.push(item);
    }

    if let Some(item) = file_item(
        "cookies",
        "Cookies",
        "Login cookies, session tokens, and tracking cookies.",
        "cookies.sqlite",
        Some("You will be logged out of all websites."),
        "tracking",
    ) {
        items.push(item);
    }

    if let Some(item) = file_item(
        "formhistory",
        "Form History",
        "Remembered form entries (names, addresses, etc.).",
        "formhistory.sqlite",
        Some("You will lose form autofill suggestions."),
        "tracking",
    ) {
        items.push(item);
    }

    if let Some(item) = dir_item(
        "storage",
        "Site Storage",
        "Data saved by websites (web app data, offline content).",
        "storage",
        Some("You may lose data in web apps that work offline."),
        "storage",
    ) {
        items.push(item);
    }

    if let Some(item) = dir_item(
        "startup_cache",
        "Startup Cache",
        "Cached startup resources. Gets rebuilt automatically.",
        "startupCache",
        None,
        "cache",
    ) {
        items.push(item);
    }

    items
}

// ── Helpers ───────────────────────────────────────────────────────

fn directory_size(path: &Path) -> u64 {
    WalkDir::new(path)
        .max_depth(5)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum()
}
