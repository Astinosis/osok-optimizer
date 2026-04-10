use serde::Serialize;
use sysinfo::System;

#[derive(Debug, Serialize, Clone)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub cpu_usage: f32,
    pub memory_mb: f64,
    pub status: String,
}

#[derive(Debug, Serialize, Clone)]
pub struct StartupItem {
    pub name: String,
    pub command: String,
    pub location: String,
    pub enabled: bool,
}

pub fn get_running_processes() -> Vec<ProcessInfo> {
    let mut sys = System::new_all();
    sys.refresh_all();

    let mut processes: Vec<ProcessInfo> = sys
        .processes()
        .iter()
        .map(|(pid, process)| ProcessInfo {
            pid: pid.as_u32(),
            name: process.name().to_string_lossy().to_string(),
            cpu_usage: process.cpu_usage(),
            memory_mb: process.memory() as f64 / 1024.0 / 1024.0,
            status: format!("{:?}", process.status()),
        })
        .collect();

    processes.sort_by(|a, b| {
        b.cpu_usage
            .partial_cmp(&a.cpu_usage)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    processes
}

pub fn get_startup_items() -> Vec<StartupItem> {
    let mut items = Vec::new();

    #[cfg(target_os = "windows")]
    {
        items.extend(get_windows_startup_items());
    }

    #[cfg(target_os = "linux")]
    {
        items.extend(get_linux_startup_items());
    }

    #[cfg(target_os = "macos")]
    {
        items.extend(get_macos_startup_items());
    }

    items
}

#[cfg(target_os = "windows")]
fn get_windows_startup_items() -> Vec<StartupItem> {
    use winreg::enums::*;
    use winreg::RegKey;

    let mut items = Vec::new();

    let registry_paths = [
        (HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Run", "HKCU\\Run"),
        (HKEY_LOCAL_MACHINE, "Software\\Microsoft\\Windows\\CurrentVersion\\Run", "HKLM\\Run"),
    ];

    for (hkey, path, location) in &registry_paths {
        if let Ok(key) = RegKey::predef(*hkey).open_subkey(path) {
            for value in key.enum_values().filter_map(|v| v.ok()) {
                items.push(StartupItem {
                    name: value.0.clone(),
                    command: format!("{:?}", value.1),
                    location: location.to_string(),
                    enabled: true,
                });
            }
        }
    }

    // Also check startup folder
    if let Ok(appdata) = std::env::var("APPDATA") {
        let startup_folder = format!(
            "{}\\Microsoft\\Windows\\Start Menu\\Programs\\Startup",
            appdata
        );
        if let Ok(entries) = std::fs::read_dir(&startup_folder) {
            for entry in entries.filter_map(|e| e.ok()) {
                let name = entry.file_name().to_string_lossy().to_string();
                items.push(StartupItem {
                    name: name.clone(),
                    command: entry.path().to_string_lossy().to_string(),
                    location: "Startup Folder".to_string(),
                    enabled: true,
                });
            }
        }
    }

    items
}

#[cfg(target_os = "linux")]
fn get_linux_startup_items() -> Vec<StartupItem> {
    let mut items = Vec::new();

    // Check XDG autostart directories
    let autostart_dirs = vec![
        format!(
            "{}/.config/autostart",
            std::env::var("HOME").unwrap_or_default()
        ),
        "/etc/xdg/autostart".to_string(),
    ];

    for dir in autostart_dirs {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) == Some("desktop") {
                    let name = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Unknown")
                        .to_string();

                    let content = std::fs::read_to_string(&path).unwrap_or_default();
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

                    items.push(StartupItem {
                        name,
                        command: exec,
                        location: dir.clone(),
                        enabled: !hidden,
                    });
                }
            }
        }
    }

    // Check systemd user services
    let user_services = format!(
        "{}/.config/systemd/user",
        std::env::var("HOME").unwrap_or_default()
    );
    if let Ok(entries) = std::fs::read_dir(&user_services) {
        for entry in entries.filter_map(|e| e.ok()) {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".service") {
                items.push(StartupItem {
                    name: name.trim_end_matches(".service").to_string(),
                    command: entry.path().to_string_lossy().to_string(),
                    location: "systemd user".to_string(),
                    enabled: true,
                });
            }
        }
    }

    items
}

#[cfg(target_os = "macos")]
fn get_macos_startup_items() -> Vec<StartupItem> {
    let mut items = Vec::new();

    let launch_dirs = vec![
        format!(
            "{}/Library/LaunchAgents",
            std::env::var("HOME").unwrap_or_default()
        ),
        "/Library/LaunchAgents".to_string(),
        "/Library/LaunchDaemons".to_string(),
    ];

    for dir in launch_dirs {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let name = entry
                    .path()
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Unknown")
                    .to_string();

                items.push(StartupItem {
                    name,
                    command: entry.path().to_string_lossy().to_string(),
                    location: dir.clone(),
                    enabled: true,
                });
            }
        }
    }

    items
}

pub fn kill_process(pid: u32) -> Result<(), String> {
    let sys = System::new_all();
    let pid = sysinfo::Pid::from_u32(pid);

    if let Some(process) = sys.process(pid) {
        if process.kill() {
            Ok(())
        } else {
            Err(format!("Failed to kill process {}", pid))
        }
    } else {
        Err(format!("Process {} not found", pid))
    }
}
