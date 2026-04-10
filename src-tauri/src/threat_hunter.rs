use crate::config;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ThreatLevel {
    Clean,
    Suspicious,
    Malicious,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SuspiciousEntry {
    pub id: String,
    pub category: String,
    pub name: String,
    pub path: String,
    pub reason: String,
    pub threat_level: ThreatLevel,
    pub is_signed: Option<bool>,
    pub publisher: Option<String>,
    pub size_bytes: Option<u64>,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreatScanResult {
    pub scanned_at: String,
    pub unsigned_binaries: Vec<SuspiciousEntry>,
    pub suspicious_tasks: Vec<SuspiciousEntry>,
    pub suspicious_persistence: Vec<SuspiciousEntry>,
    pub hosts_file_entries: Vec<SuspiciousEntry>,
    pub dns_anomalies: Vec<SuspiciousEntry>,
    pub total_threats: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirusTotalResult {
    pub sha256: String,
    pub malicious_count: u32,
    pub suspicious_count: u32,
    pub harmless_count: u32,
    pub undetected_count: u32,
    pub threat_level: ThreatLevel,
    pub verdict: String,
    pub permalink: Option<String>,
    pub scan_date: Option<String>,
}

/// Run all threat-hunting checks
pub fn scan_for_threats() -> ThreatScanResult {
    let unsigned_binaries = find_unsigned_binaries_in_user_dirs();
    let suspicious_tasks = find_suspicious_scheduled_tasks();
    let suspicious_persistence = find_suspicious_persistence();
    let hosts_file_entries = check_hosts_file();
    let dns_anomalies = check_dns_config();

    let total_threats = unsigned_binaries.len()
        + suspicious_tasks.len()
        + suspicious_persistence.len()
        + hosts_file_entries.len()
        + dns_anomalies.len();

    ThreatScanResult {
        scanned_at: chrono::Local::now()
            .format("%Y-%m-%d %H:%M:%S")
            .to_string(),
        unsigned_binaries,
        suspicious_tasks,
        suspicious_persistence,
        hosts_file_entries,
        dns_anomalies,
        total_threats,
    }
}

/// Compute SHA-256 hash of a file
pub fn hash_file(path: &str) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("Failed to open: {}", e))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("Read error: {}", e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(hex::encode(digest))
}

/// Query VirusTotal for a file hash
pub fn virustotal_lookup(sha256: &str) -> Result<VirusTotalResult, String> {
    let api_key = config::get_virustotal_key()
        .ok_or_else(|| "No VirusTotal API key configured".to_string())?;

    if api_key.trim().is_empty() {
        return Err("VirusTotal API key is empty".to_string());
    }

    let url = format!("https://www.virustotal.com/api/v3/files/{}", sha256);

    let response = ureq::get(&url)
        .set("x-apikey", &api_key)
        .call();

    match response {
        Ok(resp) => {
            let json: serde_json::Value = resp
                .into_json()
                .map_err(|e| format!("Failed to parse JSON: {}", e))?;

            let stats = &json["data"]["attributes"]["last_analysis_stats"];
            let malicious = stats["malicious"].as_u64().unwrap_or(0) as u32;
            let suspicious = stats["suspicious"].as_u64().unwrap_or(0) as u32;
            let harmless = stats["harmless"].as_u64().unwrap_or(0) as u32;
            let undetected = stats["undetected"].as_u64().unwrap_or(0) as u32;

            let threat_level = if malicious >= 3 {
                ThreatLevel::Malicious
            } else if malicious >= 1 || suspicious >= 3 {
                ThreatLevel::Suspicious
            } else if harmless > 0 {
                ThreatLevel::Clean
            } else {
                ThreatLevel::Unknown
            };

            let verdict = if malicious > 0 {
                format!("{} engines flagged as malicious", malicious)
            } else if suspicious > 0 {
                format!("{} engines flagged as suspicious", suspicious)
            } else if harmless > 0 {
                format!("{} engines rated harmless", harmless)
            } else {
                "No detections".to_string()
            };

            let scan_date = json["data"]["attributes"]["last_analysis_date"]
                .as_i64()
                .and_then(|ts| chrono::DateTime::from_timestamp(ts, 0))
                .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string());

            Ok(VirusTotalResult {
                sha256: sha256.to_string(),
                malicious_count: malicious,
                suspicious_count: suspicious,
                harmless_count: harmless,
                undetected_count: undetected,
                threat_level,
                verdict,
                permalink: Some(format!(
                    "https://www.virustotal.com/gui/file/{}",
                    sha256
                )),
                scan_date,
            })
        }
        Err(ureq::Error::Status(404, _)) => Ok(VirusTotalResult {
            sha256: sha256.to_string(),
            malicious_count: 0,
            suspicious_count: 0,
            harmless_count: 0,
            undetected_count: 0,
            threat_level: ThreatLevel::Unknown,
            verdict: "File not in VirusTotal database".to_string(),
            permalink: None,
            scan_date: None,
        }),
        Err(ureq::Error::Status(401, _)) => {
            Err("Invalid VirusTotal API key".to_string())
        }
        Err(ureq::Error::Status(429, _)) => {
            Err("VirusTotal rate limit exceeded (500/day free tier)".to_string())
        }
        Err(e) => Err(format!("VirusTotal request failed: {}", e)),
    }
}

/// Scan a file by hashing it and querying VirusTotal
pub fn scan_file_with_virustotal(path: &str) -> Result<VirusTotalResult, String> {
    let hash = hash_file(path)?;
    virustotal_lookup(&hash)
}

// ── Detection implementations ────────────────────────────────────

fn find_unsigned_binaries_in_user_dirs() -> Vec<SuspiciousEntry> {
    let mut results = Vec::new();
    let user_writable_dirs = get_user_writable_dirs();

    for dir in user_writable_dirs {
        if !Path::new(&dir).exists() {
            continue;
        }

        for entry in WalkDir::new(&dir)
            .max_depth(3)
            .into_iter()
            .filter_map(|e| e.ok())
            .take(500)
        {
            if !entry.file_type().is_file() {
                continue;
            }

            let path = entry.path();
            let is_executable = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| {
                    matches!(
                        e.to_lowercase().as_str(),
                        "exe" | "dll" | "scr" | "bat" | "cmd" | "ps1" | "vbs" | "js"
                    )
                })
                .unwrap_or(false);

            if !is_executable {
                continue;
            }

            let path_str = path.to_string_lossy().to_string();
            let size = entry.metadata().map(|m| m.len()).ok();

            #[cfg(target_os = "windows")]
            let signed = check_signature_windows(&path_str);
            #[cfg(not(target_os = "windows"))]
            let signed: Option<bool> = None;

            // Only flag if definitely unsigned
            if matches!(signed, Some(false)) {
                let name = path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();

                results.push(SuspiciousEntry {
                    id: format!("unsigned_{}", sanitize_id(&path_str)),
                    category: "Unsigned Binary".to_string(),
                    name,
                    path: path_str,
                    reason: format!(
                        "Unsigned executable in user-writable directory ({}). \
                         Malware often lives in these locations.",
                        dir
                    ),
                    threat_level: ThreatLevel::Suspicious,
                    is_signed: Some(false),
                    publisher: None,
                    size_bytes: size,
                    sha256: None,
                });
            }

            if results.len() >= 100 {
                return results;
            }
        }
    }

    results
}

fn get_user_writable_dirs() -> Vec<String> {
    let mut dirs = Vec::new();

    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            dirs.push(appdata);
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            dirs.push(local.clone());
            dirs.push(format!("{}\\Temp", local));
        }
        if let Ok(temp) = std::env::var("TEMP") {
            dirs.push(temp);
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            dirs.push(format!("{}\\Downloads", profile));
        }
        dirs.push("C:\\ProgramData".to_string());
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(home) = std::env::var("HOME") {
            dirs.push(format!("{}/Downloads", home));
            dirs.push(format!("{}/.local", home));
            dirs.push(format!("{}/.config", home));
        }
        dirs.push("/tmp".to_string());
    }

    dirs
}

#[cfg(target_os = "windows")]
fn check_signature_windows(path: &str) -> Option<bool> {
    let script = format!(
        "(Get-AuthenticodeSignature -LiteralPath '{}').Status",
        path.replace("'", "''")
    );
    let output = crate::shell::hidden_command("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let status = String::from_utf8_lossy(&output.stdout).trim().to_string();
    match status.as_str() {
        "Valid" => Some(true),
        "NotSigned" | "HashMismatch" | "NotTrusted" | "UnknownError" => Some(false),
        _ => None,
    }
}

fn find_suspicious_scheduled_tasks() -> Vec<SuspiciousEntry> {
    #[allow(unused_mut)]
    let mut results = Vec::new();

    #[cfg(target_os = "windows")]
    {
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
                let task_to_run = fields.get(8).unwrap_or(&"").trim_matches('"').to_string();
                let author = fields.get(7).unwrap_or(&"").trim_matches('"');
                let lower_cmd = task_to_run.to_lowercase();

                // Flag tasks running from suspicious locations
                let suspicious_locations = [
                    "\\appdata\\local\\temp",
                    "\\appdata\\roaming\\",
                    "\\temp\\",
                    "\\downloads\\",
                    "\\public\\",
                    "\\programdata\\",
                ];

                let reason = if suspicious_locations
                    .iter()
                    .any(|loc| lower_cmd.contains(loc))
                {
                    Some(format!(
                        "Scheduled task runs a binary from a user-writable location"
                    ))
                } else if lower_cmd.contains("powershell") && lower_cmd.contains("-enc") {
                    Some("Scheduled task runs encoded PowerShell (common malware technique)"
                        .to_string())
                } else if lower_cmd.contains("mshta") || lower_cmd.contains("regsvr32 /s /u /i:")
                {
                    Some("Scheduled task uses a known LOLBin abuse pattern".to_string())
                } else if author.is_empty()
                    && !task_name.starts_with("\\Microsoft\\")
                    && !lower_cmd.is_empty()
                {
                    None // Too noisy to flag all no-author tasks
                } else {
                    None
                };

                if let Some(reason) = reason {
                    results.push(SuspiciousEntry {
                        id: format!("task_{}", sanitize_id(&task_name)),
                        category: "Scheduled Task".to_string(),
                        name: task_name.clone(),
                        path: task_to_run.clone(),
                        reason,
                        threat_level: ThreatLevel::Suspicious,
                        is_signed: None,
                        publisher: if author.is_empty() {
                            None
                        } else {
                            Some(author.to_string())
                        },
                        size_bytes: None,
                        sha256: None,
                    });
                }
            }
        }
    }

    results
}

fn find_suspicious_persistence() -> Vec<SuspiciousEntry> {
    #[allow(unused_mut)]
    let mut results = Vec::new();

    #[cfg(target_os = "windows")]
    {
        use winreg::enums::*;
        use winreg::RegKey;

        let paths = [
            (
                HKEY_CURRENT_USER,
                "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                "HKCU\\Run",
            ),
            (
                HKEY_LOCAL_MACHINE,
                "Software\\Microsoft\\Windows\\CurrentVersion\\Run",
                "HKLM\\Run",
            ),
            (
                HKEY_CURRENT_USER,
                "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
                "HKCU\\RunOnce",
            ),
            (
                HKEY_LOCAL_MACHINE,
                "Software\\Microsoft\\Windows\\CurrentVersion\\RunOnce",
                "HKLM\\RunOnce",
            ),
            (
                HKEY_LOCAL_MACHINE,
                "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Shell Folders",
                "Shell Folders",
            ),
        ];

        for (hkey, path, display) in &paths {
            if let Ok(key) = RegKey::predef(*hkey).open_subkey(path) {
                for value in key.enum_values().filter_map(|v| v.ok()) {
                    let name = value.0.clone();
                    let command = format!("{:?}", value.1);
                    let lower = command.to_lowercase();

                    let suspicious_patterns = [
                        ("appdata\\local\\temp", "Runs from Temp folder"),
                        ("appdata\\roaming", "Runs from Roaming AppData"),
                        ("\\users\\public", "Runs from Public folder"),
                        ("powershell -enc", "Encoded PowerShell execution"),
                        ("powershell -ep bypass", "PowerShell execution policy bypass"),
                        ("mshta", "mshta.exe LOLBin"),
                        ("rundll32", "rundll32 with unusual arguments"),
                        ("regsvr32 /s /u /i", "regsvr32 scriptlet abuse"),
                        ("certutil -urlcache", "certutil download pattern"),
                        ("wscript", "WScript execution"),
                        ("cscript", "CScript execution"),
                    ];

                    for (pattern, reason_text) in &suspicious_patterns {
                        if lower.contains(pattern) {
                            results.push(SuspiciousEntry {
                                id: format!("persist_{}", sanitize_id(&name)),
                                category: format!("Persistence ({})", display),
                                name: name.clone(),
                                path: command.clone(),
                                reason: reason_text.to_string(),
                                threat_level: ThreatLevel::Suspicious,
                                is_signed: None,
                                publisher: None,
                                size_bytes: None,
                                sha256: None,
                            });
                            break;
                        }
                    }
                }
            }
        }
    }

    results
}

fn check_hosts_file() -> Vec<SuspiciousEntry> {
    let mut results = Vec::new();

    let hosts_path = get_hosts_path();
    let content = match std::fs::read_to_string(&hosts_path) {
        Ok(c) => c,
        Err(_) => return results,
    };

    for (line_num, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }

        let ip = parts[0];
        let hostnames: Vec<&str> = parts[1..].iter().copied().filter(|h| !h.starts_with('#')).collect();

        // Allow localhost mappings - these are normal
        let is_localhost_map = ip == "127.0.0.1" || ip == "::1" || ip == "0.0.0.0";
        let targets_localhost = hostnames.iter().all(|h| {
            h.eq_ignore_ascii_case("localhost")
                || h.ends_with(".localhost")
                || h.starts_with("ip6-")
                || h.eq_ignore_ascii_case("broadcasthost")
        });

        if is_localhost_map && targets_localhost {
            continue;
        }

        // Flag any non-default mapping
        for hostname in &hostnames {
            let reason = if ip == "127.0.0.1" || ip == "0.0.0.0" {
                format!(
                    "Hosts file blocks '{}'. This could be a legit ad-blocker or malware \
                     hijacking your DNS.",
                    hostname
                )
            } else {
                format!(
                    "Hosts file redirects '{}' to {}. Could be malware hijacking updates or banking sites.",
                    hostname, ip
                )
            };

            results.push(SuspiciousEntry {
                id: format!("hosts_{}", line_num),
                category: "Hosts File Entry".to_string(),
                name: hostname.to_string(),
                path: format!("{} → {}", ip, hostname),
                reason,
                threat_level: if ip.starts_with("127.") || ip == "0.0.0.0" {
                    ThreatLevel::Unknown
                } else {
                    ThreatLevel::Suspicious
                },
                is_signed: None,
                publisher: None,
                size_bytes: None,
                sha256: None,
            });
        }
    }

    results
}

fn get_hosts_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        PathBuf::from("C:\\Windows\\System32\\drivers\\etc\\hosts")
    }
    #[cfg(not(target_os = "windows"))]
    {
        PathBuf::from("/etc/hosts")
    }
}

fn check_dns_config() -> Vec<SuspiciousEntry> {
    #[allow(unused_mut)]
    let mut results = Vec::new();

    #[cfg(target_os = "windows")]
    {
        let script = "Get-DnsClientServerAddress -AddressFamily IPv4 | \
                      Where-Object { $_.ServerAddresses.Count -gt 0 } | \
                      Select-Object -ExpandProperty ServerAddresses";
        let output = crate::shell::hidden_command("powershell")
            .args(["-NoProfile", "-Command", script])
            .output();

        if let Ok(output) = output {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let suspicious_dns = [
                ("185.228.168", "CleanBrowsing (could be legit)"),
                ("198.54.117", "NameCheap (hijacked sites)"),
            ];

            for line in stdout.lines() {
                let ip = line.trim();
                if ip.is_empty() {
                    continue;
                }

                for (prefix, note) in &suspicious_dns {
                    if ip.starts_with(prefix) {
                        results.push(SuspiciousEntry {
                            id: format!("dns_{}", sanitize_id(ip)),
                            category: "DNS Server".to_string(),
                            name: ip.to_string(),
                            path: ip.to_string(),
                            reason: format!(
                                "Non-standard DNS server: {}. Verify this was set intentionally.",
                                note
                            ),
                            threat_level: ThreatLevel::Unknown,
                            is_signed: None,
                            publisher: None,
                            size_bytes: None,
                            sha256: None,
                        });
                    }
                }
            }
        }
    }

    results
}

fn sanitize_id(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .chars()
        .take(60)
        .collect()
}
