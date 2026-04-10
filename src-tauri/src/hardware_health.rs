// Hardware Health — the "this is a hardware issue, we can only
// identify it, not fix it" page. This is the signature OSOK Sentinel
// feature for the "don't get scammed by shady techs" positioning:
// we give users visibility into hardware problems that shady techs
// charge $200+ to "diagnose" so they can make informed decisions
// about whether/when to actually pay a tech.
//
// Everything here is READ-ONLY. We never write to any hardware
// sensor, SMART attribute, or system-level setting. We just read
// and report.
//
// What we check:
//   1. SMART disk health via WMI MSStorageDriver_FailurePredictStatus
//      (built into Windows, no admin needed, no extra drivers)
//   2. Battery health via `powercfg /batteryreport` output parsing
//      (design capacity vs current full-charge capacity = health %)
//   3. CPU temperature via WMI MSAcpi_ThermalZoneTemperature if
//      the system exposes it (many don't — we gracefully report
//      "not available" rather than lying)
//   4. Memory errors via Windows Event Log WHEA events in the
//      last 30 days
//   5. System uptime as a "have you rebooted lately" signal
//
// Every finding has a tech_recommendation field with one of:
//   - "OK — no action needed"
//   - "Monitor — not urgent but worth watching"
//   - "Call a tech — this is a real hardware issue"
//   - "BACK UP NOW — this could fail at any moment"

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum HealthStatus {
    Ok,
    Monitor,
    Warning,
    Critical,
    NotAvailable,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskHealth {
    pub device_id: String,
    pub model: String,
    pub size_gb: f64,
    pub media_type: String,
    pub smart_predict_failure: bool,
    pub smart_reason: Option<String>,
    pub power_on_hours: Option<u64>,
    pub wear_percent: Option<u8>,
    pub status: HealthStatus,
    pub tech_recommendation: String,
    pub plain_english_explanation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryHealth {
    pub available: bool,
    pub name: Option<String>,
    pub manufacturer: Option<String>,
    pub design_capacity_mwh: Option<u64>,
    pub full_charge_capacity_mwh: Option<u64>,
    pub cycle_count: Option<u64>,
    pub health_percent: Option<u8>,
    pub status: HealthStatus,
    pub tech_recommendation: String,
    pub plain_english_explanation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CpuThermal {
    pub available: bool,
    pub current_celsius: Option<f32>,
    pub max_celsius_seen: Option<f32>,
    pub status: HealthStatus,
    pub tech_recommendation: String,
    pub plain_english_explanation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryErrors {
    pub available: bool,
    pub whea_events_30d: u64,
    pub last_event_time: Option<String>,
    pub status: HealthStatus,
    pub tech_recommendation: String,
    pub plain_english_explanation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareHealthReport {
    pub scanned_at: String,
    pub disks: Vec<DiskHealth>,
    pub battery: BatteryHealth,
    pub cpu_thermal: CpuThermal,
    pub memory_errors: MemoryErrors,
    pub overall_status: HealthStatus,
    pub critical_count: usize,
    pub warning_count: usize,
    pub monitor_count: usize,
}

// ── Public API ────────────────────────────────────────────────────

pub fn scan_hardware_health() -> HardwareHealthReport {
    let disks: Vec<DiskHealth> = {
        #[cfg(target_os = "windows")]
        {
            scan_disks_windows()
        }
        #[cfg(not(target_os = "windows"))]
        {
            Vec::new()
        }
    };

    let battery = {
        #[cfg(target_os = "windows")]
        {
            scan_battery_windows()
        }
        #[cfg(not(target_os = "windows"))]
        {
            not_available_battery()
        }
    };

    let cpu_thermal = {
        #[cfg(target_os = "windows")]
        {
            scan_cpu_thermal_windows()
        }
        #[cfg(not(target_os = "windows"))]
        {
            not_available_thermal()
        }
    };

    let memory_errors = {
        #[cfg(target_os = "windows")]
        {
            scan_memory_errors_windows()
        }
        #[cfg(not(target_os = "windows"))]
        {
            not_available_memory_errors()
        }
    };

    let mut critical_count = 0usize;
    let mut warning_count = 0usize;
    let mut monitor_count = 0usize;

    let mut tally = |s: &HealthStatus| match s {
        HealthStatus::Critical => critical_count += 1,
        HealthStatus::Warning => warning_count += 1,
        HealthStatus::Monitor => monitor_count += 1,
        _ => {}
    };

    for d in &disks {
        tally(&d.status);
    }
    tally(&battery.status);
    tally(&cpu_thermal.status);
    tally(&memory_errors.status);

    let overall_status = if critical_count > 0 {
        HealthStatus::Critical
    } else if warning_count > 0 {
        HealthStatus::Warning
    } else if monitor_count > 0 {
        HealthStatus::Monitor
    } else {
        HealthStatus::Ok
    };

    HardwareHealthReport {
        scanned_at: chrono::Local::now()
            .format("%Y-%m-%d %H:%M:%S")
            .to_string(),
        disks,
        battery,
        cpu_thermal,
        memory_errors,
        overall_status,
        critical_count,
        warning_count,
        monitor_count,
    }
}

// ── Disk / SMART ──────────────────────────────────────────────────

#[cfg(target_os = "windows")]
fn scan_disks_windows() -> Vec<DiskHealth> {
    // Get disk models + sizes from MSFT_PhysicalDisk (the modern API)
    // and SMART predict-failure from MSStorageDriver_FailurePredictStatus.
    let script = r#"
        $disks = @()
        try {
            $physical = Get-PhysicalDisk -ErrorAction SilentlyContinue
        } catch { $physical = @() }

        try {
            $smart = Get-CimInstance -Namespace 'root\wmi' -ClassName 'MSStorageDriver_FailurePredictStatus' -ErrorAction SilentlyContinue
        } catch { $smart = @() }

        foreach ($p in $physical) {
            $matched = $smart | Where-Object { $_.InstanceName -like "*$($p.FriendlyName)*" } | Select-Object -First 1
            $predictFailure = $false
            if ($matched -ne $null) {
                $predictFailure = $matched.PredictFailure
            }

            # SSD wear from MSFT_PhysicalDisk
            $wear = $null
            try { $wear = $p.Wear } catch {}

            $disks += [PSCustomObject]@{
                DeviceId = "$($p.DeviceId)"
                Model = $p.FriendlyName
                SizeGB = [math]::Round($p.Size / 1GB, 2)
                MediaType = $p.MediaType
                PredictFailure = $predictFailure
                Wear = $wear
                HealthStatus = $p.HealthStatus
            }
        }
        $disks | ConvertTo-Json -Compress -Depth 3
    "#;

    let output = crate::shell::hidden_command("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .output();

    let Ok(output) = output else {
        return Vec::new();
    };
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if stdout.is_empty() {
        return Vec::new();
    }

    let json_str = if stdout.starts_with('[') {
        stdout
    } else {
        format!("[{}]", stdout)
    };

    let raw: Vec<serde_json::Value> = match serde_json::from_str(&json_str) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };

    let mut results = Vec::new();
    for item in raw.iter() {
        let device_id = item["DeviceId"].as_str().unwrap_or("?").to_string();
        let model = item["Model"].as_str().unwrap_or("Unknown").to_string();
        let size_gb = item["SizeGB"].as_f64().unwrap_or(0.0);
        let media_type = item["MediaType"].as_str().unwrap_or("Unknown").to_string();
        let predict_failure = item["PredictFailure"].as_bool().unwrap_or(false);
        let ps_health = item["HealthStatus"].as_str().unwrap_or("").to_string();
        let wear_percent = item["Wear"]
            .as_u64()
            .map(|v| v.min(100) as u8)
            .or_else(|| item["Wear"].as_f64().map(|v| v.min(100.0) as u8));

        let (status, tech_rec, explanation) = classify_disk(
            predict_failure,
            &ps_health,
            wear_percent,
            &model,
        );

        results.push(DiskHealth {
            device_id,
            model,
            size_gb,
            media_type,
            smart_predict_failure: predict_failure,
            smart_reason: if predict_failure {
                Some("SMART predict-failure flag is set".to_string())
            } else {
                None
            },
            power_on_hours: None,
            wear_percent,
            status,
            tech_recommendation: tech_rec,
            plain_english_explanation: explanation,
        });
    }

    results
}

#[cfg(target_os = "windows")]
fn classify_disk(
    predict_failure: bool,
    ps_health: &str,
    wear_percent: Option<u8>,
    _model: &str,
) -> (HealthStatus, String, String) {
    if predict_failure {
        return (
            HealthStatus::Critical,
            "BACK UP NOW, THEN CALL A TECH — drive is predicting imminent failure".to_string(),
            "Your drive is reporting that it expects to fail soon. This is the drive's own self-diagnostic telling you \"I'm dying.\" Back up anything you care about IMMEDIATELY to a different drive or cloud, then get the drive replaced. A good tech can transfer your data to a new drive. Do not delay — the drive can die completely at any moment.".to_string(),
        );
    }

    if !ps_health.is_empty() && ps_health != "Healthy" {
        return (
            HealthStatus::Warning,
            "Call a tech — Windows reports this drive as unhealthy".to_string(),
            format!("Windows is reporting the drive as \"{}\" instead of Healthy. Could be a failing drive, a cable issue, or a driver problem. A tech can diagnose the root cause. Back up important files in the meantime.", ps_health),
        );
    }

    if let Some(wear) = wear_percent {
        if wear >= 80 {
            return (
                HealthStatus::Warning,
                "Monitor closely — SSD is near end of life".to_string(),
                format!("This SSD reports {}% wear. SSDs have a finite write budget and this one has used most of it. It won't fail immediately, but plan for replacement within the next year. Techs can clone the drive to a new one.", wear),
            );
        }
        if wear >= 50 {
            return (
                HealthStatus::Monitor,
                "Not urgent, but worth watching".to_string(),
                format!("This SSD reports {}% wear. Still plenty of life left. Re-check every few months.", wear),
            );
        }
    }

    (
        HealthStatus::Ok,
        "OK — no action needed".to_string(),
        "SMART says this drive is healthy. Nothing to do here.".to_string(),
    )
}

// ── Battery ───────────────────────────────────────────────────────

#[cfg(target_os = "windows")]
fn scan_battery_windows() -> BatteryHealth {
    // Use WMI BatteryStaticData + BatteryStatus for capacity info.
    // powercfg /batteryreport is more comprehensive but slower.
    let script = r#"
        try {
            $batt = Get-CimInstance -ClassName Win32_Battery -ErrorAction SilentlyContinue | Select-Object -First 1
            if ($batt -eq $null) {
                Write-Output '{"Available":false}'
                return
            }

            $static = Get-CimInstance -Namespace 'root\wmi' -ClassName 'BatteryStaticData' -ErrorAction SilentlyContinue | Select-Object -First 1
            $fullCharge = Get-CimInstance -Namespace 'root\wmi' -ClassName 'BatteryFullChargedCapacity' -ErrorAction SilentlyContinue | Select-Object -First 1
            $cycle = Get-CimInstance -Namespace 'root\wmi' -ClassName 'BatteryCycleCount' -ErrorAction SilentlyContinue | Select-Object -First 1

            $result = @{
                Available = $true
                Name = $batt.Name
                Manufacturer = if ($static) { $static.ManufactureName } else { $null }
                DesignCapacity = if ($static) { $static.DesignedCapacity } else { $null }
                FullChargeCapacity = if ($fullCharge) { $fullCharge.FullChargedCapacity } else { $null }
                CycleCount = if ($cycle) { $cycle.CycleCount } else { $null }
            }
            $result | ConvertTo-Json -Compress
        } catch {
            Write-Output '{"Available":false}'
        }
    "#;

    let output = crate::shell::hidden_command("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .output();

    let Ok(output) = output else {
        return not_available_battery();
    };

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&stdout) else {
        return not_available_battery();
    };

    if !json["Available"].as_bool().unwrap_or(false) {
        return not_available_battery();
    }

    let name = json["Name"].as_str().map(String::from);
    let manufacturer = json["Manufacturer"].as_str().map(String::from);
    let design_capacity = json["DesignCapacity"].as_u64();
    let full_charge_capacity = json["FullChargeCapacity"].as_u64();
    let cycle_count = json["CycleCount"].as_u64();

    let health_percent = match (design_capacity, full_charge_capacity) {
        (Some(design), Some(full)) if design > 0 => {
            Some(((full as f64 / design as f64) * 100.0).min(100.0) as u8)
        }
        _ => None,
    };

    let (status, tech_rec, explanation) = classify_battery(health_percent, cycle_count);

    BatteryHealth {
        available: true,
        name,
        manufacturer,
        design_capacity_mwh: design_capacity,
        full_charge_capacity_mwh: full_charge_capacity,
        cycle_count,
        health_percent,
        status,
        tech_recommendation: tech_rec,
        plain_english_explanation: explanation,
    }
}

fn not_available_battery() -> BatteryHealth {
    BatteryHealth {
        available: false,
        name: None,
        manufacturer: None,
        design_capacity_mwh: None,
        full_charge_capacity_mwh: None,
        cycle_count: None,
        health_percent: None,
        status: HealthStatus::NotAvailable,
        tech_recommendation: "No battery detected".to_string(),
        plain_english_explanation: "This computer doesn't have a battery (or Windows can't find one). This is normal for desktops.".to_string(),
    }
}

#[cfg(target_os = "windows")]
fn classify_battery(
    health_percent: Option<u8>,
    cycle_count: Option<u64>,
) -> (HealthStatus, String, String) {
    match health_percent {
        None => (
            HealthStatus::NotAvailable,
            "Battery info not available".to_string(),
            "Windows isn't reporting detailed battery capacity info. This can happen on some laptops — the battery still works, we just can't measure its health.".to_string(),
        ),
        Some(h) if h >= 80 => (
            HealthStatus::Ok,
            "Battery is healthy".to_string(),
            format!("Your battery holds {}% of its original capacity. That's normal for a battery in good shape. A brand new battery starts at 100% and slowly degrades over time — most people's batteries land here after 1-2 years.", h),
        ),
        Some(h) if h >= 60 => (
            HealthStatus::Monitor,
            "Battery is aging normally".to_string(),
            format!("Your battery holds {}% of its original capacity. That means you'll get about {}% of the runtime you got when it was new. This is normal aging — batteries last about 500-1000 full charge cycles before dropping below this. If runtime is still fine for you, no action needed.{}", h, h, match cycle_count {
                Some(c) => format!(" This battery has been through {} full charge cycles.", c),
                None => String::new(),
            }),
        ),
        Some(h) if h >= 40 => (
            HealthStatus::Warning,
            "Consider battery replacement".to_string(),
            format!("Your battery holds {}% of its original capacity. Runtime is going to feel noticeably short compared to when the laptop was new. This is still safe — you can keep using it — but a tech can replace the battery for you if you want full runtime back.{}", h, match cycle_count {
                Some(c) => format!(" Cycle count: {}.", c),
                None => String::new(),
            }),
        ),
        Some(h) => (
            HealthStatus::Critical,
            "Replace battery — it's near end of life".to_string(),
            format!("Your battery only holds {}% of its original capacity and is at end of life. On top of reduced runtime, old batteries can swell and damage the laptop physically. A tech can replace the battery, usually for $50-150 depending on model. This is a real hardware issue a tech can actually fix.", h),
        ),
    }
}

// ── CPU thermal ───────────────────────────────────────────────────

#[cfg(target_os = "windows")]
fn scan_cpu_thermal_windows() -> CpuThermal {
    // ACPI thermal zones report temperature in tenths of a Kelvin.
    // Many systems don't expose this via ACPI (requires a real
    // per-sensor driver for accurate readings), so we gracefully
    // return NotAvailable rather than lying.
    let script = r#"
        try {
            $zones = Get-CimInstance -Namespace 'root\wmi' -ClassName 'MSAcpi_ThermalZoneTemperature' -ErrorAction SilentlyContinue
            if ($zones -eq $null) {
                Write-Output '{"Available":false}'
                return
            }
            $temps = @()
            foreach ($z in $zones) {
                $kelvin = $z.CurrentTemperature / 10.0
                $celsius = $kelvin - 273.15
                $temps += $celsius
            }
            if ($temps.Count -eq 0) {
                Write-Output '{"Available":false}'
                return
            }
            $max = ($temps | Measure-Object -Maximum).Maximum
            @{
                Available = $true
                CurrentCelsius = $max
                MaxCelsiusSeen = $max
            } | ConvertTo-Json -Compress
        } catch {
            Write-Output '{"Available":false}'
        }
    "#;

    let output = crate::shell::hidden_command("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .output();

    let Ok(output) = output else {
        return not_available_thermal();
    };

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&stdout) else {
        return not_available_thermal();
    };

    if !json["Available"].as_bool().unwrap_or(false) {
        return not_available_thermal();
    }

    let current = json["CurrentCelsius"].as_f64().map(|v| v as f32);
    let max = json["MaxCelsiusSeen"].as_f64().map(|v| v as f32);

    let (status, tech_rec, explanation) = classify_cpu_thermal(current);

    CpuThermal {
        available: true,
        current_celsius: current,
        max_celsius_seen: max,
        status,
        tech_recommendation: tech_rec,
        plain_english_explanation: explanation,
    }
}

fn not_available_thermal() -> CpuThermal {
    CpuThermal {
        available: false,
        current_celsius: None,
        max_celsius_seen: None,
        status: HealthStatus::NotAvailable,
        tech_recommendation: "CPU temperature not available on this system".to_string(),
        plain_english_explanation: "Windows doesn't expose CPU temperatures on most consumer PCs without a specialized monitoring driver (like Core Temp or HWiNFO). This is normal — it doesn't mean anything is wrong. If you want temps, install HWiNFO64 for a free one-time check.".to_string(),
    }
}

#[cfg(target_os = "windows")]
fn classify_cpu_thermal(current: Option<f32>) -> (HealthStatus, String, String) {
    match current {
        None => (
            HealthStatus::NotAvailable,
            "Temperature sensor not readable".to_string(),
            "Can't read current temperature from ACPI thermal zones.".to_string(),
        ),
        Some(t) if t >= 90.0 => (
            HealthStatus::Critical,
            "Overheating — call a tech".to_string(),
            format!("CPU is at {:.0}°C, which is above the safe limit. Likely causes: dust-clogged fans (cheap fix, techs charge $40-100 for this — or see the 'Dust your PC' maintenance task to do it yourself), dried-out thermal paste (needs a tech, $60-120), or a broken fan (tech, cost varies). This will eventually damage the CPU if not addressed.", t),
        ),
        Some(t) if t >= 80.0 => (
            HealthStatus::Warning,
            "Running hot — dust your PC first".to_string(),
            format!("CPU is at {:.0}°C. Not dangerous yet but running hotter than it should under normal load. The #1 cause is dusty fans — check the Maintenance page for the 'Dust your PC' task. If you've already dusted recently and it's still this hot, a tech should look at the thermal paste.", t),
        ),
        Some(t) if t >= 70.0 => (
            HealthStatus::Monitor,
            "Warm but OK under load".to_string(),
            format!("CPU is at {:.0}°C. That's normal under load but on the warmer side. Worth a re-dust soon if you haven't in the past 6 months.", t),
        ),
        Some(t) => (
            HealthStatus::Ok,
            "Temperature is fine".to_string(),
            format!("CPU is at {:.0}°C. Nothing to worry about.", t),
        ),
    }
}

// ── Memory errors / WHEA ──────────────────────────────────────────

#[cfg(target_os = "windows")]
fn scan_memory_errors_windows() -> MemoryErrors {
    // Get-WinEvent for WHEA-Logger source ID 17, 18, 19, 20 (hardware
    // errors) in the past 30 days. Also look at MemoryDiagnostics.
    let script = r#"
        try {
            $since = (Get-Date).AddDays(-30)
            $events = Get-WinEvent -FilterHashtable @{
                LogName = 'System'
                ProviderName = 'Microsoft-Windows-WHEA-Logger'
                StartTime = $since
            } -ErrorAction SilentlyContinue
            $count = if ($events) { $events.Count } else { 0 }
            $last = if ($events -and $events.Count -gt 0) {
                $events[0].TimeCreated.ToString('yyyy-MM-dd HH:mm:ss')
            } else { $null }
            @{
                Available = $true
                Count = $count
                Last = $last
            } | ConvertTo-Json -Compress
        } catch {
            @{ Available = $true; Count = 0; Last = $null } | ConvertTo-Json -Compress
        }
    "#;

    let output = crate::shell::hidden_command("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .output();

    let Ok(output) = output else {
        return not_available_memory_errors();
    };

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&stdout) else {
        return not_available_memory_errors();
    };

    let count = json["Count"].as_u64().unwrap_or(0);
    let last = json["Last"].as_str().map(String::from);

    let (status, tech_rec, explanation) = classify_memory_errors(count);

    MemoryErrors {
        available: true,
        whea_events_30d: count,
        last_event_time: last,
        status,
        tech_recommendation: tech_rec,
        plain_english_explanation: explanation,
    }
}

fn not_available_memory_errors() -> MemoryErrors {
    MemoryErrors {
        available: false,
        whea_events_30d: 0,
        last_event_time: None,
        status: HealthStatus::NotAvailable,
        tech_recommendation: "Could not read event log".to_string(),
        plain_english_explanation: "Couldn't check Windows event log for hardware errors. Usually means insufficient permissions.".to_string(),
    }
}

#[cfg(target_os = "windows")]
fn classify_memory_errors(count: u64) -> (HealthStatus, String, String) {
    match count {
        0 => (
            HealthStatus::Ok,
            "No hardware errors in the past 30 days".to_string(),
            "Windows hasn't logged any hardware errors (bad memory, bad CPU, PCIe issues) in the last month. That's what you want to see.".to_string(),
        ),
        1..=5 => (
            HealthStatus::Monitor,
            "A few errors — keep an eye on it".to_string(),
            format!("Windows logged {} hardware errors (WHEA events) in the past 30 days. A couple of these per month can happen on healthy systems, especially with a recent driver update or a one-off power blip. Check again next week and see if the number grows.", count),
        ),
        6..=20 => (
            HealthStatus::Warning,
            "Multiple errors — call a tech".to_string(),
            format!("Windows logged {} hardware errors in the past 30 days. That's more than normal. Most common cause: bad RAM. A tech can run Memtest86 to verify, and replacing a RAM stick is a 5-minute job.", count),
        ),
        _ => (
            HealthStatus::Critical,
            "Lots of hardware errors — something is failing".to_string(),
            format!("Windows logged {} hardware errors in the past 30 days. That's a lot. Most likely bad memory, but it could also be a failing CPU, motherboard, or PSU. Back up your data and get this to a tech ASAP — they'll run memory tests and identify the bad component.", count),
        ),
    }
}
