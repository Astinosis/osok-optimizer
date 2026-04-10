// Maintenance — physical and digital maintenance reminders with
// plain-English "why it matters" explanations and "how to do it" guides.
//
// Tasks are time-based (N days since last completed) with some
// auto-detected status based on live system state (e.g. uptime for
// the "restart your PC" reminder).
//
// Completions are stored in %APPDATA%\osok-sentinel\maintenance.json
// as a simple HashMap<task_id, RFC3339 timestamp>.
//
// Every task has four fields a novice user needs:
//   title            — what to do
//   why_it_matters   — plain English, no jargon, explains the consequence
//   how_to_do_it     — step-by-step instructions
//   tech_help        — true if a tech is recommended for this task
//
// We deliberately err on the side of "you can do this yourself" because
// the whole point is to stop users from getting nickel-and-dimed by
// shady techs for work they can handle.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum MaintenanceStatus {
    Ok,
    DueSoon,
    Overdue,
    Unknown, // never marked done
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaintenanceTask {
    pub id: String,
    pub title: String,
    pub category: String,        // "Physical" | "Data" | "Network" | "Power"
    pub description: String,
    pub why_it_matters: String,
    pub how_to_do_it: String,
    pub frequency_days: u32,
    pub last_completed: Option<String>,
    pub next_due: Option<String>,
    pub days_since_completed: Option<i64>,
    pub days_until_due: Option<i64>,
    pub status: MaintenanceStatus,
    pub auto_detected: bool,
    pub tech_help_recommended: bool,
    pub applies_to_laptop: bool,
    pub applies_to_desktop: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaintenanceSummary {
    pub total_tasks: usize,
    pub ok_count: usize,
    pub due_soon_count: usize,
    pub overdue_count: usize,
    pub unknown_count: usize,
    pub top_overdue: Vec<MaintenanceTask>,
    pub all_tasks: Vec<MaintenanceTask>,
}

// ── Public API ────────────────────────────────────────────────────

pub fn get_maintenance_summary() -> MaintenanceSummary {
    let tasks = get_all_tasks();

    let ok_count = tasks
        .iter()
        .filter(|t| t.status == MaintenanceStatus::Ok)
        .count();
    let due_soon_count = tasks
        .iter()
        .filter(|t| t.status == MaintenanceStatus::DueSoon)
        .count();
    let overdue_count = tasks
        .iter()
        .filter(|t| t.status == MaintenanceStatus::Overdue)
        .count();
    let unknown_count = tasks
        .iter()
        .filter(|t| t.status == MaintenanceStatus::Unknown)
        .count();

    // Top overdue = the overdue ones, sorted by most overdue first
    let mut top_overdue: Vec<MaintenanceTask> = tasks
        .iter()
        .filter(|t| t.status == MaintenanceStatus::Overdue)
        .cloned()
        .collect();
    top_overdue.sort_by(|a, b| {
        a.days_until_due
            .unwrap_or(0)
            .cmp(&b.days_until_due.unwrap_or(0))
    });
    top_overdue.truncate(5);

    MaintenanceSummary {
        total_tasks: tasks.len(),
        ok_count,
        due_soon_count,
        overdue_count,
        unknown_count,
        top_overdue,
        all_tasks: tasks,
    }
}

pub fn mark_task_completed(task_id: &str) -> Result<(), String> {
    let mut completions = load_completions();
    let now = chrono::Local::now().to_rfc3339();
    completions.insert(task_id.to_string(), now);
    save_completions(&completions)
}

pub fn reset_task(task_id: &str) -> Result<(), String> {
    let mut completions = load_completions();
    completions.remove(task_id);
    save_completions(&completions)
}

// ── Task definitions ──────────────────────────────────────────────

fn get_all_tasks() -> Vec<MaintenanceTask> {
    let completions = load_completions();
    let mut tasks = Vec::new();

    // ── PHYSICAL (the whole point of adding this section) ─────────

    tasks.push(build_task(
        "dust_desktop",
        "Dust your PC's interior",
        "Physical",
        "Open the case and clean dust from fans, heatsinks, and intake vents.",
        "Dust buildup on fans and heatsinks causes overheating, which \
         thermal-throttles your CPU/GPU (making your PC slower) and \
         shortens component lifespan. A dusty PC can run 20°C hotter than \
         a clean one. This is the #1 thing most people never do that \
         shady techs charge $150+ to \"diagnose\".",
        "1. Power off and unplug everything. 2. Take the PC outside or to \
         a garage. 3. Get a can of compressed air (Amazon, $5) or an \
         electric duster (reusable, $30). 4. Open the side panel (usually \
         2 thumbscrews). 5. Spray each fan while holding the blades still \
         with a finger — spinning fans generate electricity and can fry \
         the motherboard. 6. Spray the CPU and GPU heatsinks, the PSU \
         intake, and the front/top dust filters. 7. Reassemble. Takes 10 \
         minutes. Never use a vacuum — static electricity.",
        180, // 6 months
        false,
        &completions,
        false,
        true,
    ));

    tasks.push(build_task(
        "dust_laptop",
        "Clean laptop vents",
        "Physical",
        "Blow compressed air through the intake and exhaust vents.",
        "Laptops have tiny fans in cramped spaces that clog with dust, \
         hair, and lint faster than desktops. Once they clog, the CPU \
         overheats within minutes, the laptop shuts off unexpectedly, \
         or the battery expands from heat damage. This is why old \
         laptops \"get slower\" — it's usually not software, it's thermal \
         throttling from clogged vents.",
        "1. Power off and unplug. 2. Take outside. 3. Get a can of \
         compressed air. 4. Identify the intake vents (usually the bottom \
         panel) and exhaust vents (usually the side or back). 5. Spray \
         short bursts INTO the exhaust vents to push dust backwards out \
         the intake. 6. Let any ejected dust clear before spraying again. \
         Do NOT keep the can upside down (releases liquid). Takes 5 \
         minutes.",
        90, // 3 months
        false,
        &completions,
        true,
        false,
    ));

    tasks.push(build_task(
        "check_cables",
        "Check your cables",
        "Physical",
        "Unplug and reseat every cable on your PC, monitor, and peripherals.",
        "Loose HDMI/DisplayPort/USB cables cause intermittent failures \
         that look like scary hardware problems (monitor going black, \
         keyboard not responding, random disconnects) but are actually \
         just a cable that worked itself loose over time. This is the \
         #2 thing shady techs charge to \"diagnose\" — they wiggle a \
         cable, charge $100, call it a day. Also look for any frayed or \
         chewed cables — that's a fire risk.",
        "1. Power off. 2. Unplug each cable on the back of your PC and \
         monitor, one at a time, and plug it firmly back in. Listen for \
         the click on Ethernet cables. 3. Look at the cable jackets — \
         if you see exposed wire, frayed outer layer, burn marks, or \
         pets have chewed them, replace the cable. Takes 5 minutes.",
        180,
        false,
        &completions,
        false,
        true,
    ));

    tasks.push(build_task(
        "clean_keyboard",
        "Clean your keyboard",
        "Physical",
        "Blow out debris and wipe down keys with isopropyl alcohol.",
        "Keyboards collect crumbs, dust, hair, and skin oils. Sticky keys \
         fail, bad keys make you hate your computer, and the average \
         keyboard carries more bacteria than a toilet seat (seriously, \
         this has been measured many times).",
        "1. Turn the keyboard upside down and shake out debris. 2. Use \
         compressed air between the keys in a zig-zag pattern. 3. Dampen \
         a microfiber cloth with 70% isopropyl alcohol (not dripping — \
         just damp). 4. Wipe each key and the surrounding plastic. 5. Let \
         dry 2 minutes. Takes 5 minutes total.",
        30,
        false,
        &completions,
        true,
        true,
    ));

    tasks.push(build_task(
        "clean_screen",
        "Clean your screens",
        "Physical",
        "Wipe down your monitor and any laptop screen.",
        "Dirty screens strain your eyes, cover the display, and built-up \
         grime can etch into the coating if left too long.",
        "1. Power off the screen so you can see the dirt. 2. Use a dry \
         microfiber cloth first (NOT paper towels — they scratch). 3. If \
         still dirty, dampen the cloth very slightly with distilled water \
         or a 50/50 water + 70% isopropyl alcohol mix. 4. Wipe in gentle \
         circles. 5. Never spray liquid directly on the screen. Takes 2 \
         minutes per screen.",
        30,
        false,
        &completions,
        true,
        true,
    ));

    tasks.push(build_task(
        "battery_calibration",
        "Calibrate laptop battery",
        "Power",
        "Drain to 0%, then charge to 100% without interruption.",
        "Laptop batteries use an internal \"fuel gauge\" chip that drifts \
         over time, reporting wrong percentages (\"45% remaining\" when \
         it's actually 10%, then suddenly shutting off). A full drain-\
         recharge cycle recalibrates the gauge. Also extends the battery's \
         useful life slightly.",
        "1. Unplug the charger. 2. Use the laptop normally until it \
         shuts off from low battery. 3. Plug in and charge to 100% \
         without using it if possible. 4. Once at 100%, you're done. \
         Do this every few months, not more often — full cycles are \
         also the thing that wears batteries out, so it's a balance.",
        120,
        false,
        &completions,
        true,
        false,
    ));

    // ── DATA / DIGITAL HYGIENE ────────────────────────────────────

    tasks.push(build_task(
        "backup_files",
        "Back up your important files",
        "Data",
        "Copy photos, documents, and anything irreplaceable somewhere safe.",
        "Hard drives WILL die. SSDs too, eventually. It's not a matter \
         of if but when. If you don't have a backup when it happens, \
         your photos, tax documents, work files, and everything you've \
         ever saved are gone forever — and data recovery services charge \
         $500–$2000 with no guarantee of success. This is the single \
         most important thing on this list, and 90% of people don't do \
         it until they've lost everything once.",
        "Pick ONE of these and stick with it: (a) External USB drive + \
         File History in Windows (Settings > Update & Security > Backup); \
         (b) OneDrive or Google Drive (free tier is enough for documents, \
         photos need the paid tier); (c) Backblaze ($9/month, backs up \
         your entire drive automatically). The best backup is the one \
         you actually do — don't overthink it. Having TWO backups in \
         different places is even better (one local + one cloud).",
        7,
        false,
        &completions,
        true,
        true,
    ));

    tasks.push(build_task(
        "review_extensions",
        "Review your browser extensions",
        "Data",
        "Remove extensions you don't actively use or don't recognize.",
        "Browser extensions can read everything on every page you visit — \
         passwords, bank details, credit cards, private messages. \
         Extensions that were safe when you installed them sometimes get \
         sold to sketchy new owners who push malicious updates (this has \
         happened to very popular extensions). If you're not actively \
         using one, it should not be installed.",
        "Visit the Browser Extensions page in OSOK Sentinel. For each \
         one: do you actively use it this month? If no, remove it. If \
         you don't recognize it at all, definitely remove it. Takes 5 \
         minutes.",
        90,
        false,
        &completions,
        true,
        true,
    ));

    tasks.push(build_task(
        "full_defender_scan",
        "Run a full Defender scan",
        "Data",
        "Full scan catches things quick scans miss.",
        "Quick scans only check common malware locations. Full scans \
         check every file on every drive, which catches things hiding \
         in unusual places. Takes hours but you can leave it running \
         overnight or while you're at work.",
        "Visit the Defender Center page in OSOK Sentinel. Click \"Full \
         Scan\". Leave your PC on and let it run. Can take 2–8 hours \
         depending on disk size.",
        30,
        false,
        &completions,
        false,
        true,
    ));

    tasks.push(build_task(
        "browser_history_cleanup",
        "Clear browser history and cookies",
        "Data",
        "Reduces tracking and frees up disk space.",
        "Browsers accumulate gigabytes of cache, history, cookies, and \
         tracking data over time. Clearing it periodically reduces \
         tracking, speeds up the browser, and frees disk space. Note: \
         this will log you out of websites.",
        "In Chrome/Edge: Ctrl+Shift+Delete > \"All time\" > check boxes \
         > Clear data. In Firefox: same shortcut. Or use OSOK Sentinel's \
         System Cleaner — it catches browser cache too, with quarantine \
         safety.",
        30,
        false,
        &completions,
        false,
        true,
    ));

    // ── NETWORK ───────────────────────────────────────────────────

    tasks.push(build_task(
        "router_firmware",
        "Update your router firmware",
        "Network",
        "Security patches for your home network.",
        "Router firmware has security vulnerabilities discovered \
         constantly. Out-of-date routers are one of the most common \
         entry points for attackers to get onto your home network — once \
         they're on your network, they can see everything, intercept \
         traffic, and pivot to other devices. Most people never update \
         their router. Ever. In the router's entire 10-year life.",
        "1. Find the router's IP — usually 192.168.1.1 or 192.168.0.1, \
         printed on a sticker on the router. 2. Type it in a browser. \
         3. Log in — default admin username/password is usually on the \
         same sticker. 4. Look for \"Firmware\", \"System Update\", or \
         \"Administration\" section. 5. Click Check for Updates / Update. \
         6. Wait a few minutes, router reboots. Takes 10 minutes.",
        180,
        false,
        &completions,
        true,
        true,
    ));

    tasks.push(build_task(
        "router_admin_password",
        "Change router admin password",
        "Network",
        "Don't use the default password printed on the router sticker.",
        "Default router admin passwords are in public databases indexed \
         by model number. Anyone within WiFi range (or who compromises \
         one device on your network) can look up your router's default \
         password and log into the admin page. From there they can \
         redirect all your DNS queries to malicious servers. Changing \
         this is a 2-minute task almost nobody does.",
        "1. Log in to your router admin page (see the router firmware \
         task for how). 2. Find \"Administration\", \"Security\", or \
         \"System\" section. 3. Look for \"Admin Password\" (NOT WiFi \
         password — that's different). 4. Set a strong new password. \
         5. Save. Write it down somewhere safe. Once a year is plenty.",
        365,
        false,
        &completions,
        true,
        true,
    ));

    // ── AUTO-DETECTED (override frequency with live system state) ─

    tasks.push(build_auto_detected_uptime_task());

    tasks
}

fn build_task(
    id: &str,
    title: &str,
    category: &str,
    description: &str,
    why: &str,
    how: &str,
    frequency_days: u32,
    tech_help: bool,
    completions: &HashMap<String, String>,
    laptop: bool,
    desktop: bool,
) -> MaintenanceTask {
    let last = completions.get(id).cloned();
    let (days_since, days_until, status, next_due) =
        compute_status(last.as_deref(), frequency_days);

    MaintenanceTask {
        id: id.to_string(),
        title: title.to_string(),
        category: category.to_string(),
        description: description.to_string(),
        why_it_matters: why.to_string(),
        how_to_do_it: how.to_string(),
        frequency_days,
        last_completed: last,
        next_due,
        days_since_completed: days_since,
        days_until_due: days_until,
        status,
        auto_detected: false,
        tech_help_recommended: tech_help,
        applies_to_laptop: laptop || (!laptop && !desktop),
        applies_to_desktop: desktop || (!laptop && !desktop),
    }
}

fn compute_status(
    last: Option<&str>,
    frequency_days: u32,
) -> (Option<i64>, Option<i64>, MaintenanceStatus, Option<String>) {
    match last {
        None => (None, None, MaintenanceStatus::Unknown, None),
        Some(ts) => {
            let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(ts) else {
                return (None, None, MaintenanceStatus::Unknown, None);
            };
            let now = chrono::Local::now();
            let days_since = now.signed_duration_since(parsed).num_days();
            let days_until = frequency_days as i64 - days_since;
            let next_due =
                (parsed + chrono::Duration::days(frequency_days as i64)).to_rfc3339();

            let status = if days_until <= 0 {
                MaintenanceStatus::Overdue
            } else if days_until <= 7 {
                MaintenanceStatus::DueSoon
            } else {
                MaintenanceStatus::Ok
            };

            (Some(days_since), Some(days_until), status, Some(next_due))
        }
    }
}

fn build_auto_detected_uptime_task() -> MaintenanceTask {
    let uptime_secs = sysinfo::System::uptime();
    let uptime_days = (uptime_secs / 86400) as i64;

    let (status, description) = if uptime_days >= 14 {
        (
            MaintenanceStatus::Overdue,
            format!("Your PC has been on for {} days — overdue for a restart.", uptime_days),
        )
    } else if uptime_days >= 7 {
        (
            MaintenanceStatus::DueSoon,
            format!("Your PC has been on for {} days. Consider restarting soon.", uptime_days),
        )
    } else {
        (
            MaintenanceStatus::Ok,
            format!("Your PC has been on for {} day{}. No restart needed yet.", uptime_days, if uptime_days == 1 { "" } else { "s" }),
        )
    };

    MaintenanceTask {
        id: "restart_pc".to_string(),
        title: "Restart your PC".to_string(),
        category: "Data".to_string(),
        description,
        why_it_matters: "Windows needs regular restarts to apply pending \
            updates, clear memory leaks, reset system state, and rotate \
            log files. PCs that run for weeks without restarting slowly \
            accumulate memory issues, zombie processes, and get sluggish. \
            Some updates (especially security ones) only fully apply \
            after a restart. \"I'll do it later\" for 3 months straight \
            is how you end up with that weirdly slow PC."
            .to_string(),
        how_to_do_it: "Save your work and close your tabs. Start Menu > \
            Power > Restart. Wait a few minutes for Windows to finish. \
            Done."
            .to_string(),
        frequency_days: 7,
        last_completed: None,
        next_due: None,
        days_since_completed: Some(uptime_days),
        days_until_due: Some(7 - uptime_days),
        status,
        auto_detected: true,
        tech_help_recommended: false,
        applies_to_laptop: true,
        applies_to_desktop: true,
    }
}

// ── Storage ───────────────────────────────────────────────────────

fn load_completions() -> HashMap<String, String> {
    let path = completions_path();
    if !path.exists() {
        return HashMap::new();
    }
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_completions(completions: &HashMap<String, String>) -> Result<(), String> {
    let path = completions_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config dir: {}", e))?;
    }
    let json = serde_json::to_string_pretty(completions)
        .map_err(|e| format!("Failed to serialize: {}", e))?;
    std::fs::write(&path, json).map_err(|e| format!("Failed to write: {}", e))?;
    Ok(())
}

fn completions_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_default()
        .join("osok-sentinel")
        .join("maintenance.json")
}
