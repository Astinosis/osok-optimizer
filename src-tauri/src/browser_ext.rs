// Browser Extension Audit — scans Chrome, Edge, and Firefox profiles for
// installed extensions and flags anything with dangerous permissions.
//
// Reads:
//   Chrome: %LOCALAPPDATA%\Google\Chrome\User Data\<profile>\Extensions\<id>\<ver>\manifest.json
//   Edge:   %LOCALAPPDATA%\Microsoft\Edge\User Data\<profile>\Extensions\<id>\<ver>\manifest.json
//   Firefox: %APPDATA%\Mozilla\Firefox\Profiles\<profile>\extensions.json
//
// Risk scoring is based on permission combinations:
//   Critical: all-sites access + webRequest/debugger + sideloaded
//   High:     all-sites access + (cookies OR webRequest OR proxy)
//   Medium:   all-sites access alone, or dangerous permission set
//   Low:      limited permissions, from a store
//
// All operations are READ-ONLY. We do not modify or remove anything.
// The UI only displays findings and provides copy-path + browser links.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserExtension {
    pub id: String,
    pub extension_id: String,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub browser: String,
    pub profile: String,
    pub permissions: Vec<String>,
    pub host_permissions: Vec<String>,
    pub is_sideloaded: bool,
    pub store_url: Option<String>,
    pub update_url: Option<String>,
    pub risk_level: RiskLevel,
    pub risk_reasons: Vec<String>,
    pub install_path: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionScanResult {
    pub scanned_at: String,
    pub total: usize,
    pub chrome_count: usize,
    pub edge_count: usize,
    pub firefox_count: usize,
    pub low_risk_count: usize,
    pub medium_risk_count: usize,
    pub high_risk_count: usize,
    pub critical_count: usize,
    pub sideloaded_count: usize,
    pub extensions: Vec<BrowserExtension>,
}

/// Dangerous permissions that significantly expand an extension's reach
const DANGEROUS_PERMISSIONS: &[&str] = &[
    "webRequest",
    "webRequestBlocking",
    "declarativeNetRequest",
    "declarativeNetRequestWithHostAccess",
    "cookies",
    "history",
    "tabs",
    "proxy",
    "debugger",
    "nativeMessaging",
    "management",
    "downloads",
    "clipboardRead",
    "clipboardWrite",
    "privacy",
    "contentSettings",
    "identity",
    "webNavigation",
    "processes",
    "pageCapture",
];

/// Host patterns that grant near-total access to web content
const ALL_SITES_PATTERNS: &[&str] = &[
    "<all_urls>",
    "*://*/*",
    "http://*/*",
    "https://*/*",
    "*://*.com/*",
    "file:///*",
];

pub fn scan_browser_extensions() -> ExtensionScanResult {
    let mut extensions = Vec::new();

    // Chrome
    if let Some(base) = chromium_user_data("Google\\Chrome", "google-chrome", "Google/Chrome") {
        extensions.extend(scan_chromium(&base, "Chrome"));
    }

    // Edge
    if let Some(base) = chromium_user_data("Microsoft\\Edge", "microsoft-edge", "Microsoft Edge") {
        extensions.extend(scan_chromium(&base, "Edge"));
    }

    // Brave (also Chromium-based)
    if let Some(base) = chromium_user_data(
        "BraveSoftware\\Brave-Browser",
        "BraveSoftware/Brave-Browser",
        "BraveSoftware/Brave-Browser",
    ) {
        extensions.extend(scan_chromium(&base, "Brave"));
    }

    // Firefox
    extensions.extend(scan_firefox());

    // Score every extension
    for ext in &mut extensions {
        let (risk, reasons) = score_extension(
            &ext.permissions,
            &ext.host_permissions,
            ext.is_sideloaded,
            &ext.update_url,
        );
        ext.risk_level = risk;
        ext.risk_reasons = reasons;
    }

    // Sort: critical → high → medium → low, then by name
    extensions.sort_by(|a, b| {
        risk_order(&a.risk_level)
            .cmp(&risk_order(&b.risk_level))
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let scanned_at = chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let total = extensions.len();
    let chrome_count = extensions.iter().filter(|e| e.browser == "Chrome").count();
    let edge_count = extensions.iter().filter(|e| e.browser == "Edge").count();
    let firefox_count = extensions.iter().filter(|e| e.browser == "Firefox").count();
    let low_risk_count = extensions
        .iter()
        .filter(|e| e.risk_level == RiskLevel::Low)
        .count();
    let medium_risk_count = extensions
        .iter()
        .filter(|e| e.risk_level == RiskLevel::Medium)
        .count();
    let high_risk_count = extensions
        .iter()
        .filter(|e| e.risk_level == RiskLevel::High)
        .count();
    let critical_count = extensions
        .iter()
        .filter(|e| e.risk_level == RiskLevel::Critical)
        .count();
    let sideloaded_count = extensions.iter().filter(|e| e.is_sideloaded).count();

    ExtensionScanResult {
        scanned_at,
        total,
        chrome_count,
        edge_count,
        firefox_count,
        low_risk_count,
        medium_risk_count,
        high_risk_count,
        critical_count,
        sideloaded_count,
        extensions,
    }
}

// ── Chromium (Chrome / Edge / Brave) ──────────────────────────────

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
            Some(path)
        } else {
            None
        }
    }
    #[cfg(target_os = "linux")]
    {
        let home = std::env::var("HOME").ok()?;
        let path = PathBuf::from(home).join(".config").join(linux_name);
        if path.exists() {
            Some(path)
        } else {
            None
        }
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var("HOME").ok()?;
        let path = PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join(macos_name);
        if path.exists() {
            Some(path)
        } else {
            None
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        let _ = (windows_rel, linux_name, macos_name);
        None
    }
}

fn scan_chromium(user_data: &Path, browser_name: &str) -> Vec<BrowserExtension> {
    let mut results = Vec::new();

    // Find all profile dirs: "Default", "Profile 1", "Profile 2", etc.
    let Ok(entries) = fs::read_dir(user_data) else {
        return results;
    };

    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let is_profile = name == "Default"
            || name.starts_with("Profile ")
            || name.starts_with("Guest ");
        if !is_profile {
            continue;
        }

        let ext_dir = path.join("Extensions");
        if !ext_dir.exists() {
            continue;
        }

        // Load Preferences to get enabled state + install source
        let prefs = load_chromium_preferences(&path);

        // Each subfolder is an extension ID
        let Ok(ext_entries) = fs::read_dir(&ext_dir) else {
            continue;
        };

        for ext_entry in ext_entries.filter_map(|e| e.ok()) {
            let ext_path = ext_entry.path();
            if !ext_path.is_dir() {
                continue;
            }
            let extension_id = ext_entry.file_name().to_string_lossy().to_string();
            if extension_id.is_empty() || extension_id.starts_with('.') {
                continue;
            }

            // Find the newest version folder inside
            let Ok(version_entries) = fs::read_dir(&ext_path) else {
                continue;
            };
            let mut version_dirs: Vec<PathBuf> = version_entries
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                .map(|e| e.path())
                .collect();
            version_dirs.sort();

            let Some(version_dir) = version_dirs.last() else {
                continue;
            };

            let manifest_path = version_dir.join("manifest.json");
            if !manifest_path.exists() {
                continue;
            }

            let Ok(content) = fs::read_to_string(&manifest_path) else {
                continue;
            };
            let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&content) else {
                continue;
            };

            // Parse fields
            let raw_name = manifest["name"].as_str().unwrap_or("Unknown").to_string();
            let default_locale = manifest["default_locale"].as_str();
            let resolved_name =
                resolve_i18n_name(&raw_name, version_dir, default_locale).unwrap_or(raw_name);
            let version = manifest["version"].as_str().unwrap_or("?").to_string();

            let raw_desc = manifest["description"]
                .as_str()
                .map(|s| s.to_string());
            let description = raw_desc.as_ref().map(|d| {
                resolve_i18n_name(d, version_dir, default_locale).unwrap_or_else(|| d.clone())
            });

            // Permissions (manifest v2 lumps host perms into permissions)
            let mut permissions: Vec<String> = Vec::new();
            let mut host_permissions: Vec<String> = Vec::new();

            if let Some(perms) = manifest["permissions"].as_array() {
                for p in perms {
                    if let Some(s) = p.as_str() {
                        // A permission that looks like a URL pattern is a host permission
                        if s.contains("://") || s == "<all_urls>" {
                            host_permissions.push(s.to_string());
                        } else {
                            permissions.push(s.to_string());
                        }
                    }
                }
            }

            // Manifest v3 uses a dedicated host_permissions field
            if let Some(hps) = manifest["host_permissions"].as_array() {
                for h in hps {
                    if let Some(s) = h.as_str() {
                        host_permissions.push(s.to_string());
                    }
                }
            }

            // optional_permissions are worth noting too
            if let Some(opts) = manifest["optional_permissions"].as_array() {
                for p in opts {
                    if let Some(s) = p.as_str() {
                        if !permissions.contains(&s.to_string()) {
                            permissions.push(format!("{} (optional)", s));
                        }
                    }
                }
            }

            let update_url = manifest["update_url"].as_str().map(String::from);
            let is_store_hosted = update_url
                .as_deref()
                .map(|u| {
                    u.contains("clients2.google.com")
                        || u.contains("edge.microsoft.com")
                        || u.contains("extensionupdates.microsoft.com")
                })
                .unwrap_or(false);
            let is_sideloaded = !is_store_hosted;

            // Check preferences for enabled state + install source
            let (enabled, prefs_sideloaded) = prefs
                .as_ref()
                .and_then(|p| extract_chromium_ext_state(p, &extension_id))
                .unwrap_or((true, false));
            let is_sideloaded = is_sideloaded || prefs_sideloaded;

            let store_url = if is_store_hosted {
                Some(format!(
                    "https://chromewebstore.google.com/detail/{}",
                    extension_id
                ))
            } else {
                None
            };

            results.push(BrowserExtension {
                id: format!("{}_{}_{}", browser_name.to_lowercase(), &name, extension_id),
                extension_id: extension_id.clone(),
                name: resolved_name,
                version,
                description,
                browser: browser_name.to_string(),
                profile: name.clone(),
                permissions,
                host_permissions,
                is_sideloaded,
                store_url,
                update_url,
                risk_level: RiskLevel::Low,
                risk_reasons: Vec::new(),
                install_path: version_dir.to_string_lossy().to_string(),
                enabled,
            });
        }
    }

    results
}

fn load_chromium_preferences(profile: &Path) -> Option<serde_json::Value> {
    let secure = profile.join("Secure Preferences");
    if secure.exists() {
        if let Ok(c) = fs::read_to_string(&secure) {
            if let Ok(v) = serde_json::from_str(&c) {
                return Some(v);
            }
        }
    }
    let plain = profile.join("Preferences");
    if plain.exists() {
        if let Ok(c) = fs::read_to_string(&plain) {
            if let Ok(v) = serde_json::from_str(&c) {
                return Some(v);
            }
        }
    }
    None
}

fn extract_chromium_ext_state(
    prefs: &serde_json::Value,
    ext_id: &str,
) -> Option<(bool, bool)> {
    let settings = prefs["extensions"]["settings"][ext_id].clone();
    if settings.is_null() {
        return None;
    }
    // "state": 1 = enabled, 0 = disabled
    let enabled = settings["state"].as_i64().unwrap_or(1) != 0;
    // "location": installed via policy/external_prefs = may be sideloaded
    //   1 = internal (store), 2 = external pref, 3 = external registry,
    //   4 = internal (component), 5 = external downloaded, 10 = external policy
    let location = settings["location"].as_i64().unwrap_or(1);
    let sideloaded = matches!(location, 2 | 3 | 5 | 10);
    Some((enabled, sideloaded))
}

/// Chromium extensions often use i18n placeholders like __MSG_appName__
/// We resolve these by reading _locales/<locale>/messages.json
fn resolve_i18n_name(
    raw: &str,
    version_dir: &Path,
    default_locale: Option<&str>,
) -> Option<String> {
    if !raw.starts_with("__MSG_") || !raw.ends_with("__") {
        return None;
    }
    let key = raw
        .trim_start_matches("__MSG_")
        .trim_end_matches("__")
        .to_lowercase();

    let locales_to_try = [default_locale.unwrap_or("en"), "en", "en_US"];
    for locale in locales_to_try {
        let messages_path = version_dir
            .join("_locales")
            .join(locale)
            .join("messages.json");
        if !messages_path.exists() {
            continue;
        }
        let Ok(content) = fs::read_to_string(&messages_path) else {
            continue;
        };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) else {
            continue;
        };

        // Keys in messages.json are case-insensitive
        if let Some(obj) = json.as_object() {
            for (k, v) in obj {
                if k.to_lowercase() == key {
                    if let Some(msg) = v["message"].as_str() {
                        return Some(msg.to_string());
                    }
                }
            }
        }
    }
    None
}

// ── Firefox ───────────────────────────────────────────────────────

fn scan_firefox() -> Vec<BrowserExtension> {
    let mut results = Vec::new();

    let profiles_base = firefox_profiles_base();
    let Some(profiles_base) = profiles_base else {
        return results;
    };

    // Each profile is a folder named <hash>.<name>
    let Ok(entries) = fs::read_dir(&profiles_base) else {
        return results;
    };

    for entry in entries.filter_map(|e| e.ok()) {
        let profile_path = entry.path();
        if !profile_path.is_dir() {
            continue;
        }
        let profile_name = entry.file_name().to_string_lossy().to_string();

        let extensions_json = profile_path.join("extensions.json");
        if !extensions_json.exists() {
            continue;
        }

        let Ok(content) = fs::read_to_string(&extensions_json) else {
            continue;
        };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) else {
            continue;
        };

        let Some(addons) = json["addons"].as_array() else {
            continue;
        };

        for addon in addons {
            // Skip system addons, themes, and language packs — we only care
            // about user-installed extensions
            let addon_type = addon["type"].as_str().unwrap_or("");
            if addon_type != "extension" {
                continue;
            }

            let id = addon["id"].as_str().unwrap_or("unknown").to_string();
            let version = addon["version"].as_str().unwrap_or("?").to_string();

            // Firefox puts localized names under defaultLocale.name
            let name = addon["defaultLocale"]["name"]
                .as_str()
                .or_else(|| addon["name"].as_str())
                .unwrap_or("Unknown")
                .to_string();

            let description = addon["defaultLocale"]["description"]
                .as_str()
                .map(String::from);

            let source_uri = addon["sourceURI"].as_str().map(String::from);
            let is_sideloaded = source_uri
                .as_deref()
                .map(|u| !u.contains("addons.mozilla.org"))
                .unwrap_or(true);

            // User permissions in Firefox's internal db
            let mut permissions = Vec::new();
            let mut host_permissions = Vec::new();

            if let Some(up) = addon["userPermissions"].as_object() {
                if let Some(perms) = up.get("permissions").and_then(|v| v.as_array()) {
                    for p in perms {
                        if let Some(s) = p.as_str() {
                            permissions.push(s.to_string());
                        }
                    }
                }
                if let Some(origins) = up.get("origins").and_then(|v| v.as_array()) {
                    for o in origins {
                        if let Some(s) = o.as_str() {
                            host_permissions.push(s.to_string());
                        }
                    }
                }
            }

            let active = addon["active"].as_bool().unwrap_or(true);

            let store_url = if !is_sideloaded {
                Some(format!("https://addons.mozilla.org/addon/{}", id))
            } else {
                None
            };

            results.push(BrowserExtension {
                id: format!("firefox_{}_{}", profile_name, id),
                extension_id: id,
                name,
                version,
                description,
                browser: "Firefox".to_string(),
                profile: profile_name.clone(),
                permissions,
                host_permissions,
                is_sideloaded,
                store_url,
                update_url: source_uri,
                risk_level: RiskLevel::Low,
                risk_reasons: Vec::new(),
                install_path: profile_path.to_string_lossy().to_string(),
                enabled: active,
            });
        }
    }

    results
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
            Some(path)
        } else {
            None
        }
    }
    #[cfg(target_os = "linux")]
    {
        let home = std::env::var("HOME").ok()?;
        let path = PathBuf::from(home).join(".mozilla").join("firefox");
        if path.exists() {
            Some(path)
        } else {
            None
        }
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var("HOME").ok()?;
        let path = PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("Firefox")
            .join("Profiles");
        if path.exists() {
            Some(path)
        } else {
            None
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        None
    }
}

// ── Scoring ───────────────────────────────────────────────────────

fn score_extension(
    permissions: &[String],
    host_permissions: &[String],
    is_sideloaded: bool,
    _update_url: &Option<String>,
) -> (RiskLevel, Vec<String>) {
    let mut reasons = Vec::new();
    let mut danger_score = 0u32;

    // All-sites host access is the single biggest signal
    let has_all_sites = host_permissions.iter().any(|h| {
        ALL_SITES_PATTERNS.iter().any(|p| h == *p)
    });
    if has_all_sites {
        danger_score += 4;
        reasons.push("Can read and modify data on all websites".to_string());
    }

    // Wildcard origins (not explicit all_urls but still very broad)
    let has_broad_wildcards = host_permissions
        .iter()
        .filter(|h| h.contains("*"))
        .count()
        >= 3;
    if has_broad_wildcards && !has_all_sites {
        danger_score += 2;
        reasons.push(format!(
            "Broad host access ({} wildcard origins)",
            host_permissions.iter().filter(|h| h.contains("*")).count()
        ));
    }

    // Check dangerous permissions
    let mut dangerous_found = Vec::new();
    for perm in permissions {
        let base = perm.split(" (").next().unwrap_or(perm);
        if DANGEROUS_PERMISSIONS.contains(&base) {
            dangerous_found.push(base.to_string());
        }
    }

    if !dangerous_found.is_empty() {
        danger_score += dangerous_found.len() as u32;
        reasons.push(format!(
            "Dangerous permissions: {}",
            dangerous_found.join(", ")
        ));
    }

    // Specific high-impact combinations
    let has_webrequest = dangerous_found.iter().any(|d| d.starts_with("webRequest"));
    let has_debugger = dangerous_found.contains(&"debugger".to_string());
    let has_proxy = dangerous_found.contains(&"proxy".to_string());
    let has_cookies = dangerous_found.contains(&"cookies".to_string());
    let has_native_msg = dangerous_found.contains(&"nativeMessaging".to_string());
    let has_management = dangerous_found.contains(&"management".to_string());

    if has_all_sites && has_webrequest {
        danger_score += 3;
        reasons.push(
            "Can intercept, block, or modify any network request on any site".to_string(),
        );
    }
    if has_all_sites && has_cookies {
        danger_score += 2;
        reasons.push("Can read cookies (including auth/session) on any site".to_string());
    }
    if has_debugger {
        danger_score += 4;
        reasons.push(
            "Can attach as debugger to pages — full control, screenshot, key capture"
                .to_string(),
        );
    }
    if has_proxy {
        danger_score += 3;
        reasons.push("Can reroute all traffic through a proxy".to_string());
    }
    if has_native_msg {
        danger_score += 3;
        reasons.push("Can communicate with native apps on your system".to_string());
    }
    if has_management {
        danger_score += 2;
        reasons.push("Can disable or uninstall other extensions".to_string());
    }

    // Sideloaded modifier
    if is_sideloaded {
        danger_score += 2;
        reasons.push(
            "Sideloaded — not installed from official browser store, source is unverified"
                .to_string(),
        );
    }

    let level = match danger_score {
        0..=1 => RiskLevel::Low,
        2..=4 => RiskLevel::Medium,
        5..=8 => RiskLevel::High,
        _ => RiskLevel::Critical,
    };

    if reasons.is_empty() {
        reasons.push("No dangerous permissions detected".to_string());
    }

    (level, reasons)
}

fn risk_order(r: &RiskLevel) -> u8 {
    match r {
        RiskLevel::Critical => 0,
        RiskLevel::High => 1,
        RiskLevel::Medium => 2,
        RiskLevel::Low => 3,
    }
}
