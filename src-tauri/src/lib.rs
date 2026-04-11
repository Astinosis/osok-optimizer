mod browser_cleaner;
mod browser_ext;
mod cleaner;
mod config;
mod defender;
mod disk_analyzer;
mod driver_finder;
mod duplicate_finder;
mod harden;
mod hardening;
mod hardware_health;
mod maintenance;
mod net_monitor;
mod privacy_cleaner;
mod processes;
mod quarantine;
mod registry_cleaner;
mod scanner;
mod scheduler;
mod shell;
mod startup;
mod threat_hunter;

use browser_cleaner::{BrowserCleanResult, BrowserProfile};
use browser_ext::ExtensionScanResult;
use cleaner::CleanSummary;
use disk_analyzer::{DirectoryEntry, DiskAnalysis, DriveInfo};
use driver_finder::DriverScanResult;
use duplicate_finder::{DuplicateCleanResult, DuplicateScanResult};
use hardware_health::HardwareHealthReport;
use privacy_cleaner::{PrivacyBackup, PrivacyChangeResult, PrivacySummary};
use registry_cleaner::{RegistryBackup, RegistryCleanResult, RegistryScanSummary};
use scheduler::{DueScanResult, ScanHistoryEntry, ScheduleConfig};
use defender::{DefenderStatus, ScanOperation, ThreatRecord};
use harden::{HardenPreview, HardenResult};
use hardening::{FixResult, SecurityPosture};
use maintenance::MaintenanceSummary;
use net_monitor::NetScanResult;
use processes::{ProcessInfo, StartupItem};
use quarantine::{PurgeResult, QuarantineEntry, QuarantineStats, RestoreResult};
use scanner::{JunkScanResult, LargeFile, SystemInfo};
use startup::{BootOptimizationSummary, StartupEntry, ToggleResult};
use threat_hunter::{ThreatScanResult, VirusTotalResult};

// ── Dashboard / system info ──────────────────────────────────────
#[tauri::command]
fn get_system_info() -> SystemInfo {
    scanner::get_system_info()
}

// ── Cleaner ──────────────────────────────────────────────────────
#[tauri::command]
fn scan_junk_files() -> JunkScanResult {
    scanner::scan_junk_files()
}

#[tauri::command]
fn find_large_files(root: String, min_size_mb: u64) -> Vec<LargeFile> {
    scanner::find_large_files(&root, min_size_mb)
}

#[tauri::command]
fn clean_files(
    temp_paths: Vec<String>,
    cache_paths: Vec<String>,
    log_paths: Vec<String>,
    crash_paths: Vec<String>,
    thumb_paths: Vec<String>,
) -> CleanSummary {
    cleaner::clean_by_categories(
        &temp_paths,
        &cache_paths,
        &log_paths,
        &crash_paths,
        &thumb_paths,
    )
}

// ── Process Manager ──────────────────────────────────────────────
#[tauri::command]
fn get_running_processes() -> Vec<ProcessInfo> {
    processes::get_running_processes()
}

#[tauri::command]
fn get_startup_items() -> Vec<StartupItem> {
    processes::get_startup_items()
}

#[tauri::command]
fn kill_process(pid: u32) -> Result<(), String> {
    processes::kill_process(pid)
}

// ── Startup Optimizer ────────────────────────────────────────────
#[tauri::command]
fn scan_startup_entries() -> Vec<StartupEntry> {
    startup::scan_startup_entries()
}

#[tauri::command]
fn get_boot_optimization_summary() -> BootOptimizationSummary {
    let entries = startup::scan_startup_entries();
    startup::get_optimization_summary(&entries)
}

#[tauri::command]
fn toggle_startup_entry(entry: StartupEntry, enable: bool) -> ToggleResult {
    startup::toggle_startup_entry(&entry, enable)
}

// ── Security Hardening ───────────────────────────────────────────
#[tauri::command]
fn run_security_posture_check() -> SecurityPosture {
    hardening::run_security_posture_check()
}

#[tauri::command]
fn apply_hardening_fix(check_id: String) -> FixResult {
    hardening::apply_fix(&check_id)
}

#[tauri::command]
fn apply_all_hardening_fixes() -> Vec<FixResult> {
    let posture = hardening::run_security_posture_check();
    posture
        .checks
        .iter()
        .filter(|c| c.fix_available && c.status != hardening::CheckStatus::Good)
        .map(|c| hardening::apply_fix(&c.id))
        .collect()
}

// ── Threat Hunter ────────────────────────────────────────────────
#[tauri::command]
fn scan_for_threats() -> ThreatScanResult {
    threat_hunter::scan_for_threats()
}

#[tauri::command]
fn hash_file(path: String) -> Result<String, String> {
    threat_hunter::hash_file(&path)
}

#[tauri::command]
fn scan_file_with_virustotal(path: String) -> Result<VirusTotalResult, String> {
    threat_hunter::scan_file_with_virustotal(&path)
}

#[tauri::command]
fn virustotal_lookup(sha256: String) -> Result<VirusTotalResult, String> {
    threat_hunter::virustotal_lookup(&sha256)
}

#[tauri::command]
fn set_virustotal_key(key: String) -> Result<(), String> {
    config::set_virustotal_key(key)
}

#[tauri::command]
fn has_virustotal_key() -> bool {
    config::has_virustotal_key()
}

// ── Defender Integration ─────────────────────────────────────────
#[tauri::command]
fn get_defender_status() -> DefenderStatus {
    defender::get_defender_status()
}

#[tauri::command]
fn run_defender_quick_scan() -> ScanOperation {
    defender::run_quick_scan()
}

#[tauri::command]
fn run_defender_full_scan() -> ScanOperation {
    defender::run_full_scan()
}

#[tauri::command]
fn run_defender_offline_scan() -> ScanOperation {
    defender::run_offline_scan()
}

#[tauri::command]
fn update_defender_signatures() -> ScanOperation {
    defender::update_signatures()
}

#[tauri::command]
fn get_defender_threat_history() -> Vec<ThreatRecord> {
    defender::get_threat_history()
}

// ── Maintenance ─────────────────────────────────────────────────
#[tauri::command]
fn get_maintenance_summary() -> MaintenanceSummary {
    maintenance::get_maintenance_summary()
}

#[tauri::command]
fn mark_maintenance_task_completed(task_id: String) -> Result<(), String> {
    maintenance::mark_task_completed(&task_id)
}

#[tauri::command]
fn reset_maintenance_task(task_id: String) -> Result<(), String> {
    maintenance::reset_task(&task_id)
}

// ── Quarantine ──────────────────────────────────────────────────
#[tauri::command]
fn list_quarantine() -> Vec<QuarantineEntry> {
    quarantine::list_quarantine()
}

#[tauri::command]
fn get_quarantine_stats() -> QuarantineStats {
    quarantine::get_quarantine_stats()
}

#[tauri::command]
fn restore_quarantine_entry(id: String) -> RestoreResult {
    quarantine::restore_entry(&id)
}

#[tauri::command]
fn purge_quarantine_entry(id: String) -> Result<(), String> {
    quarantine::purge_entry(&id)
}

#[tauri::command]
fn purge_all_quarantine() -> PurgeResult {
    quarantine::purge_all()
}

#[tauri::command]
fn purge_expired_quarantine() -> PurgeResult {
    quarantine::purge_expired()
}

// ── Network Monitor ─────────────────────────────────────────────
#[tauri::command]
fn scan_network_connections() -> NetScanResult {
    net_monitor::scan_network_connections()
}

// ── Browser Extension Audit ─────────────────────────────────────
#[tauri::command]
fn scan_browser_extensions() -> ExtensionScanResult {
    browser_ext::scan_browser_extensions()
}

// ── Browser Data Cleaner ────────────────────────────────────────
#[tauri::command]
fn scan_browser_data() -> Vec<BrowserProfile> {
    browser_cleaner::scan_browser_data()
}

#[tauri::command]
fn clean_browser_items(paths: Vec<String>) -> BrowserCleanResult {
    browser_cleaner::clean_browser_items(paths)
}

// ── Registry Cleaner (dead uninstall entries only) ──────────────
#[tauri::command]
fn scan_dead_uninstall_entries() -> RegistryScanSummary {
    registry_cleaner::scan_dead_uninstall_entries()
}

#[tauri::command]
fn clean_dead_uninstall_entries(ids: Vec<String>) -> RegistryCleanResult {
    registry_cleaner::clean_dead_uninstall_entries(ids)
}

#[tauri::command]
fn list_registry_backups() -> Vec<RegistryBackup> {
    registry_cleaner::list_registry_backups()
}

// ── Duplicate Finder ────────────────────────────────────────────
#[tauri::command]
fn scan_duplicates(root: String, min_size_kb: u64) -> DuplicateScanResult {
    duplicate_finder::scan_duplicates(&root, min_size_kb)
}

#[tauri::command]
fn quarantine_duplicates(paths: Vec<String>) -> DuplicateCleanResult {
    duplicate_finder::quarantine_duplicates(paths)
}

// ── Driver Finder ───────────────────────────────────────────────
#[tauri::command]
fn scan_drivers() -> DriverScanResult {
    driver_finder::scan_drivers()
}

// ── Hardware Health ─────────────────────────────────────────────
#[tauri::command]
fn scan_hardware_health() -> HardwareHealthReport {
    hardware_health::scan_hardware_health()
}

// ── Scheduler / Auto-scan ───────────────────────────────────────
#[tauri::command]
fn get_schedule_config() -> ScheduleConfig {
    scheduler::get_schedule_config()
}

#[tauri::command]
fn update_scan_settings(
    scan_id: String,
    enabled: bool,
    interval_days: u32,
) -> Result<(), String> {
    scheduler::update_scan_settings(&scan_id, enabled, interval_days)
}

#[tauri::command]
fn get_scan_history() -> Vec<ScanHistoryEntry> {
    scheduler::get_scan_history()
}

#[tauri::command]
fn run_due_scans() -> DueScanResult {
    scheduler::run_due_scans()
}

#[tauri::command]
fn run_scan_now(scan_id: String) -> Result<ScanHistoryEntry, String> {
    scheduler::run_scan_now(&scan_id)
}

// ── Windows Privacy Cleaner ─────────────────────────────────────
#[tauri::command]
fn scan_privacy_settings() -> PrivacySummary {
    privacy_cleaner::scan_privacy_settings()
}

#[tauri::command]
fn apply_privacy_setting(setting_id: String) -> PrivacyChangeResult {
    privacy_cleaner::apply_privacy_setting(&setting_id)
}

#[tauri::command]
fn apply_all_privacy_fixes() -> Vec<PrivacyChangeResult> {
    privacy_cleaner::apply_all_privacy_fixes()
}

#[tauri::command]
fn list_privacy_backups() -> Vec<PrivacyBackup> {
    privacy_cleaner::list_privacy_backups()
}

#[tauri::command]
fn revert_privacy_change(backup_id: String) -> Result<(), String> {
    privacy_cleaner::revert_privacy_change(&backup_id)
}

// ── Disk Space Analyzer ─────────────────────────────────────────
#[tauri::command]
fn list_drives() -> Vec<DriveInfo> {
    disk_analyzer::list_drives()
}

#[tauri::command]
fn analyze_directory(path: String) -> Result<DiskAnalysis, String> {
    disk_analyzer::analyze_directory(&path)
}

#[tauri::command]
fn find_biggest_directories(
    root: String,
    max_depth: usize,
    limit: usize,
) -> Vec<DirectoryEntry> {
    disk_analyzer::find_biggest_directories(&root, max_depth, limit)
}

// ── Harden My PC (one-click orchestrator) ───────────────────────
#[tauri::command]
fn preview_harden_actions() -> HardenPreview {
    harden::preview_harden_actions()
}

#[tauri::command]
fn execute_harden(
    apply_security_fixes: bool,
    disable_bloatware: bool,
    disable_high_impact: bool,
    trigger_defender_scan: bool,
    excluded_ids: Vec<String>,
) -> HardenResult {
    harden::execute_harden(
        apply_security_fixes,
        disable_bloatware,
        disable_high_impact,
        trigger_defender_scan,
        excluded_ids,
    )
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .invoke_handler(tauri::generate_handler![
            // System / dashboard
            get_system_info,
            // Cleaner
            scan_junk_files,
            find_large_files,
            clean_files,
            // Process manager
            get_running_processes,
            get_startup_items,
            kill_process,
            // Startup optimizer
            scan_startup_entries,
            get_boot_optimization_summary,
            toggle_startup_entry,
            // Security hardening
            run_security_posture_check,
            apply_hardening_fix,
            apply_all_hardening_fixes,
            // Threat hunter
            scan_for_threats,
            hash_file,
            scan_file_with_virustotal,
            virustotal_lookup,
            set_virustotal_key,
            has_virustotal_key,
            // Defender integration
            get_defender_status,
            run_defender_quick_scan,
            run_defender_full_scan,
            run_defender_offline_scan,
            update_defender_signatures,
            get_defender_threat_history,
            // Network Monitor
            scan_network_connections,
            // Browser Extension Audit
            scan_browser_extensions,
            // Browser Data Cleaner
            scan_browser_data,
            clean_browser_items,
            // Registry Cleaner
            scan_dead_uninstall_entries,
            clean_dead_uninstall_entries,
            list_registry_backups,
            // Duplicate Finder
            scan_duplicates,
            quarantine_duplicates,
            // Disk Analyzer
            list_drives,
            analyze_directory,
            find_biggest_directories,
            // Privacy Cleaner
            scan_privacy_settings,
            apply_privacy_setting,
            apply_all_privacy_fixes,
            list_privacy_backups,
            revert_privacy_change,
            // Driver Finder
            scan_drivers,
            // Hardware Health
            scan_hardware_health,
            // Scheduler
            get_schedule_config,
            update_scan_settings,
            get_scan_history,
            run_due_scans,
            run_scan_now,
            // Quarantine
            list_quarantine,
            get_quarantine_stats,
            restore_quarantine_entry,
            purge_quarantine_entry,
            purge_all_quarantine,
            purge_expired_quarantine,
            // Maintenance
            get_maintenance_summary,
            mark_maintenance_task_completed,
            reset_maintenance_task,
            // Harden My PC
            preview_harden_actions,
            execute_harden,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
