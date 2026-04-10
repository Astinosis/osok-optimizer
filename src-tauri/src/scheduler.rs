// Scheduler — "check on startup" auto-scan system.
//
// Design choice: we do NOT register a Windows Task Scheduler task or
// install a Windows service. Both options add system-level moving
// parts that can fail silently, survive uninstall in bad ways, or
// conflict with group policy.
//
// Instead, we use a simple "check on startup" model: every time the
// user opens OSOK Sentinel, we check which configured scans are
// overdue (based on their last_run timestamp + configured interval)
// and run them. For users who open the app weekly or more, this
// approximates scheduled scans without requiring any system-level
// configuration. For users who rarely open the app, their scans
// will be stale — but the "Health Report" on the dashboard will show
// them that and prompt them to re-scan.
//
// Runs are non-blocking from the UI's perspective: we spawn a
// background thread that does the work and updates history. The
// dashboard polls history for fresh results.
//
// Storage: %APPDATA%\osok-sentinel\schedule.json holds both the
// config (which scans, how often) and the last-run history.

use crate::{hardware_health, net_monitor, registry_cleaner, threat_hunter};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledScan {
    pub id: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub interval_days: u32,
    pub last_run: Option<String>,
    pub last_result_summary: Option<String>,
    pub last_issue_count: u64,
    pub last_status: Option<String>, // "ok" | "issues_found" | "error"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleConfig {
    pub scans: Vec<ScheduledScan>,
    pub last_check: Option<String>,
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        Self {
            scans: default_scans(),
            last_check: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanHistoryEntry {
    pub scan_id: String,
    pub scan_name: String,
    pub ran_at: String,
    pub duration_ms: u64,
    pub issue_count: u64,
    pub summary: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DueScanResult {
    pub ran_count: u32,
    pub skipped_count: u32,
    pub total_issues_found: u64,
    pub entries: Vec<ScanHistoryEntry>,
}

fn default_scans() -> Vec<ScheduledScan> {
    vec![
        ScheduledScan {
            id: "threat_hunt".to_string(),
            name: "Threat Hunter".to_string(),
            description:
                "Scans for suspicious persistence entries, unsigned binaries in user dirs, and sketchy scheduled tasks."
                    .to_string(),
            enabled: true,
            interval_days: 7,
            last_run: None,
            last_result_summary: None,
            last_issue_count: 0,
            last_status: None,
        },
        ScheduledScan {
            id: "hardware_health".to_string(),
            name: "Hardware Health".to_string(),
            description:
                "Checks SMART disk status, battery health, CPU temperature, and hardware error logs."
                    .to_string(),
            enabled: true,
            interval_days: 7,
            last_run: None,
            last_result_summary: None,
            last_issue_count: 0,
            last_status: None,
        },
        ScheduledScan {
            id: "network_monitor".to_string(),
            name: "Network Monitor".to_string(),
            description:
                "Cross-references every active network connection with the owning process's signature."
                    .to_string(),
            enabled: false,
            interval_days: 14,
            last_run: None,
            last_result_summary: None,
            last_issue_count: 0,
            last_status: None,
        },
        ScheduledScan {
            id: "registry_dead".to_string(),
            name: "Registry Dead Entries".to_string(),
            description:
                "Finds uninstall entries in Add/Remove Programs whose uninstallers no longer exist."
                    .to_string(),
            enabled: false,
            interval_days: 30,
            last_run: None,
            last_result_summary: None,
            last_issue_count: 0,
            last_status: None,
        },
    ]
}

// ── Public API ────────────────────────────────────────────────────

pub fn get_schedule_config() -> ScheduleConfig {
    load_config()
}

pub fn save_schedule_config(cfg: ScheduleConfig) -> Result<(), String> {
    save_config(&cfg)
}

pub fn update_scan_settings(
    scan_id: &str,
    enabled: bool,
    interval_days: u32,
) -> Result<(), String> {
    let mut cfg = load_config();
    if let Some(scan) = cfg.scans.iter_mut().find(|s| s.id == scan_id) {
        scan.enabled = enabled;
        scan.interval_days = interval_days.max(1);
        save_config(&cfg)
    } else {
        Err(format!("Scan '{}' not found", scan_id))
    }
}

pub fn get_scan_history() -> Vec<ScanHistoryEntry> {
    load_history()
}

/// Run any scans that are overdue. Called from the frontend on startup
/// (via a Tauri command) and also available as a manual "run all" trigger.
/// Runs them in the current thread — the Tauri command is invoked
/// asynchronously from the React side so this doesn't block the UI.
pub fn run_due_scans() -> DueScanResult {
    let mut cfg = load_config();
    let now = chrono::Local::now();
    let mut history = load_history();

    let mut ran_count = 0u32;
    let mut skipped_count = 0u32;
    let mut total_issues_found = 0u64;
    let mut entries = Vec::new();

    for scan in cfg.scans.iter_mut() {
        if !scan.enabled {
            skipped_count += 1;
            continue;
        }

        let is_due = match &scan.last_run {
            None => true,
            Some(ts) => chrono::DateTime::parse_from_rfc3339(ts)
                .map(|last| {
                    let days_since = now.signed_duration_since(last).num_days();
                    days_since >= scan.interval_days as i64
                })
                .unwrap_or(true),
        };

        if !is_due {
            skipped_count += 1;
            continue;
        }

        let start = std::time::Instant::now();
        let (issue_count, summary, status) = execute_scan(&scan.id);
        let duration_ms = start.elapsed().as_millis() as u64;
        let ran_at = now.to_rfc3339();

        scan.last_run = Some(ran_at.clone());
        scan.last_result_summary = Some(summary.clone());
        scan.last_issue_count = issue_count;
        scan.last_status = Some(status.clone());

        let entry = ScanHistoryEntry {
            scan_id: scan.id.clone(),
            scan_name: scan.name.clone(),
            ran_at,
            duration_ms,
            issue_count,
            summary,
            status,
        };

        history.push(entry.clone());
        entries.push(entry);
        ran_count += 1;
        total_issues_found += issue_count;
    }

    cfg.last_check = Some(now.to_rfc3339());
    let _ = save_config(&cfg);

    // Keep history bounded — last 100 entries
    if history.len() > 100 {
        let drop = history.len() - 100;
        history.drain(0..drop);
    }
    let _ = save_history(&history);

    DueScanResult {
        ran_count,
        skipped_count,
        total_issues_found,
        entries,
    }
}

/// Manually trigger a single scan regardless of schedule.
pub fn run_scan_now(scan_id: &str) -> Result<ScanHistoryEntry, String> {
    let mut cfg = load_config();
    let scan = cfg
        .scans
        .iter_mut()
        .find(|s| s.id == scan_id)
        .ok_or_else(|| format!("Scan '{}' not found", scan_id))?;

    let start = std::time::Instant::now();
    let (issue_count, summary, status) = execute_scan(scan_id);
    let duration_ms = start.elapsed().as_millis() as u64;
    let ran_at = chrono::Local::now().to_rfc3339();

    scan.last_run = Some(ran_at.clone());
    scan.last_result_summary = Some(summary.clone());
    scan.last_issue_count = issue_count;
    scan.last_status = Some(status.clone());

    let scan_name = scan.name.clone();
    save_config(&cfg)?;

    let entry = ScanHistoryEntry {
        scan_id: scan_id.to_string(),
        scan_name,
        ran_at,
        duration_ms,
        issue_count,
        summary,
        status,
    };

    let mut history = load_history();
    history.push(entry.clone());
    if history.len() > 100 {
        let drop = history.len() - 100;
        history.drain(0..drop);
    }
    save_history(&history)?;

    Ok(entry)
}

// ── Scan execution ────────────────────────────────────────────────

fn execute_scan(scan_id: &str) -> (u64, String, String) {
    match scan_id {
        "threat_hunt" => {
            let r = threat_hunter::scan_for_threats();
            let count = r.total_threats as u64;
            let summary = if count == 0 {
                "No threats detected".to_string()
            } else {
                format!(
                    "{} suspicious items found ({} persistence, {} unsigned binaries, {} tasks)",
                    count,
                    r.suspicious_persistence.len(),
                    r.unsigned_binaries.len(),
                    r.suspicious_tasks.len()
                )
            };
            let status = if count == 0 { "ok" } else { "issues_found" };
            (count, summary, status.to_string())
        }
        "hardware_health" => {
            let r = hardware_health::scan_hardware_health();
            let count = (r.critical_count + r.warning_count) as u64;
            let summary = if count == 0 {
                "Hardware is healthy".to_string()
            } else {
                format!(
                    "{} critical, {} warnings, {} to monitor",
                    r.critical_count, r.warning_count, r.monitor_count
                )
            };
            let status = if r.critical_count > 0 {
                "issues_found"
            } else if r.warning_count > 0 {
                "issues_found"
            } else {
                "ok"
            };
            (count, summary, status.to_string())
        }
        "network_monitor" => {
            let r = net_monitor::scan_network_connections();
            let count = (r.malicious_count + r.suspicious_count) as u64;
            let summary = if count == 0 {
                format!(
                    "{} connections scanned, nothing flagged",
                    r.total_connections
                )
            } else {
                format!(
                    "{} malicious, {} suspicious connections flagged",
                    r.malicious_count, r.suspicious_count
                )
            };
            let status = if count == 0 { "ok" } else { "issues_found" };
            (count, summary, status.to_string())
        }
        "registry_dead" => {
            let r = registry_cleaner::scan_dead_uninstall_entries();
            let count = r.total_count as u64;
            let summary = if count == 0 {
                "No dead uninstall entries".to_string()
            } else {
                format!("{} dead uninstall entries found", count)
            };
            let status = if count == 0 { "ok" } else { "issues_found" };
            (count, summary, status.to_string())
        }
        _ => (0, format!("Unknown scan: {}", scan_id), "error".to_string()),
    }
}

// ── Storage ───────────────────────────────────────────────────────

fn schedule_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_default()
        .join("osok-sentinel")
}

fn config_path() -> PathBuf {
    schedule_dir().join("schedule.json")
}

fn history_path() -> PathBuf {
    schedule_dir().join("scan-history.json")
}

fn load_config() -> ScheduleConfig {
    let path = config_path();
    if !path.exists() {
        return ScheduleConfig::default();
    }
    match fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<ScheduleConfig>(&s).ok())
    {
        Some(mut cfg) => {
            // Backfill any new default scans that weren't in the stored config
            let defaults = default_scans();
            for def in defaults {
                if !cfg.scans.iter().any(|s| s.id == def.id) {
                    cfg.scans.push(def);
                }
            }
            cfg
        }
        None => ScheduleConfig::default(),
    }
}

fn save_config(cfg: &ScheduleConfig) -> Result<(), String> {
    let dir = schedule_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Create dir: {}", e))?;
    let json =
        serde_json::to_string_pretty(cfg).map_err(|e| format!("Serialize: {}", e))?;
    fs::write(config_path(), json).map_err(|e| format!("Write: {}", e))?;
    Ok(())
}

fn load_history() -> Vec<ScanHistoryEntry> {
    let path = history_path();
    if !path.exists() {
        return Vec::new();
    }
    fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_history(history: &[ScanHistoryEntry]) -> Result<(), String> {
    let dir = schedule_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Create dir: {}", e))?;
    let json = serde_json::to_string_pretty(history)
        .map_err(|e| format!("Serialize: {}", e))?;
    fs::write(history_path(), json).map_err(|e| format!("Write: {}", e))?;
    Ok(())
}
