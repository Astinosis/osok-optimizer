use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefenderStatus {
    pub is_running: bool,
    pub real_time_protection: bool,
    pub antivirus_enabled: bool,
    pub antispyware_enabled: bool,
    pub behavior_monitor_enabled: bool,
    pub signature_version: String,
    pub signature_age_days: Option<i32>,
    pub engine_version: String,
    pub last_quick_scan: Option<String>,
    pub last_full_scan: Option<String>,
    pub computer_state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThreatRecord {
    pub threat_id: String,
    pub threat_name: String,
    pub severity: String,
    pub category: String,
    pub detection_time: String,
    pub resources: Vec<String>,
    pub action_success: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOperation {
    pub scan_type: String,
    pub started: bool,
    pub message: String,
}

pub fn get_defender_status() -> DefenderStatus {
    #[cfg(target_os = "windows")]
    {
        get_defender_status_windows()
    }

    #[cfg(not(target_os = "windows"))]
    {
        DefenderStatus {
            is_running: false,
            real_time_protection: false,
            antivirus_enabled: false,
            antispyware_enabled: false,
            behavior_monitor_enabled: false,
            signature_version: "N/A".to_string(),
            signature_age_days: None,
            engine_version: "N/A".to_string(),
            last_quick_scan: None,
            last_full_scan: None,
            computer_state: "Windows Defender not available on this platform".to_string(),
        }
    }
}

pub fn run_quick_scan() -> ScanOperation {
    #[cfg(target_os = "windows")]
    {
        let result = crate::shell::hidden_command(get_mpcmdrun_path())
            .args(["-Scan", "-ScanType", "1"])
            .spawn();

        match result {
            Ok(_) => ScanOperation {
                scan_type: "Quick".to_string(),
                started: true,
                message: "Quick scan started in background. Results will appear in threat history."
                    .to_string(),
            },
            Err(e) => ScanOperation {
                scan_type: "Quick".to_string(),
                started: false,
                message: format!("Failed to start scan: {}", e),
            },
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        ScanOperation {
            scan_type: "Quick".to_string(),
            started: false,
            message: "Windows Defender not available on this platform".to_string(),
        }
    }
}

pub fn run_full_scan() -> ScanOperation {
    #[cfg(target_os = "windows")]
    {
        let result = crate::shell::hidden_command(get_mpcmdrun_path())
            .args(["-Scan", "-ScanType", "2"])
            .spawn();

        match result {
            Ok(_) => ScanOperation {
                scan_type: "Full".to_string(),
                started: true,
                message: "Full scan started. This can take hours.".to_string(),
            },
            Err(e) => ScanOperation {
                scan_type: "Full".to_string(),
                started: false,
                message: format!("Failed to start scan: {}", e),
            },
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        ScanOperation {
            scan_type: "Full".to_string(),
            started: false,
            message: "Windows Defender not available on this platform".to_string(),
        }
    }
}

pub fn run_offline_scan() -> ScanOperation {
    #[cfg(target_os = "windows")]
    {
        let script =
            "Start-MpWDOScan; Write-Output 'Offline scan scheduled. Reboot to begin.'";
        let result = crate::shell::hidden_command("powershell")
            .args(["-NoProfile", "-Command", script])
            .output();

        match result {
            Ok(output) if output.status.success() => ScanOperation {
                scan_type: "Offline".to_string(),
                started: true,
                message: "Offline scan scheduled. The system will reboot and scan before Windows loads."
                    .to_string(),
            },
            Ok(output) => ScanOperation {
                scan_type: "Offline".to_string(),
                started: false,
                message: format!(
                    "Failed: {}. Requires admin.",
                    String::from_utf8_lossy(&output.stderr)
                ),
            },
            Err(e) => ScanOperation {
                scan_type: "Offline".to_string(),
                started: false,
                message: format!("Failed to run: {}", e),
            },
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        ScanOperation {
            scan_type: "Offline".to_string(),
            started: false,
            message: "Windows Defender not available on this platform".to_string(),
        }
    }
}

pub fn update_signatures() -> ScanOperation {
    #[cfg(target_os = "windows")]
    {
        let result = crate::shell::hidden_command(get_mpcmdrun_path())
            .args(["-SignatureUpdate"])
            .output();

        match result {
            Ok(output) if output.status.success() => ScanOperation {
                scan_type: "SignatureUpdate".to_string(),
                started: true,
                message: "Signatures updated successfully".to_string(),
            },
            Ok(output) => ScanOperation {
                scan_type: "SignatureUpdate".to_string(),
                started: false,
                message: String::from_utf8_lossy(&output.stderr).to_string(),
            },
            Err(e) => ScanOperation {
                scan_type: "SignatureUpdate".to_string(),
                started: false,
                message: format!("Failed to run: {}", e),
            },
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        ScanOperation {
            scan_type: "SignatureUpdate".to_string(),
            started: false,
            message: "Windows Defender not available on this platform".to_string(),
        }
    }
}

pub fn get_threat_history() -> Vec<ThreatRecord> {
    #[cfg(target_os = "windows")]
    {
        get_threat_history_windows()
    }

    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

// ── Windows helpers ────────────────────────────────────────────────

#[cfg(target_os = "windows")]
fn get_mpcmdrun_path() -> String {
    // MpCmdRun.exe lives in a versioned Platform folder. Find the newest one.
    let base = "C:\\ProgramData\\Microsoft\\Windows Defender\\Platform";
    if let Ok(entries) = std::fs::read_dir(base) {
        let mut versions: Vec<_> = entries
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let path = e.path();
                if path.is_dir() {
                    Some(path)
                } else {
                    None
                }
            })
            .collect();
        versions.sort();
        if let Some(newest) = versions.last() {
            let candidate = newest.join("MpCmdRun.exe");
            if candidate.exists() {
                return candidate.to_string_lossy().to_string();
            }
        }
    }
    // Fallback to system32 wrapper
    "C:\\Program Files\\Windows Defender\\MpCmdRun.exe".to_string()
}

#[cfg(target_os = "windows")]
fn get_defender_status_windows() -> DefenderStatus {
    let script = r#"
        $status = Get-MpComputerStatus
        $result = @{
            AMRunning = $status.AMRunningMode
            RealTime = $status.RealTimeProtectionEnabled
            AV = $status.AntivirusEnabled
            AS = $status.AntispywareEnabled
            Behavior = $status.BehaviorMonitorEnabled
            SigVer = $status.AntivirusSignatureVersion
            SigAge = [math]::Round(((Get-Date) - $status.AntivirusSignatureLastUpdated).TotalDays)
            Engine = $status.AMEngineVersion
            QuickScan = $status.QuickScanEndTime
            FullScan = $status.FullScanEndTime
        }
        $result | ConvertTo-Json -Compress
    "#;

    let output = crate::shell::hidden_command("powershell")
        .args(["-NoProfile", "-Command", script])
        .output();

    if let Ok(output) = output {
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&stdout) {
            return DefenderStatus {
                is_running: json["AMRunning"]
                    .as_str()
                    .map(|s| !s.is_empty() && s != "Not running")
                    .unwrap_or(false),
                real_time_protection: json["RealTime"].as_bool().unwrap_or(false),
                antivirus_enabled: json["AV"].as_bool().unwrap_or(false),
                antispyware_enabled: json["AS"].as_bool().unwrap_or(false),
                behavior_monitor_enabled: json["Behavior"].as_bool().unwrap_or(false),
                signature_version: json["SigVer"]
                    .as_str()
                    .unwrap_or("Unknown")
                    .to_string(),
                signature_age_days: json["SigAge"].as_i64().map(|d| d as i32),
                engine_version: json["Engine"].as_str().unwrap_or("Unknown").to_string(),
                last_quick_scan: json["QuickScan"].as_str().map(String::from),
                last_full_scan: json["FullScan"].as_str().map(String::from),
                computer_state: json["AMRunning"]
                    .as_str()
                    .unwrap_or("Unknown")
                    .to_string(),
            };
        }
    }

    DefenderStatus {
        is_running: false,
        real_time_protection: false,
        antivirus_enabled: false,
        antispyware_enabled: false,
        behavior_monitor_enabled: false,
        signature_version: "Unknown".to_string(),
        signature_age_days: None,
        engine_version: "Unknown".to_string(),
        last_quick_scan: None,
        last_full_scan: None,
        computer_state: "Failed to query Defender".to_string(),
    }
}

#[cfg(target_os = "windows")]
fn get_threat_history_windows() -> Vec<ThreatRecord> {
    let script = r#"
        Get-MpThreatDetection | ForEach-Object {
            [PSCustomObject]@{
                ThreatID = $_.ThreatID
                ThreatName = (Get-MpThreat -ThreatID $_.ThreatID -ErrorAction SilentlyContinue).ThreatName
                Severity = $_.ThreatStatusID
                Category = $_.CategoryID
                DetectionTime = $_.InitialDetectionTime.ToString('yyyy-MM-dd HH:mm:ss')
                Resources = @($_.Resources)
                ActionSuccess = $_.ActionSuccess
            }
        } | ConvertTo-Json -Compress -Depth 3
    "#;

    let output = crate::shell::hidden_command("powershell")
        .args(["-NoProfile", "-Command", script])
        .output();

    if let Ok(output) = output {
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if stdout.is_empty() {
            return Vec::new();
        }

        // Handle both single-object and array results
        let json_str = if stdout.starts_with('{') {
            format!("[{}]", stdout)
        } else {
            stdout
        };

        if let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&json_str) {
            return arr
                .iter()
                .map(|item| ThreatRecord {
                    threat_id: item["ThreatID"]
                        .as_u64()
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "Unknown".to_string()),
                    threat_name: item["ThreatName"]
                        .as_str()
                        .unwrap_or("Unknown")
                        .to_string(),
                    severity: severity_label(item["Severity"].as_u64().unwrap_or(0)),
                    category: category_label(item["Category"].as_u64().unwrap_or(0)),
                    detection_time: item["DetectionTime"]
                        .as_str()
                        .unwrap_or("Unknown")
                        .to_string(),
                    resources: item["Resources"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|v| v.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default(),
                    action_success: item["ActionSuccess"].as_bool().unwrap_or(false),
                })
                .collect();
        }
    }

    Vec::new()
}

#[cfg(target_os = "windows")]
fn severity_label(id: u64) -> String {
    match id {
        1 => "Detected",
        2 => "Cleaned",
        3 => "Quarantined",
        4 => "Removed",
        5 => "Allowed",
        6 => "Blocked",
        102 => "Not Cleaned",
        103 => "Not Quarantined",
        104 => "Not Removed",
        105 => "Not Allowed",
        107 => "Abandoned",
        _ => "Unknown",
    }
    .to_string()
}

#[cfg(target_os = "windows")]
fn category_label(id: u64) -> String {
    match id {
        0 => "Invalid",
        1 => "Adware",
        2 => "Spyware",
        3 => "PasswordStealer",
        4 => "TrojanDownloader",
        5 => "Worm",
        6 => "Backdoor",
        7 => "RemoteAccessTrojan",
        8 => "Trojan",
        9 => "EmailFlooder",
        10 => "Keylogger",
        11 => "Dialer",
        12 => "MonitoringSoftware",
        13 => "BrowserModifier",
        14 => "Cookie",
        15 => "BrowserPlugin",
        16 => "AolExploit",
        17 => "Nuker",
        18 => "SecurityDisabler",
        19 => "JokeProgram",
        20 => "HostileActiveXControl",
        21 => "SoftwareBundler",
        22 => "StealthNotifier",
        23 => "SettingsModifier",
        24 => "ToolBar",
        25 => "RemoteControlSoftware",
        26 => "TrojanFtp",
        27 => "PotentialUnwantedSoftware",
        28 => "IcqExploit",
        29 => "TrojanTelnet",
        30 => "Exploit",
        31 => "FileSharingProgram",
        32 => "MalwareCreationTool",
        33 => "Remote_Control_Software",
        34 => "Tool",
        36 => "TrojanDenialOfService",
        37 => "TrojanDropper",
        38 => "TrojanMassMailer",
        39 => "TrojanMonitoringSoftware",
        40 => "TrojanProxyServer",
        42 => "Virus",
        43 => "Known",
        44 => "Unknown",
        45 => "SPP",
        46 => "Behavior",
        47 => "Vulnerability",
        48 => "Policy",
        _ => "Other",
    }
    .to_string()
}
