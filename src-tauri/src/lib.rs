mod cleaner;
mod processes;
mod scanner;
mod startup;

use cleaner::CleanSummary;
use processes::{ProcessInfo, StartupItem};
use scanner::{JunkScanResult, LargeFile, SystemInfo};
use startup::{BootOptimizationSummary, StartupEntry, ToggleResult};

#[tauri::command]
fn get_system_info() -> SystemInfo {
    scanner::get_system_info()
}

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
    cleaner::clean_by_categories(&temp_paths, &cache_paths, &log_paths, &crash_paths, &thumb_paths)
}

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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            get_system_info,
            scan_junk_files,
            find_large_files,
            clean_files,
            get_running_processes,
            get_startup_items,
            kill_process,
            scan_startup_entries,
            get_boot_optimization_summary,
            toggle_startup_entry,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
