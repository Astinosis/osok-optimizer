use serde::{Deserialize, Serialize};

/// A single security check result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityCheck {
    pub id: String,
    pub name: String,
    pub description: String,
    pub status: CheckStatus,
    pub current_value: String,
    pub recommended_value: String,
    pub fix_available: bool,
    pub severity: Severity,
    pub details: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum CheckStatus {
    Good,
    Warning,
    Critical,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Severity {
    High,
    Medium,
    Low,
}

/// Overall security posture summary
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityPosture {
    pub score: u8, // 0-100
    pub grade: String,
    pub checks: Vec<SecurityCheck>,
    pub good_count: usize,
    pub warning_count: usize,
    pub critical_count: usize,
    pub fixable_count: usize,
}

/// Result of a fix attempt
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixResult {
    pub check_id: String,
    pub success: bool,
    pub message: String,
}

pub fn run_security_posture_check() -> SecurityPosture {
    let mut checks = Vec::new();

    #[cfg(target_os = "windows")]
    {
        checks.push(check_defender_realtime());
        checks.push(check_defender_cloud_protection());
        checks.push(check_defender_tamper_protection());
        checks.push(check_windows_firewall_domain());
        checks.push(check_windows_firewall_private());
        checks.push(check_windows_firewall_public());
        checks.push(check_uac_enabled());
        checks.push(check_smartscreen_enabled());
        checks.push(check_controlled_folder_access());
        checks.push(check_windows_update_status());
        checks.push(check_defender_signature_age());
        checks.push(check_bitlocker_status());
    }

    #[cfg(not(target_os = "windows"))]
    {
        checks.push(SecurityCheck {
            id: "platform".to_string(),
            name: "Security Hardening".to_string(),
            description: "Windows-specific security checks are not available on this platform"
                .to_string(),
            status: CheckStatus::Unknown,
            current_value: "N/A".to_string(),
            recommended_value: "N/A".to_string(),
            fix_available: false,
            severity: Severity::Low,
            details: None,
        });
    }

    let good_count = checks.iter().filter(|c| c.status == CheckStatus::Good).count();
    let warning_count = checks
        .iter()
        .filter(|c| c.status == CheckStatus::Warning)
        .count();
    let critical_count = checks
        .iter()
        .filter(|c| c.status == CheckStatus::Critical)
        .count();
    let fixable_count = checks
        .iter()
        .filter(|c| c.fix_available && c.status != CheckStatus::Good)
        .count();

    // Score calculation: weighted by severity
    let total_points: i32 = checks
        .iter()
        .map(|c| match c.severity {
            Severity::High => 15,
            Severity::Medium => 8,
            Severity::Low => 4,
        })
        .sum();

    let earned_points: i32 = checks
        .iter()
        .map(|c| {
            let max = match c.severity {
                Severity::High => 15,
                Severity::Medium => 8,
                Severity::Low => 4,
            };
            match c.status {
                CheckStatus::Good => max,
                CheckStatus::Warning => max / 2,
                CheckStatus::Critical => 0,
                CheckStatus::Unknown => max / 3,
            }
        })
        .sum();

    let score = if total_points > 0 {
        ((earned_points as f32 / total_points as f32) * 100.0).round() as u8
    } else {
        0
    };

    let grade = match score {
        90..=100 => "A",
        80..=89 => "B",
        70..=79 => "C",
        60..=69 => "D",
        _ => "F",
    }
    .to_string();

    SecurityPosture {
        score,
        grade,
        checks,
        good_count,
        warning_count,
        critical_count,
        fixable_count,
    }
}

pub fn apply_fix(check_id: &str) -> FixResult {
    #[cfg(target_os = "windows")]
    {
        match check_id {
            "defender_realtime" => fix_defender_realtime(),
            "defender_cloud" => fix_defender_cloud(),
            "firewall_domain" => fix_firewall("Domain"),
            "firewall_private" => fix_firewall("Private"),
            "firewall_public" => fix_firewall("Public"),
            "uac_enabled" => fix_uac_enabled(),
            "smartscreen" => fix_smartscreen(),
            "controlled_folder_access" => fix_controlled_folder_access(),
            _ => FixResult {
                check_id: check_id.to_string(),
                success: false,
                message: format!("No fix available for '{}'", check_id),
            },
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        FixResult {
            check_id: check_id.to_string(),
            success: false,
            message: "Fixes are only available on Windows".to_string(),
        }
    }
}

// ── Windows PowerShell helper ─────────────────────────────────────

#[cfg(target_os = "windows")]
fn run_powershell(script: &str) -> Result<String, String> {
    let output = crate::shell::hidden_command("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .output()
        .map_err(|e| format!("Failed to run PowerShell: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        return Err(stderr);
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

// ── Security check implementations ────────────────────────────────

#[cfg(target_os = "windows")]
fn check_defender_realtime() -> SecurityCheck {
    let script = "(Get-MpPreference).DisableRealtimeMonitoring";
    let result = run_powershell(script);

    let (status, current) = match result {
        Ok(s) if s.eq_ignore_ascii_case("false") => (CheckStatus::Good, "Enabled".to_string()),
        Ok(s) if s.eq_ignore_ascii_case("true") => (CheckStatus::Critical, "Disabled".to_string()),
        _ => (CheckStatus::Unknown, "Unknown".to_string()),
    };

    SecurityCheck {
        id: "defender_realtime".to_string(),
        name: "Defender Real-Time Protection".to_string(),
        description: "Windows Defender real-time malware scanning".to_string(),
        status,
        current_value: current,
        recommended_value: "Enabled".to_string(),
        fix_available: true,
        severity: Severity::High,
        details: Some(
            "Without real-time protection, malware can execute without being scanned."
                .to_string(),
        ),
    }
}

#[cfg(target_os = "windows")]
fn check_defender_cloud_protection() -> SecurityCheck {
    let script = "(Get-MpPreference).MAPSReporting";
    let result = run_powershell(script);

    let (status, current) = match result.as_deref() {
        Ok("2") => (CheckStatus::Good, "Advanced".to_string()),
        Ok("1") => (CheckStatus::Warning, "Basic".to_string()),
        Ok("0") => (CheckStatus::Critical, "Disabled".to_string()),
        _ => (CheckStatus::Unknown, "Unknown".to_string()),
    };

    SecurityCheck {
        id: "defender_cloud".to_string(),
        name: "Defender Cloud Protection".to_string(),
        description: "Cloud-delivered protection catches new threats faster".to_string(),
        status,
        current_value: current,
        recommended_value: "Advanced".to_string(),
        fix_available: true,
        severity: Severity::Medium,
        details: Some(
            "Cloud protection uses Microsoft's global threat intelligence to detect \
             new malware within seconds of discovery."
                .to_string(),
        ),
    }
}

#[cfg(target_os = "windows")]
fn check_defender_tamper_protection() -> SecurityCheck {
    let script = "(Get-MpComputerStatus).IsTamperProtected";
    let result = run_powershell(script);

    let (status, current) = match result {
        Ok(s) if s.eq_ignore_ascii_case("true") => (CheckStatus::Good, "Enabled".to_string()),
        Ok(s) if s.eq_ignore_ascii_case("false") => {
            (CheckStatus::Warning, "Disabled".to_string())
        }
        _ => (CheckStatus::Unknown, "Unknown".to_string()),
    };

    SecurityCheck {
        id: "defender_tamper".to_string(),
        name: "Tamper Protection".to_string(),
        description: "Prevents malware from disabling Defender".to_string(),
        status,
        current_value: current,
        recommended_value: "Enabled".to_string(),
        fix_available: false, // Must be enabled in Windows Security UI
        severity: Severity::High,
        details: Some(
            "Tamper Protection must be enabled manually via Windows Security > \
             Virus & threat protection > Manage settings."
                .to_string(),
        ),
    }
}

#[cfg(target_os = "windows")]
fn check_windows_firewall_domain() -> SecurityCheck {
    check_firewall_profile("Domain")
}

#[cfg(target_os = "windows")]
fn check_windows_firewall_private() -> SecurityCheck {
    check_firewall_profile("Private")
}

#[cfg(target_os = "windows")]
fn check_windows_firewall_public() -> SecurityCheck {
    check_firewall_profile("Public")
}

#[cfg(target_os = "windows")]
fn check_firewall_profile(profile: &str) -> SecurityCheck {
    let script = format!(
        "(Get-NetFirewallProfile -Profile {}).Enabled",
        profile
    );
    let result = run_powershell(&script);

    let (status, current) = match result {
        Ok(s) if s.eq_ignore_ascii_case("true") => (CheckStatus::Good, "Enabled".to_string()),
        Ok(s) if s.eq_ignore_ascii_case("false") => {
            (CheckStatus::Critical, "Disabled".to_string())
        }
        _ => (CheckStatus::Unknown, "Unknown".to_string()),
    };

    SecurityCheck {
        id: format!("firewall_{}", profile.to_lowercase()),
        name: format!("Firewall ({})", profile),
        description: format!("Windows Firewall for {} network profile", profile),
        status,
        current_value: current,
        recommended_value: "Enabled".to_string(),
        fix_available: true,
        severity: if profile == "Public" {
            Severity::High
        } else {
            Severity::Medium
        },
        details: Some(format!(
            "The {} firewall blocks unsolicited inbound connections.",
            profile
        )),
    }
}

#[cfg(target_os = "windows")]
fn check_uac_enabled() -> SecurityCheck {
    use winreg::enums::*;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let result = hklm
        .open_subkey("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Policies\\System")
        .and_then(|k| k.get_value::<u32, _>("EnableLUA"));

    let (status, current) = match result {
        Ok(1) => (CheckStatus::Good, "Enabled".to_string()),
        Ok(0) => (CheckStatus::Critical, "Disabled".to_string()),
        _ => (CheckStatus::Unknown, "Unknown".to_string()),
    };

    SecurityCheck {
        id: "uac_enabled".to_string(),
        name: "User Account Control (UAC)".to_string(),
        description: "Prompts for permission before privileged actions".to_string(),
        status,
        current_value: current,
        recommended_value: "Enabled".to_string(),
        fix_available: true,
        severity: Severity::High,
        details: Some(
            "Disabling UAC allows any program to run with admin rights without asking."
                .to_string(),
        ),
    }
}

#[cfg(target_os = "windows")]
fn check_smartscreen_enabled() -> SecurityCheck {
    use winreg::enums::*;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let result = hklm
        .open_subkey("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer")
        .and_then(|k| k.get_value::<String, _>("SmartScreenEnabled"));

    let (status, current) = match result {
        Ok(s) if s.eq_ignore_ascii_case("RequireAdmin") => {
            (CheckStatus::Good, "Require Admin".to_string())
        }
        Ok(s) if s.eq_ignore_ascii_case("Prompt") => (CheckStatus::Good, "Prompt".to_string()),
        Ok(s) if s.eq_ignore_ascii_case("Warn") => {
            (CheckStatus::Warning, "Warn Only".to_string())
        }
        Ok(s) if s.eq_ignore_ascii_case("Off") => (CheckStatus::Critical, "Off".to_string()),
        _ => (CheckStatus::Unknown, "Unknown".to_string()),
    };

    SecurityCheck {
        id: "smartscreen".to_string(),
        name: "SmartScreen".to_string(),
        description: "Blocks known malicious downloads and apps".to_string(),
        status,
        current_value: current,
        recommended_value: "Require Admin".to_string(),
        fix_available: true,
        severity: Severity::Medium,
        details: Some(
            "SmartScreen warns you before running unrecognized apps from the internet."
                .to_string(),
        ),
    }
}

#[cfg(target_os = "windows")]
fn check_controlled_folder_access() -> SecurityCheck {
    let script = "(Get-MpPreference).EnableControlledFolderAccess";
    let result = run_powershell(script);

    let (status, current) = match result.as_deref() {
        Ok("1") => (CheckStatus::Good, "Enabled".to_string()),
        Ok("0") => (CheckStatus::Warning, "Disabled".to_string()),
        Ok("2") => (CheckStatus::Warning, "Audit Mode".to_string()),
        _ => (CheckStatus::Unknown, "Unknown".to_string()),
    };

    SecurityCheck {
        id: "controlled_folder_access".to_string(),
        name: "Ransomware Protection".to_string(),
        description: "Controlled Folder Access blocks unauthorized changes to protected folders"
            .to_string(),
        status,
        current_value: current,
        recommended_value: "Enabled".to_string(),
        fix_available: true,
        severity: Severity::Medium,
        details: Some(
            "Blocks ransomware from encrypting files in Documents, Pictures, etc."
                .to_string(),
        ),
    }
}

#[cfg(target_os = "windows")]
fn check_windows_update_status() -> SecurityCheck {
    let script = "(Get-Service -Name wuauserv).Status";
    let result = run_powershell(script);

    let (status, current) = match result.as_deref() {
        Ok("Running") => (CheckStatus::Good, "Running".to_string()),
        Ok("Stopped") => (CheckStatus::Warning, "Stopped".to_string()),
        _ => (CheckStatus::Unknown, "Unknown".to_string()),
    };

    SecurityCheck {
        id: "windows_update".to_string(),
        name: "Windows Update Service".to_string(),
        description: "Windows Update service must be running to receive security patches"
            .to_string(),
        status,
        current_value: current,
        recommended_value: "Running".to_string(),
        fix_available: false,
        severity: Severity::Medium,
        details: Some(
            "If Windows Update is disabled, you won't receive critical security patches."
                .to_string(),
        ),
    }
}

#[cfg(target_os = "windows")]
fn check_defender_signature_age() -> SecurityCheck {
    let script =
        "((Get-Date) - (Get-MpComputerStatus).AntivirusSignatureLastUpdated).TotalDays";
    let result = run_powershell(script);

    let (status, current, days) = match result {
        Ok(s) => {
            let days_f: f64 = s.parse().unwrap_or(999.0);
            let days = days_f.round() as i32;
            let status = if days <= 1 {
                CheckStatus::Good
            } else if days <= 7 {
                CheckStatus::Warning
            } else {
                CheckStatus::Critical
            };
            (status, format!("{} days ago", days), days)
        }
        _ => (CheckStatus::Unknown, "Unknown".to_string(), 999),
    };

    SecurityCheck {
        id: "defender_signatures".to_string(),
        name: "Defender Signature Age".to_string(),
        description: "How recently Defender updated its virus definitions".to_string(),
        status,
        current_value: current,
        recommended_value: "Within 24 hours".to_string(),
        fix_available: false,
        severity: Severity::High,
        details: Some(format!(
            "Definitions are {} days old. Defender should update daily.",
            days
        )),
    }
}

#[cfg(target_os = "windows")]
fn check_bitlocker_status() -> SecurityCheck {
    let script = "(Get-BitLockerVolume -MountPoint C: -ErrorAction SilentlyContinue).ProtectionStatus";
    let result = run_powershell(script);

    let (status, current) = match result.as_deref() {
        Ok("On") => (CheckStatus::Good, "Enabled".to_string()),
        Ok("Off") => (CheckStatus::Warning, "Disabled".to_string()),
        _ => (CheckStatus::Unknown, "Not Available".to_string()),
    };

    SecurityCheck {
        id: "bitlocker".to_string(),
        name: "BitLocker Drive Encryption".to_string(),
        description: "Full disk encryption for your system drive".to_string(),
        status,
        current_value: current,
        recommended_value: "Enabled".to_string(),
        fix_available: false,
        severity: Severity::Low,
        details: Some(
            "BitLocker protects your data if your machine is stolen. \
             Enable via Control Panel > BitLocker Drive Encryption."
                .to_string(),
        ),
    }
}

// ── Fix implementations ───────────────────────────────────────────

#[cfg(target_os = "windows")]
fn fix_defender_realtime() -> FixResult {
    match run_powershell("Set-MpPreference -DisableRealtimeMonitoring $false") {
        Ok(_) => FixResult {
            check_id: "defender_realtime".to_string(),
            success: true,
            message: "Defender real-time protection enabled".to_string(),
        },
        Err(e) => FixResult {
            check_id: "defender_realtime".to_string(),
            success: false,
            message: format!("Failed: {}. Requires admin.", e),
        },
    }
}

#[cfg(target_os = "windows")]
fn fix_defender_cloud() -> FixResult {
    match run_powershell(
        "Set-MpPreference -MAPSReporting Advanced; \
         Set-MpPreference -SubmitSamplesConsent SendSafeSamples",
    ) {
        Ok(_) => FixResult {
            check_id: "defender_cloud".to_string(),
            success: true,
            message: "Cloud protection set to Advanced".to_string(),
        },
        Err(e) => FixResult {
            check_id: "defender_cloud".to_string(),
            success: false,
            message: format!("Failed: {}. Requires admin.", e),
        },
    }
}

#[cfg(target_os = "windows")]
fn fix_firewall(profile: &str) -> FixResult {
    let script = format!("Set-NetFirewallProfile -Profile {} -Enabled True", profile);
    match run_powershell(&script) {
        Ok(_) => FixResult {
            check_id: format!("firewall_{}", profile.to_lowercase()),
            success: true,
            message: format!("{} firewall enabled", profile),
        },
        Err(e) => FixResult {
            check_id: format!("firewall_{}", profile.to_lowercase()),
            success: false,
            message: format!("Failed: {}. Requires admin.", e),
        },
    }
}

#[cfg(target_os = "windows")]
fn fix_uac_enabled() -> FixResult {
    use winreg::enums::*;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let result = hklm
        .open_subkey_with_flags(
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Policies\\System",
            KEY_WRITE,
        )
        .and_then(|k| k.set_value("EnableLUA", &1u32));

    match result {
        Ok(_) => FixResult {
            check_id: "uac_enabled".to_string(),
            success: true,
            message: "UAC enabled. Reboot required to take effect.".to_string(),
        },
        Err(e) => FixResult {
            check_id: "uac_enabled".to_string(),
            success: false,
            message: format!("Failed to write registry: {}. Requires admin.", e),
        },
    }
}

#[cfg(target_os = "windows")]
fn fix_smartscreen() -> FixResult {
    use winreg::enums::*;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let result = hklm
        .open_subkey_with_flags(
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer",
            KEY_WRITE,
        )
        .and_then(|k| k.set_value("SmartScreenEnabled", &"RequireAdmin"));

    match result {
        Ok(_) => FixResult {
            check_id: "smartscreen".to_string(),
            success: true,
            message: "SmartScreen set to RequireAdmin".to_string(),
        },
        Err(e) => FixResult {
            check_id: "smartscreen".to_string(),
            success: false,
            message: format!("Failed: {}. Requires admin.", e),
        },
    }
}

#[cfg(target_os = "windows")]
fn fix_controlled_folder_access() -> FixResult {
    match run_powershell("Set-MpPreference -EnableControlledFolderAccess Enabled") {
        Ok(_) => FixResult {
            check_id: "controlled_folder_access".to_string(),
            success: true,
            message: "Controlled Folder Access enabled".to_string(),
        },
        Err(e) => FixResult {
            check_id: "controlled_folder_access".to_string(),
            success: false,
            message: format!("Failed: {}. Requires admin.", e),
        },
    }
}
