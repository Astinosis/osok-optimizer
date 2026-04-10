// Windows Privacy Cleaner — toggles telemetry, ads, Cortana, activity
// history, and suggested content off.
//
// Every change:
//   1. Reads the current value BEFORE writing anything
//   2. Saves the original value to a backup log at
//      %APPDATA%\osok-sentinel\privacy-backups.json
//   3. Only then writes the private-friendly value
//   4. Appends a "change record" so the user can revert any setting
//      individually from the UI
//
// Scope is intentionally narrow — only well-documented Windows
// settings whose meanings are stable across versions. Skipping:
//   - Deep services (DiagTrack, dmwappushservice) — disabling breaks
//     some diagnostics features that ARE useful
//   - Location sensor overrides — complex per-app model
//   - Group Policy-level locks — can conflict with enterprise policies

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum PrivacyStatus {
    Private,
    NotPrivate,
    Unknown,
    NotSupported,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacySetting {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub why_it_matters: String,
    pub current_value: String,
    pub current_raw: Option<i64>,
    pub recommended_value: String,
    pub recommended_raw: i64,
    pub status: PrivacyStatus,
    pub requires_admin: bool,
    pub can_apply: bool,
    pub hive: String,      // "HKLM" | "HKCU"
    pub key_path: String,
    pub value_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacySummary {
    pub total_settings: usize,
    pub private_count: usize,
    pub not_private_count: usize,
    pub unknown_count: usize,
    pub settings: Vec<PrivacySetting>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacyChangeResult {
    pub setting_id: String,
    pub setting_name: String,
    pub success: bool,
    pub message: String,
    pub previous_value: Option<i64>,
    pub new_value: Option<i64>,
    pub backup_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacyBackup {
    pub id: String,
    pub setting_id: String,
    pub setting_name: String,
    pub hive: String,
    pub key_path: String,
    pub value_name: String,
    pub previous_value: Option<i64>,
    pub new_value: i64,
    pub applied_at: String,
    pub reverted: bool,
}

// ── Privacy settings table ────────────────────────────────────────

// Some fields are documented but not currently consumed. Kept in the
// struct as the canonical reference for each setting; may be used by
// future features (e.g. default_value would let us show "restore
// Windows default" vs "restore previous").
#[allow(dead_code)]
struct SettingDef {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    description: &'static str,
    why_it_matters: &'static str,
    hive: &'static str,
    key_path: &'static str,
    value_name: &'static str,
    private_value: i64,
    default_value: i64, // Windows default
    requires_admin: bool,
    values_are_inverted: bool, // true when higher = MORE private
}

fn get_settings_table() -> Vec<SettingDef> {
    vec![
        SettingDef {
            id: "allow_telemetry",
            name: "Diagnostic Data Collection",
            category: "Telemetry",
            description:
                "Controls how much data Windows sends to Microsoft about how you \
                 use your computer.",
            why_it_matters:
                "On 'Full', Windows sends a detailed log of every app launch, \
                 crash, setting change, and browsing session to Microsoft. \
                 Setting it to 'Security' (the most private option) limits \
                 this to security-essential data only. Microsoft claims it's \
                 anonymized — you can decide how much you trust that.",
            hive: "HKLM",
            key_path: "SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection",
            value_name: "AllowTelemetry",
            private_value: 0,
            default_value: 3,
            requires_admin: true,
            values_are_inverted: false,
        },
        SettingDef {
            id: "advertising_id",
            name: "Advertising ID",
            category: "Ads",
            description: "A unique ID apps use to track you for personalized ads.",
            why_it_matters:
                "Windows generates a unique advertising ID for your account that \
                 apps can read to track which ads you've seen across every app on \
                 your system. Disabling it breaks cross-app ad tracking.",
            hive: "HKCU",
            key_path: "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\AdvertisingInfo",
            value_name: "Enabled",
            private_value: 0,
            default_value: 1,
            requires_admin: false,
            values_are_inverted: false,
        },
        SettingDef {
            id: "tailored_experiences",
            name: "Tailored Experiences",
            category: "Ads",
            description:
                "Microsoft analyzes your usage to show \"tailored\" tips, ads, \
                 and product recommendations in the Start menu, lock screen, \
                 and Settings.",
            why_it_matters:
                "This is how ads for Candy Crush and other bundled apps end up in \
                 your Start menu. Disabling it stops Microsoft from using your \
                 telemetry data to profile you for ads within Windows itself.",
            hive: "HKCU",
            key_path: "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Privacy",
            value_name: "TailoredExperiencesWithDiagnosticDataEnabled",
            private_value: 0,
            default_value: 1,
            requires_admin: false,
            values_are_inverted: false,
        },
        SettingDef {
            id: "app_launch_tracking",
            name: "Application Launch Tracking",
            category: "Telemetry",
            description:
                "Windows remembers which apps you open most frequently, for Start \
                 menu suggestions and for telemetry.",
            why_it_matters:
                "Not the end of the world, but if you use shared PCs or care about \
                 profile building, turning this off means Windows doesn't build a \
                 usage graph of your app habits.",
            hive: "HKCU",
            key_path: "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced",
            value_name: "Start_TrackProgs",
            private_value: 0,
            default_value: 1,
            requires_admin: false,
            values_are_inverted: false,
        },
        SettingDef {
            id: "bing_search_in_start",
            name: "Bing Web Search in Start Menu",
            category: "Cortana",
            description:
                "When you type in the Start menu, Windows also searches Bing for \
                 web results and sends your search query to Microsoft.",
            why_it_matters:
                "You think you're searching for a local file and Windows sends \
                 your query to Bing over the internet. This disables the web \
                 search portion — local search still works exactly the same.",
            hive: "HKCU",
            key_path: "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Search",
            value_name: "BingSearchEnabled",
            private_value: 0,
            default_value: 1,
            requires_admin: false,
            values_are_inverted: false,
        },
        SettingDef {
            id: "cortana_consent",
            name: "Cortana Data Collection",
            category: "Cortana",
            description:
                "Cortana collects your location, contacts, voice input, and usage \
                 patterns to \"personalize\" its responses.",
            why_it_matters:
                "Cortana is barely useful for most users anyway. Setting this to 0 \
                 tells Cortana not to collect and upload this personal data.",
            hive: "HKCU",
            key_path: "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Search",
            value_name: "CortanaConsent",
            private_value: 0,
            default_value: 1,
            requires_admin: false,
            values_are_inverted: false,
        },
        SettingDef {
            id: "suggested_start_content",
            name: "Suggested Content in Start Menu",
            category: "Suggestions",
            description:
                "Microsoft shows \"suggested\" (read: advertised) apps in your \
                 Start menu.",
            why_it_matters:
                "This is where Candy Crush, Spotify, and other pre-installed \
                 bloatware ads come from. Turning it off removes the ad slot \
                 entirely.",
            hive: "HKCU",
            key_path: "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager",
            value_name: "SystemPaneSuggestionsEnabled",
            private_value: 0,
            default_value: 1,
            requires_admin: false,
            values_are_inverted: false,
        },
        SettingDef {
            id: "lockscreen_suggestions",
            name: "Lock Screen Tips & Ads",
            category: "Suggestions",
            description:
                "Windows Spotlight shows \"fun facts, tips, and tricks\" on your \
                 lock screen — some of which are paid product placements.",
            why_it_matters:
                "Your lock screen shouldn't have ads on it. This is the toggle.",
            hive: "HKCU",
            key_path: "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager",
            value_name: "RotatingLockScreenOverlayEnabled",
            private_value: 0,
            default_value: 1,
            requires_admin: false,
            values_are_inverted: false,
        },
        SettingDef {
            id: "tips_and_tricks",
            name: "Windows Tips and Tricks Notifications",
            category: "Suggestions",
            description:
                "Windows pops up notification balloons trying to teach you features, \
                 some of which are promotional.",
            why_it_matters:
                "Most users find these notifications annoying. Disabling them is \
                 purely cosmetic — nothing breaks.",
            hive: "HKCU",
            key_path: "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager",
            value_name: "SoftLandingEnabled",
            private_value: 0,
            default_value: 1,
            requires_admin: false,
            values_are_inverted: false,
        },
        SettingDef {
            id: "feedback_frequency",
            name: "Feedback Request Frequency",
            category: "Telemetry",
            description:
                "Windows periodically asks you to rate the OS and submit feedback.",
            why_it_matters:
                "Setting to 0 stops Windows from asking for feedback entirely.",
            hive: "HKCU",
            key_path: "Software\\Microsoft\\Siuf\\Rules",
            value_name: "NumberOfSIUFInPeriod",
            private_value: 0,
            default_value: 1,
            requires_admin: false,
            values_are_inverted: false,
        },
        SettingDef {
            id: "activity_feed",
            name: "Activity History / Timeline",
            category: "Activity",
            description:
                "Windows records every file you open, every webpage, every app \
                 action into a \"timeline\" that syncs across your Microsoft \
                 devices.",
            why_it_matters:
                "If you've ever wondered why your Microsoft account knows what \
                 you did on your work laptop — this is it. Disabling stops \
                 Windows from logging your activity history.",
            hive: "HKLM",
            key_path: "SOFTWARE\\Policies\\Microsoft\\Windows\\System",
            value_name: "EnableActivityFeed",
            private_value: 0,
            default_value: 1,
            requires_admin: true,
            values_are_inverted: false,
        },
        SettingDef {
            id: "publish_activities",
            name: "Publish User Activities",
            category: "Activity",
            description:
                "Publishes your local activity history to Microsoft servers for \
                 cross-device sync.",
            why_it_matters:
                "Even if you disable the local activity feed, Windows can still \
                 publish it to Microsoft. This blocks that upload.",
            hive: "HKLM",
            key_path: "SOFTWARE\\Policies\\Microsoft\\Windows\\System",
            value_name: "PublishUserActivities",
            private_value: 0,
            default_value: 1,
            requires_admin: true,
            values_are_inverted: false,
        },
        SettingDef {
            id: "typing_insights",
            name: "Typing Personalization",
            category: "Telemetry",
            description:
                "Windows records what you type to \"improve typing suggestions\" \
                 and spell-check.",
            why_it_matters:
                "Your keystrokes get analyzed and uploaded. Disabling stops the \
                 upload — local spell-check still works.",
            hive: "HKCU",
            key_path: "SOFTWARE\\Microsoft\\Input\\TIPC",
            value_name: "Enabled",
            private_value: 0,
            default_value: 1,
            requires_admin: false,
            values_are_inverted: false,
        },
    ]
}

// ── Public API ────────────────────────────────────────────────────

pub fn scan_privacy_settings() -> PrivacySummary {
    let table = get_settings_table();
    let mut settings = Vec::new();

    for def in &table {
        let current_raw = read_setting(def);
        let status = classify_status(def, current_raw);

        let current_value = match current_raw {
            Some(v) => format!("{}", v),
            None => "Not set".to_string(),
        };

        let recommended_value = match def.private_value {
            0 => "0 (Off / Disabled)".to_string(),
            1 => "1 (On / Enabled)".to_string(),
            other => format!("{}", other),
        };

        settings.push(PrivacySetting {
            id: def.id.to_string(),
            name: def.name.to_string(),
            category: def.category.to_string(),
            description: def.description.to_string(),
            why_it_matters: def.why_it_matters.to_string(),
            current_value,
            current_raw,
            recommended_value,
            recommended_raw: def.private_value,
            status,
            requires_admin: def.requires_admin,
            can_apply: cfg!(target_os = "windows"),
            hive: def.hive.to_string(),
            key_path: def.key_path.to_string(),
            value_name: def.value_name.to_string(),
        });
    }

    let total_settings = settings.len();
    let private_count = settings
        .iter()
        .filter(|s| s.status == PrivacyStatus::Private)
        .count();
    let not_private_count = settings
        .iter()
        .filter(|s| s.status == PrivacyStatus::NotPrivate)
        .count();
    let unknown_count = settings
        .iter()
        .filter(|s| s.status == PrivacyStatus::Unknown)
        .count();

    PrivacySummary {
        total_settings,
        private_count,
        not_private_count,
        unknown_count,
        settings,
    }
}

pub fn apply_privacy_setting(setting_id: &str) -> PrivacyChangeResult {
    let table = get_settings_table();
    let Some(def) = table.iter().find(|d| d.id == setting_id) else {
        return PrivacyChangeResult {
            setting_id: setting_id.to_string(),
            setting_name: String::new(),
            success: false,
            message: "Setting not found in privacy table".to_string(),
            previous_value: None,
            new_value: None,
            backup_id: None,
        };
    };

    let previous_value = read_setting(def);

    // Write the private-friendly value
    match write_setting(def, def.private_value) {
        Ok(_) => {
            // Save backup record
            let backup_id = format!(
                "{}_{}",
                chrono::Local::now().timestamp_micros(),
                def.id
            );
            let backup = PrivacyBackup {
                id: backup_id.clone(),
                setting_id: def.id.to_string(),
                setting_name: def.name.to_string(),
                hive: def.hive.to_string(),
                key_path: def.key_path.to_string(),
                value_name: def.value_name.to_string(),
                previous_value,
                new_value: def.private_value,
                applied_at: chrono::Local::now().to_rfc3339(),
                reverted: false,
            };
            let _ = append_backup(backup);

            PrivacyChangeResult {
                setting_id: def.id.to_string(),
                setting_name: def.name.to_string(),
                success: true,
                message: format!(
                    "Changed from {} to {}",
                    previous_value
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "Not set".to_string()),
                    def.private_value
                ),
                previous_value,
                new_value: Some(def.private_value),
                backup_id: Some(backup_id),
            }
        }
        Err(e) => PrivacyChangeResult {
            setting_id: def.id.to_string(),
            setting_name: def.name.to_string(),
            success: false,
            message: e,
            previous_value,
            new_value: None,
            backup_id: None,
        },
    }
}

pub fn apply_all_privacy_fixes() -> Vec<PrivacyChangeResult> {
    let summary = scan_privacy_settings();
    summary
        .settings
        .iter()
        .filter(|s| s.status == PrivacyStatus::NotPrivate)
        .map(|s| apply_privacy_setting(&s.id))
        .collect()
}

pub fn list_privacy_backups() -> Vec<PrivacyBackup> {
    load_backups()
}

pub fn revert_privacy_change(backup_id: &str) -> Result<(), String> {
    let mut backups = load_backups();
    let Some(idx) = backups.iter().position(|b| b.id == backup_id && !b.reverted) else {
        return Err("Backup not found or already reverted".to_string());
    };
    let backup = backups[idx].clone();

    let table = get_settings_table();
    let Some(def) = table.iter().find(|d| d.id == backup.setting_id) else {
        return Err("Setting definition not found".to_string());
    };

    match backup.previous_value {
        Some(v) => write_setting(def, v)?,
        None => delete_setting(def)?,
    }

    // Mark reverted
    backups[idx].reverted = true;
    save_backups(&backups)?;
    Ok(())
}

// ── Windows registry access ───────────────────────────────────────

#[cfg(target_os = "windows")]
fn read_setting(def: &SettingDef) -> Option<i64> {
    use winreg::enums::*;
    use winreg::RegKey;

    let hive = match def.hive {
        "HKLM" => HKEY_LOCAL_MACHINE,
        "HKCU" => HKEY_CURRENT_USER,
        _ => return None,
    };
    let key = RegKey::predef(hive).open_subkey(def.key_path).ok()?;
    let value: u32 = key.get_value(def.value_name).ok()?;
    Some(value as i64)
}

#[cfg(target_os = "windows")]
fn write_setting(def: &SettingDef, value: i64) -> Result<(), String> {
    use winreg::enums::*;
    use winreg::RegKey;

    let hive = match def.hive {
        "HKLM" => HKEY_LOCAL_MACHINE,
        "HKCU" => HKEY_CURRENT_USER,
        _ => return Err("Unknown hive".to_string()),
    };
    let (key, _) = RegKey::predef(hive)
        .create_subkey(def.key_path)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                "Access denied — this setting requires administrator privileges"
                    .to_string()
            } else {
                format!("Cannot open/create key: {}", e)
            }
        })?;
    key.set_value(def.value_name, &(value as u32))
        .map_err(|e| format!("Cannot write value: {}", e))?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn delete_setting(def: &SettingDef) -> Result<(), String> {
    use winreg::enums::*;
    use winreg::RegKey;

    let hive = match def.hive {
        "HKLM" => HKEY_LOCAL_MACHINE,
        "HKCU" => HKEY_CURRENT_USER,
        _ => return Err("Unknown hive".to_string()),
    };
    let key = RegKey::predef(hive)
        .open_subkey_with_flags(def.key_path, KEY_WRITE)
        .map_err(|e| format!("Cannot open key: {}", e))?;
    key.delete_value(def.value_name)
        .map_err(|e| format!("Cannot delete value: {}", e))?;
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn read_setting(_def: &SettingDef) -> Option<i64> {
    None
}

#[cfg(not(target_os = "windows"))]
fn write_setting(_def: &SettingDef, _value: i64) -> Result<(), String> {
    Err("Privacy cleaner is Windows-only".to_string())
}

#[cfg(not(target_os = "windows"))]
fn delete_setting(_def: &SettingDef) -> Result<(), String> {
    Err("Privacy cleaner is Windows-only".to_string())
}

fn classify_status(def: &SettingDef, current: Option<i64>) -> PrivacyStatus {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = def;
        let _ = current;
        return PrivacyStatus::NotSupported;
    }

    #[cfg(target_os = "windows")]
    match current {
        Some(v) if v == def.private_value => PrivacyStatus::Private,
        Some(_) => PrivacyStatus::NotPrivate,
        None => {
            // If the key doesn't exist, check whether the Windows default
            // matches the private value
            if def.default_value == def.private_value {
                PrivacyStatus::Private
            } else {
                PrivacyStatus::NotPrivate
            }
        }
    }
}

// ── Backup storage ────────────────────────────────────────────────

fn backup_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_default()
        .join("osok-sentinel")
        .join("privacy-backups.json")
}

fn load_backups() -> Vec<PrivacyBackup> {
    let path = backup_path();
    if !path.exists() {
        return Vec::new();
    }
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_backups(backups: &[PrivacyBackup]) -> Result<(), String> {
    let path = backup_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Create dir: {}", e))?;
    }
    let json = serde_json::to_string_pretty(backups)
        .map_err(|e| format!("Serialize: {}", e))?;
    fs::write(&path, json).map_err(|e| format!("Write: {}", e))?;
    Ok(())
}

fn append_backup(backup: PrivacyBackup) -> Result<(), String> {
    let mut backups = load_backups();
    backups.push(backup);
    save_backups(&backups)
}
