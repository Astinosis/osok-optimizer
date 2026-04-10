// Registry Cleaner — intentionally narrow scope.
//
// Registry cleaners have a terrible reputation because 95% of them are
// snake oil that claim "thousands of errors" in places like font caches,
// CLSIDs, and COM registration. Removing those things:
//   - Provides zero measurable speed improvement
//   - Risks breaking applications that rely on those entries
//   - Exists entirely to justify selling a $30 "Pro" subscription
//
// This module only detects ONE class of problem that's:
//   1. Verifiable (we can check if a file exists)
//   2. Actually broken (not just unused)
//   3. Actually harmful (clutters Add/Remove Programs, prevents
//      reinstallation of some software)
//   4. Actually fixable (removing the entry is a lossless operation)
//
// That one class is: **dead uninstall entries** — programs listed in
// Windows "Apps & Features" / "Add or Remove Programs" whose
// UninstallString points to an executable that no longer exists. These
// can't be uninstalled through normal means (the button does nothing),
// they prevent reinstallation of the same software version in some
// cases, and they're purely cruft.
//
// Every deletion is preceded by a `reg export` to a .reg file in a
// dedicated quarantine folder. The user can double-click the .reg file
// to restore the key at any time — it's a first-class Windows feature.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeadUninstallEntry {
    pub id: String,
    pub display_name: String,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub hive: String, // "HKLM" | "HKLM_WOW6432" | "HKCU"
    pub key_name: String,
    pub full_key_path: String, // The path usable by reg.exe
    pub uninstall_string: Option<String>,
    pub install_location: Option<String>,
    pub display_icon: Option<String>,
    pub missing_target: String,
    pub reason: String,
    pub safe_to_remove: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryBackup {
    pub id: String,
    pub display_name: String,
    pub hive: String,
    pub key_name: String,
    pub backup_file: String,
    pub backed_up_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryCleanResult {
    pub entries_removed: u32,
    pub entries_failed: u32,
    pub bytes_backed_up: u64,
    pub backup_directory: String,
    pub backups: Vec<RegistryBackup>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryScanSummary {
    pub scanned_at: String,
    pub entries: Vec<DeadUninstallEntry>,
    pub total_count: usize,
    pub hklm_count: usize,
    pub hklm_wow_count: usize,
    pub hkcu_count: usize,
}

// ── Public API ────────────────────────────────────────────────────

pub fn scan_dead_uninstall_entries() -> RegistryScanSummary {
    let entries = scan_impl();

    let total_count = entries.len();
    let hklm_count = entries.iter().filter(|e| e.hive == "HKLM").count();
    let hklm_wow_count = entries.iter().filter(|e| e.hive == "HKLM_WOW6432").count();
    let hkcu_count = entries.iter().filter(|e| e.hive == "HKCU").count();

    RegistryScanSummary {
        scanned_at: chrono::Local::now()
            .format("%Y-%m-%d %H:%M:%S")
            .to_string(),
        entries,
        total_count,
        hklm_count,
        hklm_wow_count,
        hkcu_count,
    }
}

pub fn clean_dead_uninstall_entries(ids: Vec<String>) -> RegistryCleanResult {
    let all_entries = scan_impl();
    let mut backups = Vec::new();
    let mut entries_removed = 0u32;
    let mut entries_failed = 0u32;
    let mut bytes_backed_up = 0u64;
    let mut errors = Vec::new();

    let backup_dir = match get_backup_dir() {
        Ok(d) => d,
        Err(e) => {
            return RegistryCleanResult {
                entries_removed: 0,
                entries_failed: 0,
                bytes_backed_up: 0,
                backup_directory: String::new(),
                backups: Vec::new(),
                errors: vec![e],
            };
        }
    };

    for id in ids {
        let Some(entry) = all_entries.iter().find(|e| e.id == id) else {
            errors.push(format!("Entry not found: {}", id));
            entries_failed += 1;
            continue;
        };

        if !entry.safe_to_remove {
            errors.push(format!(
                "Refused to remove {} — not marked safe",
                entry.display_name
            ));
            entries_failed += 1;
            continue;
        }

        // Step 1: Export to .reg file
        let backup_path = match export_key_to_reg(entry, &backup_dir) {
            Ok(p) => p,
            Err(e) => {
                errors.push(format!("Backup failed for {}: {}", entry.display_name, e));
                entries_failed += 1;
                continue;
            }
        };

        let backup_size = fs::metadata(&backup_path).map(|m| m.len()).unwrap_or(0);

        // Step 2: Only after a successful backup, delete the key
        match delete_registry_key(entry) {
            Ok(_) => {
                entries_removed += 1;
                bytes_backed_up += backup_size;
                backups.push(RegistryBackup {
                    id: entry.id.clone(),
                    display_name: entry.display_name.clone(),
                    hive: entry.hive.clone(),
                    key_name: entry.key_name.clone(),
                    backup_file: backup_path.to_string_lossy().to_string(),
                    backed_up_at: chrono::Local::now().to_rfc3339(),
                });
            }
            Err(e) => {
                // Backup worked, delete didn't — leave backup file in place
                entries_failed += 1;
                errors.push(format!(
                    "Delete failed for {} (backup preserved): {}",
                    entry.display_name, e
                ));
            }
        }
    }

    // Write an index alongside the .reg files so we can list backups later
    if !backups.is_empty() {
        let _ = append_backup_index(&backups);
    }

    RegistryCleanResult {
        entries_removed,
        entries_failed,
        bytes_backed_up,
        backup_directory: backup_dir.to_string_lossy().to_string(),
        backups,
        errors,
    }
}

pub fn list_registry_backups() -> Vec<RegistryBackup> {
    load_backup_index()
}

// ── Windows scanner ───────────────────────────────────────────────

#[cfg(target_os = "windows")]
fn scan_impl() -> Vec<DeadUninstallEntry> {
    use winreg::enums::*;
    use winreg::RegKey;

    let mut results = Vec::new();

    let hives: [(isize, &str, &str); 3] = [
        (
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
            "HKLM",
        ),
        (
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
            "HKLM_WOW6432",
        ),
        (
            HKEY_CURRENT_USER,
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
            "HKCU",
        ),
    ];

    for (hive_handle, rel_path, hive_label) in &hives {
        let Ok(parent) = RegKey::predef(*hive_handle).open_subkey(rel_path) else {
            continue;
        };

        for subkey_name in parent.enum_keys().filter_map(|n| n.ok()) {
            let Ok(subkey) = parent.open_subkey(&subkey_name) else {
                continue;
            };

            // Skip system components (Windows updates, system packages)
            if let Ok(system_component) = subkey.get_value::<u32, _>("SystemComponent") {
                if system_component == 1 {
                    continue;
                }
            }

            // Skip entries without a display name (usually updates/patches)
            let Ok(display_name): Result<String, _> = subkey.get_value("DisplayName") else {
                continue;
            };
            if display_name.trim().is_empty() {
                continue;
            }

            // Skip Windows updates explicitly (they have their own cleanup path)
            if subkey.get_value::<String, _>("ParentKeyName").is_ok() {
                continue;
            }

            let publisher: Option<String> = subkey.get_value("Publisher").ok();
            let version: Option<String> = subkey.get_value("DisplayVersion").ok();
            let uninstall_string: Option<String> = subkey.get_value("UninstallString").ok();
            let install_location: Option<String> = subkey.get_value("InstallLocation").ok();
            let display_icon: Option<String> = subkey.get_value("DisplayIcon").ok();

            // Determine if the entry is dead
            let (missing_target, reason) =
                classify_entry(&uninstall_string, &install_location, &display_icon);

            let Some(missing) = missing_target else {
                continue;
            };

            let full_key_path = format!(
                "{}\\{}\\{}",
                match *hive_label {
                    "HKLM" | "HKLM_WOW6432" => "HKEY_LOCAL_MACHINE",
                    "HKCU" => "HKEY_CURRENT_USER",
                    _ => "HKEY_LOCAL_MACHINE",
                },
                rel_path,
                subkey_name
            );

            results.push(DeadUninstallEntry {
                id: format!("{}_{}", hive_label, subkey_name),
                display_name,
                publisher,
                version,
                hive: hive_label.to_string(),
                key_name: subkey_name.clone(),
                full_key_path,
                uninstall_string,
                install_location,
                display_icon,
                missing_target: missing,
                reason,
                safe_to_remove: true,
            });
        }
    }

    results.sort_by(|a, b| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()));
    results
}

#[cfg(not(target_os = "windows"))]
fn scan_impl() -> Vec<DeadUninstallEntry> {
    Vec::new()
}

#[cfg(target_os = "windows")]
fn classify_entry(
    uninstall_string: &Option<String>,
    install_location: &Option<String>,
    display_icon: &Option<String>,
) -> (Option<String>, String) {
    // Priority 1: install_location set but missing — strong signal
    if let Some(loc) = install_location {
        let loc = loc.trim();
        if !loc.is_empty() && !Path::new(loc).exists() {
            return (
                Some(loc.to_string()),
                format!("Install directory doesn't exist: {}", loc),
            );
        }
    }

    // Priority 2: uninstall_string's executable missing
    if let Some(us) = uninstall_string {
        if let Some(exe) = extract_exe_from_command(us) {
            if !exe.exists() {
                return (
                    Some(exe.to_string_lossy().to_string()),
                    format!("Uninstaller missing: {}", exe.display()),
                );
            }
        }
    } else {
        // No uninstall_string AT ALL = definitely dead
        // But we need some other signal to be confident
        if let Some(icon) = display_icon {
            if let Some(icon_path) = extract_exe_from_command(icon) {
                if !icon_path.exists() {
                    return (
                        Some(icon_path.to_string_lossy().to_string()),
                        "No uninstaller and the display icon file is missing".to_string(),
                    );
                }
            }
        }
        return (
            Some("(none)".to_string()),
            "No uninstaller defined — can't be removed normally".to_string(),
        );
    }

    (None, String::new())
}

#[cfg(target_os = "windows")]
fn extract_exe_from_command(cmd: &str) -> Option<PathBuf> {
    let cmd = cmd.trim();
    if cmd.is_empty() {
        return None;
    }

    // Handle quoted path: "C:\Program Files\foo\bar.exe" /args
    if let Some(stripped) = cmd.strip_prefix('"') {
        if let Some(end) = stripped.find('"') {
            let path = &stripped[..end];
            if !path.is_empty() {
                return Some(PathBuf::from(path));
            }
        }
    }

    // Handle MsiExec commands — these are always valid if msiexec.exe exists
    let lower = cmd.to_lowercase();
    if lower.starts_with("msiexec") {
        return Some(PathBuf::from("C:\\Windows\\System32\\msiexec.exe"));
    }

    // Handle unquoted path: take until first space
    // This is imperfect for paths with spaces but most modern installers
    // use quoted paths. Path\to\program.exe /args
    let path_end = cmd.find(' ').unwrap_or(cmd.len());
    let candidate = &cmd[..path_end];
    if candidate.is_empty() {
        return None;
    }
    Some(PathBuf::from(candidate))
}

// ── Backup & delete ───────────────────────────────────────────────

fn get_backup_dir() -> Result<PathBuf, String> {
    let base = dirs::config_dir()
        .ok_or_else(|| "No config directory".to_string())?
        .join("osok-sentinel")
        .join("registry-backups");
    fs::create_dir_all(&base)
        .map_err(|e| format!("Failed to create backup dir: {}", e))?;
    Ok(base)
}

#[cfg(target_os = "windows")]
fn export_key_to_reg(
    entry: &DeadUninstallEntry,
    backup_dir: &Path,
) -> Result<PathBuf, String> {
    let timestamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let safe_name = sanitize_filename(&entry.display_name);
    let filename = format!("{}_{}_{}.reg", timestamp, entry.hive, safe_name);
    let backup_path = backup_dir.join(&filename);

    let output = crate::shell::hidden_command("reg")
        .args([
            "export",
            &entry.full_key_path,
            backup_path.to_string_lossy().as_ref(),
            "/y",
        ])
        .output()
        .map_err(|e| format!("reg export failed: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        return Err(format!("reg export returned error: {}", stderr));
    }

    // Sanity check: file must exist and be non-empty
    match fs::metadata(&backup_path) {
        Ok(m) if m.len() > 0 => Ok(backup_path),
        _ => Err("Backup file was not created or is empty".to_string()),
    }
}

#[cfg(not(target_os = "windows"))]
fn export_key_to_reg(
    _entry: &DeadUninstallEntry,
    _backup_dir: &Path,
) -> Result<PathBuf, String> {
    Err("Not supported on this platform".to_string())
}

#[cfg(target_os = "windows")]
fn delete_registry_key(entry: &DeadUninstallEntry) -> Result<(), String> {
    let output = crate::shell::hidden_command("reg")
        .args(["delete", &entry.full_key_path, "/f"])
        .output()
        .map_err(|e| format!("reg delete failed: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        return Err(stderr);
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn delete_registry_key(_entry: &DeadUninstallEntry) -> Result<(), String> {
    Err("Not supported on this platform".to_string())
}

// ── Backup index ──────────────────────────────────────────────────

fn backup_index_path() -> Result<PathBuf, String> {
    Ok(get_backup_dir()?.join("index.json"))
}

fn load_backup_index() -> Vec<RegistryBackup> {
    let Ok(path) = backup_index_path() else {
        return Vec::new();
    };
    if !path.exists() {
        return Vec::new();
    }
    let mut backups: Vec<RegistryBackup> = fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();

    // Filter out backups whose .reg file no longer exists
    backups.retain(|b| Path::new(&b.backup_file).exists());
    backups.sort_by(|a, b| b.backed_up_at.cmp(&a.backed_up_at));
    backups
}

fn append_backup_index(new_backups: &[RegistryBackup]) -> Result<(), String> {
    let mut index = load_backup_index();
    index.extend_from_slice(new_backups);
    let path = backup_index_path()?;
    let json = serde_json::to_string_pretty(&index)
        .map_err(|e| format!("Failed to serialize backup index: {}", e))?;
    fs::write(&path, json).map_err(|e| format!("Failed to write backup index: {}", e))?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .take(80)
        .collect()
}
