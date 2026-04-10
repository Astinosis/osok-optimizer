use serde::{Deserialize, Serialize};

/// Boot impact level for a startup item
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum BootImpact {
    High,
    Medium,
    Low,
    Unknown,
}

/// Where the startup entry comes from
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum StartupSource {
    RegistryHKCU,
    RegistryHKLM,
    TaskScheduler,
    StartupFolder,
    Service,
}

/// A single startup entry with full metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupEntry {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub command: String,
    pub source: StartupSource,
    pub source_path: String,
    pub enabled: bool,
    pub boot_impact: BootImpact,
    pub is_bloatware: bool,
    pub bloatware_reason: Option<String>,
    pub publisher: Option<String>,
}

/// Summary of what the optimizer would do
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootOptimizationSummary {
    pub total_items: usize,
    pub enabled_items: usize,
    pub disabled_items: usize,
    pub high_impact_count: usize,
    pub medium_impact_count: usize,
    pub low_impact_count: usize,
    pub bloatware_count: usize,
    pub estimated_current_boot_seconds: u32,
    pub estimated_optimized_boot_seconds: u32,
    pub items_recommended_to_disable: Vec<String>,
}

/// Result from toggling a startup item
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToggleResult {
    pub id: String,
    pub name: String,
    pub new_state: bool,
    pub success: bool,
    pub error: Option<String>,
}

// Known high-impact processes (heavy CPU/disk on startup)
const HIGH_IMPACT_NAMES: &[&str] = &[
    "onedrive",
    "teams",
    "discord",
    "spotify",
    "steam",
    "epicgameslauncher",
    "origin",
    "galaxyclient",
    "skype",
    "cortana",
    "gamebar",
    "xbox",
    "widgets",
    "msedge",
    "googlechrome",
    "firefox",
    "dropbox",
    "adobecreativecloud",
    "ccxprocess",
    "adobegclient",
    "itunes",
    "ituneshelper",
    "vmware",
    "virtualbox",
    "docker",
    "slack",
    "zoom",
    "webex",
    "anydesk",
    "teamviewer",
];

// Medium impact processes
const MEDIUM_IMPACT_NAMES: &[&str] = &[
    "securityhealthsystray",
    "windowssecurity",
    "realtek",
    "nvidia",
    "amd",
    "razer",
    "logitech",
    "corsair",
    "steelseries",
    "icue",
    "synapse",
    "ghub",
    "msiafterburner",
    "rtxvoice",
    "geforceexperience",
    "jusched",
    "javaupdatesched",
    "updaterui",
    "googletoolbar",
    "bingdesktop",
    "weatherbug",
    "mcafee",
    "norton",
    "avast",
    "avg",
    "bitdefender",
    "kaspersky",
    "malwarebytes",
];

// Windows 11 bloatware identifiers
const BLOATWARE_ENTRIES: &[(&str, &str)] = &[
    ("teams", "Microsoft Teams auto-starts and consumes 300+ MB RAM"),
    ("msteams", "Microsoft Teams auto-starts and consumes 300+ MB RAM"),
    ("microsoft teams", "Microsoft Teams auto-starts and consumes 300+ MB RAM"),
    ("cortana", "Cortana runs in background with no practical benefit on most PCs"),
    ("widgets", "Windows 11 Widgets service polls news/weather constantly"),
    ("widgetservice", "Windows 11 Widgets service polls news/weather constantly"),
    ("gamebar", "Xbox Game Bar overlay loads on every boot"),
    ("gamebarftserver", "Xbox Game Bar full-trust server"),
    ("xbox", "Xbox services run even if you don't game"),
    ("xboxgamemonitoring", "Xbox game monitoring runs persistently"),
    ("onedrive", "OneDrive syncs on startup, heavy disk I/O for several minutes"),
    ("microsoftonedrive", "OneDrive syncs on startup, heavy disk I/O for several minutes"),
    ("msedge", "Microsoft Edge preloads itself even when not your default browser"),
    ("microsoftedgeupdate", "Edge updater checks for updates at every boot"),
    ("copilot", "Windows Copilot loads AI services on startup"),
    ("phonelink", "Phone Link service runs even without a connected phone"),
    ("yourphone", "Your Phone app connects at startup"),
    ("skype", "Skype (legacy) auto-starts and is largely replaced by Teams"),
    ("bingwallpaper", "Bing Wallpaper changes desktop but phones home constantly"),
    ("microsofttodo", "Microsoft To-Do syncs on startup"),
    ("clipchamp", "Clipchamp video editor updater"),
];

/// Scan all startup entries across registry, task scheduler, and startup folders
pub fn scan_startup_entries() -> Vec<StartupEntry> {
    let mut entries = Vec::new();

    #[cfg(target_os = "windows")]
    {
        entries.extend(scan_registry_run_keys());
        entries.extend(scan_startup_folder());
        entries.extend(scan_task_scheduler());
        entries.extend(scan_windows_services());
    }

    #[cfg(not(target_os = "windows"))]
    {
        entries.extend(scan_linux_macos_startup());
    }

    // Enrich all entries with impact and bloatware info
    for entry in &mut entries {
        entry.boot_impact = estimate_boot_impact(&entry.name, &entry.command);
        let (is_bloat, reason) = check_bloatware(&entry.name, &entry.command);
        entry.is_bloatware = is_bloat;
        entry.bloatware_reason = reason;
    }

    // Deduplicate by name (keep the one from a higher-priority source)
    entries.sort_by(|a, b| source_priority(&a.source).cmp(&source_priority(&b.source)));
    let mut seen = std::collections::HashSet::new();
    entries.retain(|e| seen.insert(e.name.to_lowercase()));

    entries.sort_by(|a, b| {
        impact_order(&a.boot_impact)
            .cmp(&impact_order(&b.boot_impact))
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    entries
}

/// Build a before/after optimization summary
pub fn get_optimization_summary(entries: &[StartupEntry]) -> BootOptimizationSummary {
    let total_items = entries.len();
    let enabled_items = entries.iter().filter(|e| e.enabled).count();
    let disabled_items = total_items - enabled_items;

    let high_impact_count = entries
        .iter()
        .filter(|e| e.enabled && e.boot_impact == BootImpact::High)
        .count();
    let medium_impact_count = entries
        .iter()
        .filter(|e| e.enabled && e.boot_impact == BootImpact::Medium)
        .count();
    let low_impact_count = entries
        .iter()
        .filter(|e| e.enabled && e.boot_impact == BootImpact::Low)
        .count();
    let bloatware_count = entries.iter().filter(|e| e.enabled && e.is_bloatware).count();

    // Estimate boot time based on enabled startup items
    // Base Windows 11 boot: ~20 seconds with clean install
    // Each high-impact item adds ~8-15 seconds, medium ~3-6, low ~1-2
    let base_boot = 20u32;
    let current_overhead: u32 = entries
        .iter()
        .filter(|e| e.enabled)
        .map(|e| match e.boot_impact {
            BootImpact::High => 12,
            BootImpact::Medium => 4,
            BootImpact::Low => 1,
            BootImpact::Unknown => 2,
        })
        .sum();

    let estimated_current_boot_seconds = base_boot + current_overhead;

    // After optimization: only keep non-bloatware low/unknown items enabled
    let optimized_overhead: u32 = entries
        .iter()
        .filter(|e| e.enabled && !e.is_bloatware && e.boot_impact != BootImpact::High)
        .map(|e| match e.boot_impact {
            BootImpact::High => 12,
            BootImpact::Medium => 4,
            BootImpact::Low => 1,
            BootImpact::Unknown => 2,
        })
        .sum();

    let estimated_optimized_boot_seconds = base_boot + optimized_overhead;

    let items_recommended_to_disable: Vec<String> = entries
        .iter()
        .filter(|e| {
            e.enabled && (e.is_bloatware || e.boot_impact == BootImpact::High)
        })
        .map(|e| e.id.clone())
        .collect();

    BootOptimizationSummary {
        total_items,
        enabled_items,
        disabled_items,
        high_impact_count,
        medium_impact_count,
        low_impact_count,
        bloatware_count,
        estimated_current_boot_seconds,
        estimated_optimized_boot_seconds,
        items_recommended_to_disable,
    }
}

/// Toggle a startup entry on or off
pub fn toggle_startup_entry(entry: &StartupEntry, enable: bool) -> ToggleResult {
    let result = match entry.source {
        #[cfg(target_os = "windows")]
        StartupSource::RegistryHKCU => toggle_registry_entry(entry, enable, false),
        #[cfg(target_os = "windows")]
        StartupSource::RegistryHKLM => toggle_registry_entry(entry, enable, true),
        #[cfg(target_os = "windows")]
        StartupSource::TaskScheduler => toggle_task_scheduler_entry(entry, enable),
        #[cfg(target_os = "windows")]
        StartupSource::StartupFolder => toggle_startup_folder_entry(entry, enable),
        #[cfg(target_os = "windows")]
        StartupSource::Service => toggle_service_entry(entry, enable),
        #[cfg(not(target_os = "windows"))]
        _ => toggle_linux_macos_entry(entry, enable),
    };

    result
}

// ── Impact estimation ──────────────────────────────────────────────

fn estimate_boot_impact(name: &str, command: &str) -> BootImpact {
    let lower_name = name.to_lowercase();
    let lower_cmd = command.to_lowercase();

    for &high in HIGH_IMPACT_NAMES {
        if lower_name.contains(high) || lower_cmd.contains(high) {
            return BootImpact::High;
        }
    }

    for &medium in MEDIUM_IMPACT_NAMES {
        if lower_name.contains(medium) || lower_cmd.contains(medium) {
            return BootImpact::Medium;
        }
    }

    // Heuristics for unknown items
    if lower_cmd.contains("update") || lower_cmd.contains("updater") {
        return BootImpact::Medium;
    }
    if lower_cmd.contains("helper") || lower_cmd.contains("tray") {
        return BootImpact::Low;
    }

    BootImpact::Low
}

fn check_bloatware(name: &str, command: &str) -> (bool, Option<String>) {
    let lower_name = name.to_lowercase();
    let lower_cmd = command.to_lowercase();

    for &(pattern, reason) in BLOATWARE_ENTRIES {
        if lower_name.contains(pattern) || lower_cmd.contains(pattern) {
            return (true, Some(reason.to_string()));
        }
    }

    (false, None)
}

fn source_priority(source: &StartupSource) -> u8 {
    match source {
        StartupSource::RegistryHKCU => 0,
        StartupSource::RegistryHKLM => 1,
        StartupSource::TaskScheduler => 2,
        StartupSource::StartupFolder => 3,
        StartupSource::Service => 4,
    }
}

fn impact_order(impact: &BootImpact) -> u8 {
    match impact {
        BootImpact::High => 0,
        BootImpact::Medium => 1,
        BootImpact::Low => 2,
        BootImpact::Unknown => 3,
    }
}

// ── Windows-specific implementations ───────────────────────────────

#[cfg(target_os = "windows")]
fn scan_registry_run_keys() -> Vec<StartupEntry> {
    use winreg::enums::*;
    use winreg::RegKey;

    let mut entries = Vec::new();

    let sources = [
        (HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Run", StartupSource::RegistryHKCU, "HKCU\\...\\Run"),
        (HKEY_LOCAL_MACHINE, "Software\\Microsoft\\Windows\\CurrentVersion\\Run", StartupSource::RegistryHKLM, "HKLM\\...\\Run"),
    ];

    for (hkey, path, source, display_path) in &sources {
        if let Ok(key) = RegKey::predef(*hkey).open_subkey(path) {
            for value in key.enum_values().filter_map(|v| v.ok()) {
                let command = format!("{:?}", value.1);
                let name = value.0.clone();
                entries.push(StartupEntry {
                    id: format!("{}_{}",
                        match source {
                            StartupSource::RegistryHKCU => "hkcu",
                            StartupSource::RegistryHKLM => "hklm",
                            _ => "reg",
                        },
                        sanitize_id(&name)
                    ),
                    display_name: name.clone(),
                    name: name.clone(),
                    command,
                    source: source.clone(),
                    source_path: display_path.to_string(),
                    enabled: true,
                    boot_impact: BootImpact::Unknown,
                    is_bloatware: false,
                    bloatware_reason: None,
                    publisher: None,
                });
            }
        }

        // Also check disabled items in the "AutorunsDisabled" subkey (where we move them)
        let disabled_path = format!("{}\\AutorunsDisabled", path);
        if let Ok(key) = RegKey::predef(*hkey).open_subkey(&disabled_path) {
            for value in key.enum_values().filter_map(|v| v.ok()) {
                let command = format!("{:?}", value.1);
                let name = value.0.clone();
                entries.push(StartupEntry {
                    id: format!("{}_{}",
                        match source {
                            StartupSource::RegistryHKCU => "hkcu",
                            StartupSource::RegistryHKLM => "hklm",
                            _ => "reg",
                        },
                        sanitize_id(&name)
                    ),
                    display_name: name.clone(),
                    name: name.clone(),
                    command,
                    source: source.clone(),
                    source_path: format!("{} (disabled)", display_path),
                    enabled: false,
                    boot_impact: BootImpact::Unknown,
                    is_bloatware: false,
                    bloatware_reason: None,
                    publisher: None,
                });
            }
        }
    }

    entries
}

#[cfg(target_os = "windows")]
fn scan_startup_folder() -> Vec<StartupEntry> {
    let mut entries = Vec::new();

    if let Ok(appdata) = std::env::var("APPDATA") {
        let startup_folder = format!(
            "{}\\Microsoft\\Windows\\Start Menu\\Programs\\Startup",
            appdata
        );
        if let Ok(dir_entries) = std::fs::read_dir(&startup_folder) {
            for entry in dir_entries.filter_map(|e| e.ok()) {
                let filename = entry.file_name().to_string_lossy().to_string();
                let path = entry.path().to_string_lossy().to_string();
                let name = filename
                    .trim_end_matches(".lnk")
                    .trim_end_matches(".url")
                    .to_string();

                entries.push(StartupEntry {
                    id: format!("folder_{}", sanitize_id(&name)),
                    display_name: name.clone(),
                    name,
                    command: path.clone(),
                    source: StartupSource::StartupFolder,
                    source_path: startup_folder.clone(),
                    enabled: true,
                    boot_impact: BootImpact::Unknown,
                    is_bloatware: false,
                    bloatware_reason: None,
                    publisher: None,
                });
            }
        }
    }

    entries
}

#[cfg(target_os = "windows")]
fn scan_task_scheduler() -> Vec<StartupEntry> {
    // Use schtasks command-line to enumerate tasks (more reliable than COM)
    let mut entries = Vec::new();

    let output = crate::shell::hidden_command("schtasks")
        .args(["/query", "/fo", "CSV", "/v", "/nh"])
        .output();

    if let Ok(output) = output {
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            let fields: Vec<&str> = line.split("\",\"").collect();
            if fields.len() < 9 {
                continue;
            }

            let task_name = fields[0].trim_matches('"').to_string();
            let status = fields.get(3).unwrap_or(&"").trim_matches('"');
            let task_to_run = fields.get(8).unwrap_or(&"").trim_matches('"').to_string();

            // Only include tasks that run at logon/startup
            let trigger = fields.get(5).unwrap_or(&"").trim_matches('"').to_lowercase();
            if !trigger.contains("logon")
                && !trigger.contains("startup")
                && !trigger.contains("boot")
            {
                continue;
            }

            // Skip system-critical Microsoft tasks
            if task_name.starts_with("\\Microsoft\\Windows\\")
                && !is_disableable_windows_task(&task_name)
            {
                continue;
            }

            let name = task_name
                .rsplit('\\')
                .next()
                .unwrap_or(&task_name)
                .to_string();

            entries.push(StartupEntry {
                id: format!("task_{}", sanitize_id(&name)),
                display_name: name.clone(),
                name,
                command: task_to_run,
                source: StartupSource::TaskScheduler,
                source_path: task_name,
                enabled: status != "Disabled",
                boot_impact: BootImpact::Unknown,
                is_bloatware: false,
                bloatware_reason: None,
                publisher: None,
            });
        }
    }

    entries
}

#[cfg(target_os = "windows")]
fn scan_windows_services() -> Vec<StartupEntry> {
    let mut entries = Vec::new();

    // Query services that are set to auto-start and are known bloatware
    let bloatware_services = [
        ("XblAuthManager", "Xbox Live Auth Manager", "xbox"),
        ("XblGameSave", "Xbox Live Game Save", "xbox"),
        ("XboxGipSvc", "Xbox Accessory Management", "xbox"),
        ("XboxNetApiSvc", "Xbox Live Networking", "xbox"),
        ("WpnService", "Windows Push Notifications", "widgets"),
    ];

    for (svc_name, display, _tag) in &bloatware_services {
        let output = crate::shell::hidden_command("sc")
            .args(["qc", svc_name])
            .output();

        if let Ok(output) = output {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let is_auto = stdout.contains("AUTO_START");

            if is_auto || stdout.contains("DEMAND_START") {
                entries.push(StartupEntry {
                    id: format!("svc_{}", sanitize_id(svc_name)),
                    display_name: display.to_string(),
                    name: svc_name.to_string(),
                    command: format!("Service: {}", svc_name),
                    source: StartupSource::Service,
                    source_path: format!("Services\\{}", svc_name),
                    enabled: is_auto,
                    boot_impact: BootImpact::Unknown,
                    is_bloatware: false,
                    bloatware_reason: None,
                    publisher: Some("Microsoft".to_string()),
                });
            }
        }
    }

    entries
}

#[cfg(target_os = "windows")]
fn is_disableable_windows_task(task_name: &str) -> bool {
    let disableable = [
        "MicrosoftEdge",
        "OneDrive",
        "Teams",
        "XblGameSave",
        "Cortana",
        "Widgets",
        "Copilot",
        "GameBar",
        "BgTaskRegistrationMaintenanceTask",
        "Consolidator",
        "FamilySafety",
        "MapsToast",
    ];
    disableable
        .iter()
        .any(|d| task_name.to_lowercase().contains(&d.to_lowercase()))
}

#[cfg(target_os = "windows")]
fn toggle_registry_entry(entry: &StartupEntry, enable: bool, is_hklm: bool) -> ToggleResult {
    use winreg::enums::*;
    use winreg::RegKey;

    let hkey = if is_hklm {
        HKEY_LOCAL_MACHINE
    } else {
        HKEY_CURRENT_USER
    };

    let run_path = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    let disabled_path = format!("{}\\AutorunsDisabled", run_path);

    let (from_path, to_path) = if enable {
        (disabled_path.as_str(), run_path)
    } else {
        (run_path, disabled_path.as_str())
    };

    // Read value from source key
    let value_result = RegKey::predef(hkey)
        .open_subkey(from_path)
        .and_then(|key| key.get_raw_value(&entry.name));

    match value_result {
        Ok(value) => {
            // Ensure destination key exists
            let dest_key = RegKey::predef(hkey)
                .create_subkey(to_path)
                .map(|(key, _)| key);

            match dest_key {
                Ok(dest) => {
                    // Write to destination
                    if let Err(e) = dest.set_raw_value(&entry.name, &value) {
                        return ToggleResult {
                            id: entry.id.clone(),
                            name: entry.name.clone(),
                            new_state: !enable,
                            success: false,
                            error: Some(format!("Failed to write: {}", e)),
                        };
                    }
                    // Delete from source
                    if let Ok(source) = RegKey::predef(hkey).open_subkey_with_flags(from_path, KEY_WRITE) {
                        let _ = source.delete_value(&entry.name);
                    }

                    ToggleResult {
                        id: entry.id.clone(),
                        name: entry.name.clone(),
                        new_state: enable,
                        success: true,
                        error: None,
                    }
                }
                Err(e) => ToggleResult {
                    id: entry.id.clone(),
                    name: entry.name.clone(),
                    new_state: !enable,
                    success: false,
                    error: Some(format!("Failed to create key: {}", e)),
                },
            }
        }
        Err(e) => ToggleResult {
            id: entry.id.clone(),
            name: entry.name.clone(),
            new_state: !enable,
            success: false,
            error: Some(format!("Entry not found in registry: {}", e)),
        },
    }
}

#[cfg(target_os = "windows")]
fn toggle_task_scheduler_entry(entry: &StartupEntry, enable: bool) -> ToggleResult {
    let action = if enable { "/enable" } else { "/disable" };
    let output = crate::shell::hidden_command("schtasks")
        .args(["/change", "/tn", &entry.source_path, action])
        .output();

    match output {
        Ok(out) => {
            if out.status.success() {
                ToggleResult {
                    id: entry.id.clone(),
                    name: entry.name.clone(),
                    new_state: enable,
                    success: true,
                    error: None,
                }
            } else {
                ToggleResult {
                    id: entry.id.clone(),
                    name: entry.name.clone(),
                    new_state: !enable,
                    success: false,
                    error: Some(String::from_utf8_lossy(&out.stderr).to_string()),
                }
            }
        }
        Err(e) => ToggleResult {
            id: entry.id.clone(),
            name: entry.name.clone(),
            new_state: !enable,
            success: false,
            error: Some(format!("Failed to run schtasks: {}", e)),
        },
    }
}

#[cfg(target_os = "windows")]
fn toggle_startup_folder_entry(entry: &StartupEntry, enable: bool) -> ToggleResult {
    let appdata = std::env::var("APPDATA").unwrap_or_default();
    let startup_dir = format!(
        "{}\\Microsoft\\Windows\\Start Menu\\Programs\\Startup",
        appdata
    );
    let disabled_dir = format!("{}\\Startup_Disabled", appdata);

    if !enable {
        // Move file from startup to disabled folder
        let _ = std::fs::create_dir_all(&disabled_dir);
        let filename = std::path::Path::new(&entry.command)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let dest = format!("{}\\{}", disabled_dir, filename);

        match std::fs::rename(&entry.command, &dest) {
            Ok(_) => ToggleResult {
                id: entry.id.clone(),
                name: entry.name.clone(),
                new_state: false,
                success: true,
                error: None,
            },
            Err(e) => ToggleResult {
                id: entry.id.clone(),
                name: entry.name.clone(),
                new_state: true,
                success: false,
                error: Some(format!("Failed to move: {}", e)),
            },
        }
    } else {
        // Move file back to startup folder
        let filename = std::path::Path::new(&entry.command)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let disabled_file = format!("{}\\{}", disabled_dir, filename);
        let dest = format!("{}\\{}", startup_dir, filename);

        match std::fs::rename(&disabled_file, &dest) {
            Ok(_) => ToggleResult {
                id: entry.id.clone(),
                name: entry.name.clone(),
                new_state: true,
                success: true,
                error: None,
            },
            Err(e) => ToggleResult {
                id: entry.id.clone(),
                name: entry.name.clone(),
                new_state: false,
                success: false,
                error: Some(format!("Failed to restore: {}", e)),
            },
        }
    }
}

#[cfg(target_os = "windows")]
fn toggle_service_entry(entry: &StartupEntry, enable: bool) -> ToggleResult {
    let start_type = if enable { "auto" } else { "demand" };
    let output = crate::shell::hidden_command("sc")
        .args(["config", &entry.name, &format!("start={}", start_type)])
        .output();

    match output {
        Ok(out) => {
            if out.status.success() {
                ToggleResult {
                    id: entry.id.clone(),
                    name: entry.name.clone(),
                    new_state: enable,
                    success: true,
                    error: None,
                }
            } else {
                ToggleResult {
                    id: entry.id.clone(),
                    name: entry.name.clone(),
                    new_state: !enable,
                    success: false,
                    error: Some(String::from_utf8_lossy(&out.stderr).to_string()),
                }
            }
        }
        Err(e) => ToggleResult {
            id: entry.id.clone(),
            name: entry.name.clone(),
            new_state: !enable,
            success: false,
            error: Some(format!("Failed to run sc: {}", e)),
        },
    }
}

// ── Linux/macOS fallback ───────────────────────────────────────────

#[cfg(not(target_os = "windows"))]
fn scan_linux_macos_startup() -> Vec<StartupEntry> {
    let mut entries = Vec::new();
    let home = std::env::var("HOME").unwrap_or_default();

    // XDG autostart on Linux
    let autostart_dirs = vec![
        format!("{}/.config/autostart", home),
        "/etc/xdg/autostart".to_string(),
    ];

    for dir in autostart_dirs {
        if let Ok(dir_entries) = std::fs::read_dir(&dir) {
            for entry in dir_entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                    continue;
                }

                let content = std::fs::read_to_string(&path).unwrap_or_default();
                let name = content
                    .lines()
                    .find(|l| l.starts_with("Name="))
                    .map(|l| l.trim_start_matches("Name=").to_string())
                    .unwrap_or_else(|| {
                        path.file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string()
                    });

                let exec = content
                    .lines()
                    .find(|l| l.starts_with("Exec="))
                    .map(|l| l.trim_start_matches("Exec=").to_string())
                    .unwrap_or_default();

                let hidden = content
                    .lines()
                    .find(|l| l.starts_with("Hidden="))
                    .map(|l| l.contains("true"))
                    .unwrap_or(false);

                entries.push(StartupEntry {
                    id: format!("autostart_{}", sanitize_id(&name)),
                    display_name: name.clone(),
                    name,
                    command: exec,
                    source: StartupSource::StartupFolder,
                    source_path: path.to_string_lossy().to_string(),
                    enabled: !hidden,
                    boot_impact: BootImpact::Unknown,
                    is_bloatware: false,
                    bloatware_reason: None,
                    publisher: None,
                });
            }
        }
    }

    // macOS Launch Agents
    #[cfg(target_os = "macos")]
    {
        let launch_dirs = vec![
            format!("{}/Library/LaunchAgents", home),
            "/Library/LaunchAgents".to_string(),
        ];

        for dir in launch_dirs {
            if let Ok(dir_entries) = std::fs::read_dir(&dir) {
                for entry in dir_entries.filter_map(|e| e.ok()) {
                    let name = entry
                        .path()
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string();

                    entries.push(StartupEntry {
                        id: format!("launchagent_{}", sanitize_id(&name)),
                        display_name: name.clone(),
                        name,
                        command: entry.path().to_string_lossy().to_string(),
                        source: StartupSource::StartupFolder,
                        source_path: dir.clone(),
                        enabled: true,
                        boot_impact: BootImpact::Unknown,
                        is_bloatware: false,
                        bloatware_reason: None,
                        publisher: None,
                    });
                }
            }
        }
    }

    entries
}

#[cfg(not(target_os = "windows"))]
fn toggle_linux_macos_entry(entry: &StartupEntry, enable: bool) -> ToggleResult {
    let path = std::path::Path::new(&entry.source_path);

    if path.extension().and_then(|e| e.to_str()) == Some("desktop") {
        // Toggle .desktop file by setting Hidden=true/false
        match std::fs::read_to_string(path) {
            Ok(content) => {
                let new_content = if content.contains("Hidden=") {
                    content
                        .lines()
                        .map(|l| {
                            if l.starts_with("Hidden=") {
                                if enable { "Hidden=false" } else { "Hidden=true" }
                            } else {
                                l
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                } else {
                    format!(
                        "{}\nHidden={}",
                        content,
                        if enable { "false" } else { "true" }
                    )
                };

                match std::fs::write(path, new_content) {
                    Ok(_) => ToggleResult {
                        id: entry.id.clone(),
                        name: entry.name.clone(),
                        new_state: enable,
                        success: true,
                        error: None,
                    },
                    Err(e) => ToggleResult {
                        id: entry.id.clone(),
                        name: entry.name.clone(),
                        new_state: !enable,
                        success: false,
                        error: Some(format!("Failed to write: {}", e)),
                    },
                }
            }
            Err(e) => ToggleResult {
                id: entry.id.clone(),
                name: entry.name.clone(),
                new_state: !enable,
                success: false,
                error: Some(format!("Failed to read: {}", e)),
            },
        }
    } else {
        ToggleResult {
            id: entry.id.clone(),
            name: entry.name.clone(),
            new_state: !enable,
            success: false,
            error: Some("Unsupported entry type for toggle".to_string()),
        }
    }
}

fn sanitize_id(name: &str) -> String {
    name.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect()
}
