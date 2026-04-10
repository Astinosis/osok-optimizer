// Driver Finder — identifies installed drivers and their vendors, then
// gives the user a direct link to the OFFICIAL vendor download page.
//
// We deliberately DO NOT:
//   - Download driver files ourselves
//   - Install drivers ourselves
//   - Query third-party driver databases
//   - Phone home to any "driver catalog" API
//
// Third-party driver updaters are the #1 way people end up with bricked
// GPUs and preinstalled malware. Instead, we:
//   - Enumerate installed drivers via WMI Win32_PnPSignedDriver
//   - Parse manufacturer + device_id to identify the real vendor
//   - Provide the user a direct link to the vendor's official support
//     or download page
//   - Flag drivers over 2 years old as "worth checking for updates"
//
// The user then handles the actual update themselves, through the
// trustworthy vendor channel. This is how a good tech handles driver
// updates — they don't magic drivers out of thin air, they go to the
// vendor site.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum UpdateRecommendation {
    LikelyCurrent,
    WorthChecking,
    CheckForUpdates,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriverInfo {
    pub id: String,
    pub device_name: String,
    pub manufacturer: String,
    pub driver_version: String,
    pub driver_date: Option<String>,
    pub device_class: String,
    pub device_id: String,
    pub pnp_device_id: Option<String>,
    pub is_signed: bool,
    pub vendor_category: String,
    pub vendor_url: String,
    pub vendor_url_label: String,
    pub age_days: Option<i64>,
    pub recommendation: UpdateRecommendation,
    pub recommendation_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DriverScanResult {
    pub scanned_at: String,
    pub total_drivers: usize,
    pub by_vendor: Vec<(String, usize)>,
    pub by_recommendation: Vec<(String, usize)>,
    pub unsigned_count: usize,
    pub worth_checking_count: usize,
    pub drivers: Vec<DriverInfo>,
}

// ── Vendor mapping ────────────────────────────────────────────────

#[cfg(target_os = "windows")]
struct VendorLink {
    category: &'static str,
    url: &'static str,
    label: &'static str,
}

#[cfg(target_os = "windows")]
fn identify_vendor(manufacturer: &str, device_id: &str) -> VendorLink {
    let mfr = manufacturer.to_lowercase();
    let dev = device_id.to_uppercase();

    // PCI Vendor IDs (first check is authoritative)
    if dev.contains("VEN_10DE") || mfr.contains("nvidia") {
        return VendorLink {
            category: "NVIDIA",
            url: "https://www.nvidia.com/Download/index.aspx",
            label: "NVIDIA Driver Downloads",
        };
    }
    if dev.contains("VEN_1002") || mfr.contains("amd") || mfr.contains("advanced micro devices") {
        return VendorLink {
            category: "AMD",
            url: "https://www.amd.com/en/support",
            label: "AMD Support & Drivers",
        };
    }
    if dev.contains("VEN_8086") || mfr.contains("intel") {
        return VendorLink {
            category: "Intel",
            url: "https://www.intel.com/content/www/us/en/support/detect.html",
            label: "Intel Driver & Support Assistant",
        };
    }
    if dev.contains("VEN_10EC") || mfr.contains("realtek") {
        return VendorLink {
            category: "Realtek",
            url: "https://www.realtek.com/en/downloads",
            label: "Realtek Downloads",
        };
    }
    if mfr.contains("microsoft") {
        return VendorLink {
            category: "Microsoft",
            url: "ms-settings:windowsupdate",
            label: "Windows Update (built into Windows)",
        };
    }
    if mfr.contains("logitech") {
        return VendorLink {
            category: "Logitech",
            url: "https://support.logi.com/hc/en-us/categories/360001720113-Downloads",
            label: "Logitech Support",
        };
    }
    if mfr.contains("creative") {
        return VendorLink {
            category: "Creative",
            url: "https://support.creative.com/welcome.aspx",
            label: "Creative Support",
        };
    }
    if mfr.contains("asus") || dev.contains("VEN_1043") {
        return VendorLink {
            category: "ASUS",
            url: "https://www.asus.com/support/",
            label: "ASUS Support",
        };
    }
    if mfr.contains("dell") {
        return VendorLink {
            category: "Dell",
            url: "https://www.dell.com/support/home",
            label: "Dell Support",
        };
    }
    if mfr.contains("hewlett") || mfr.contains("hp ") || mfr.starts_with("hp") {
        return VendorLink {
            category: "HP",
            url: "https://support.hp.com/us-en/drivers",
            label: "HP Driver Downloads",
        };
    }
    if mfr.contains("lenovo") {
        return VendorLink {
            category: "Lenovo",
            url: "https://support.lenovo.com/us/en/",
            label: "Lenovo Support",
        };
    }
    if mfr.contains("qualcomm") {
        return VendorLink {
            category: "Qualcomm",
            url: "https://www.qualcomm.com/support",
            label: "Qualcomm Support",
        };
    }
    if mfr.contains("broadcom") {
        return VendorLink {
            category: "Broadcom",
            url: "https://www.broadcom.com/support/download-search",
            label: "Broadcom Downloads",
        };
    }
    if mfr.contains("mediatek") {
        return VendorLink {
            category: "MediaTek",
            url: "https://www.mediatek.com/products/wireless-connections",
            label: "MediaTek Support",
        };
    }
    if mfr.contains("razer") {
        return VendorLink {
            category: "Razer",
            url: "https://www.razer.com/support",
            label: "Razer Support",
        };
    }
    if mfr.contains("corsair") {
        return VendorLink {
            category: "Corsair",
            url: "https://help.corsair.com/hc/en-us",
            label: "Corsair Support",
        };
    }
    if mfr.contains("steelseries") {
        return VendorLink {
            category: "SteelSeries",
            url: "https://steelseries.com/gg",
            label: "SteelSeries GG",
        };
    }
    if mfr.contains("generic") || mfr.contains("standard") || mfr.is_empty() {
        return VendorLink {
            category: "Windows Built-in",
            url: "ms-settings:windowsupdate",
            label: "Windows Update (handles generic drivers)",
        };
    }

    VendorLink {
        category: "Other",
        url: "https://www.google.com/search",
        label: "Search for vendor (Google)",
    }
}

// ── Public API ────────────────────────────────────────────────────

pub fn scan_drivers() -> DriverScanResult {
    let drivers: Vec<DriverInfo> = {
        #[cfg(target_os = "windows")]
        {
            enumerate_windows_drivers()
        }
        #[cfg(not(target_os = "windows"))]
        {
            Vec::new()
        }
    };

    let scanned_at = chrono::Local::now()
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    let total_drivers = drivers.len();

    // Group counts by vendor
    let mut vendor_counts: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for d in &drivers {
        *vendor_counts.entry(d.vendor_category.clone()).or_insert(0) += 1;
    }
    let mut by_vendor: Vec<(String, usize)> = vendor_counts.into_iter().collect();
    by_vendor.sort_by(|a, b| b.1.cmp(&a.1));

    // Group counts by recommendation
    let mut rec_counts: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for d in &drivers {
        let key = format!("{:?}", d.recommendation);
        *rec_counts.entry(key).or_insert(0) += 1;
    }
    let by_recommendation: Vec<(String, usize)> = rec_counts.into_iter().collect();

    let unsigned_count = drivers.iter().filter(|d| !d.is_signed).count();
    let worth_checking_count = drivers
        .iter()
        .filter(|d| {
            d.recommendation == UpdateRecommendation::WorthChecking
                || d.recommendation == UpdateRecommendation::CheckForUpdates
        })
        .count();

    DriverScanResult {
        scanned_at,
        total_drivers,
        by_vendor,
        by_recommendation,
        unsigned_count,
        worth_checking_count,
        drivers,
    }
}

// ── Windows enumeration ───────────────────────────────────────────

#[cfg(target_os = "windows")]
fn enumerate_windows_drivers() -> Vec<DriverInfo> {
    // Win32_PnPSignedDriver is the friendliest WMI class for this — it
    // has DeviceName, Manufacturer, DriverVersion, DriverDate, IsSigned,
    // DeviceClass, and DeviceID all in one shot.
    let script = r#"
        Get-CimInstance -ClassName Win32_PnPSignedDriver -ErrorAction SilentlyContinue |
            Where-Object { $_.DeviceName -ne $null } |
            ForEach-Object {
                [PSCustomObject]@{
                    DeviceName = $_.DeviceName
                    Manufacturer = $_.Manufacturer
                    DriverVersion = $_.DriverVersion
                    DriverDate = if ($_.DriverDate) { $_.DriverDate.ToString('yyyy-MM-dd') } else { $null }
                    DeviceClass = $_.DeviceClass
                    DeviceID = $_.DeviceID
                    InfName = $_.InfName
                    IsSigned = $_.IsSigned
                }
            } | ConvertTo-Json -Compress -Depth 3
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

    let now = chrono::Local::now();
    let mut results = Vec::new();

    for (idx, item) in raw.iter().enumerate() {
        let device_name = item["DeviceName"]
            .as_str()
            .unwrap_or("Unknown")
            .to_string();
        let manufacturer = item["Manufacturer"]
            .as_str()
            .unwrap_or("Unknown")
            .to_string();
        let driver_version = item["DriverVersion"]
            .as_str()
            .unwrap_or("Unknown")
            .to_string();
        let driver_date: Option<String> =
            item["DriverDate"].as_str().map(String::from);
        let device_class = item["DeviceClass"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let device_id = item["DeviceID"].as_str().unwrap_or("").to_string();
        let pnp_device_id: Option<String> = item["InfName"].as_str().map(String::from);
        let is_signed = item["IsSigned"].as_bool().unwrap_or(false);

        let vendor = identify_vendor(&manufacturer, &device_id);

        // Compute age from driver date
        let age_days = driver_date
            .as_ref()
            .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
            .map(|date| (now.date_naive() - date).num_days());

        let (recommendation, reason) = classify_update_recommendation(age_days, is_signed);

        results.push(DriverInfo {
            id: format!("drv_{}", idx),
            device_name,
            manufacturer,
            driver_version,
            driver_date,
            device_class,
            device_id,
            pnp_device_id,
            is_signed,
            vendor_category: vendor.category.to_string(),
            vendor_url: vendor.url.to_string(),
            vendor_url_label: vendor.label.to_string(),
            age_days,
            recommendation,
            recommendation_reason: reason,
        });
    }

    // Sort: unsigned first, then worth-checking by age, then everything else alphabetically
    results.sort_by(|a, b| {
        let rec_order = |r: &UpdateRecommendation| match r {
            UpdateRecommendation::CheckForUpdates => 0,
            UpdateRecommendation::WorthChecking => 1,
            UpdateRecommendation::LikelyCurrent => 2,
            UpdateRecommendation::Unknown => 3,
        };
        let signed_order = |s: bool| if s { 1 } else { 0 };
        signed_order(a.is_signed)
            .cmp(&signed_order(b.is_signed))
            .then(rec_order(&a.recommendation).cmp(&rec_order(&b.recommendation)))
            .then(a.device_name.to_lowercase().cmp(&b.device_name.to_lowercase()))
    });

    results
}

#[cfg(target_os = "windows")]
fn classify_update_recommendation(
    age_days: Option<i64>,
    is_signed: bool,
) -> (UpdateRecommendation, String) {
    if !is_signed {
        return (
            UpdateRecommendation::CheckForUpdates,
            "Driver is unsigned — replace with a signed version from the vendor".to_string(),
        );
    }

    match age_days {
        None => (
            UpdateRecommendation::Unknown,
            "No driver date recorded — can't estimate age".to_string(),
        ),
        Some(days) if days > 1095 => (
            UpdateRecommendation::CheckForUpdates,
            format!(
                "Driver is {} years old — check vendor for a newer version",
                days / 365
            ),
        ),
        Some(days) if days > 730 => (
            UpdateRecommendation::WorthChecking,
            format!(
                "Driver is about {} years old — might be worth checking",
                days / 365
            ),
        ),
        Some(days) => (
            UpdateRecommendation::LikelyCurrent,
            format!("Driver is {} days old — likely current", days),
        ),
    }
}
