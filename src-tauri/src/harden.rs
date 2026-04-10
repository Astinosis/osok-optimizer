// Harden My PC — one-click orchestrator that runs:
//   1. Security hardening fixes (whichever are broken)
//   2. Disables Windows 11 bloatware in startup
//   3. Optionally disables high-impact startup items
//   4. Optionally kicks off a Defender quick scan
//
// Intentionally two-step: `preview_harden_actions` returns what would
// happen WITHOUT changing anything. The UI shows it, user confirms,
// then `execute_harden` runs it. Every action is reversible — security
// fixes can be undone from the Hardening page, disabled startup entries
// live in AutorunsDisabled registry subkeys and can be toggled back on,
// and Defender scans are read-only.

use crate::{defender, hardening, startup};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannedAction {
    pub id: String,
    pub category: String,
    pub name: String,
    pub description: String,
    pub severity: String,
    pub reversible: bool,
    pub requires_admin: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardenPreview {
    pub security_fixes: Vec<PlannedAction>,
    pub bloatware_disables: Vec<PlannedAction>,
    pub high_impact_disables: Vec<PlannedAction>,
    pub total_actions: usize,
    pub warnings: Vec<String>,

    // Diagnostic counts so the UI can give honest feedback
    // instead of a vague "Nothing to do" when 0 fixes are needed.
    pub security_checks_total: usize,       // total checks run
    pub security_checks_passed: usize,      // checks in Good state
    pub security_checks_unknown: usize,     // checks where status couldn't be determined
    pub security_checks_not_fixable: usize, // checks that need manual intervention
    pub startup_entries_scanned: usize,     // total enabled startup entries
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardenStepResult {
    pub action_id: String,
    pub action_name: String,
    pub category: String,
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardenResult {
    pub started_at: String,
    pub completed_at: String,
    pub total_attempted: usize,
    pub total_succeeded: usize,
    pub total_failed: usize,
    pub steps: Vec<HardenStepResult>,
    pub scan_triggered: bool,
    pub scan_message: String,
}

/// Build a preview of what a full harden would do, WITHOUT making any
/// changes. Used to power the confirmation modal.
pub fn preview_harden_actions() -> HardenPreview {
    let mut warnings = Vec::new();

    // ── Security fixes ────────────────────────────────────────────
    let posture = hardening::run_security_posture_check();

    // Diagnostic counts — honest feedback even when 0 fixes needed.
    let security_checks_total = posture.checks.len();
    let security_checks_passed = posture
        .checks
        .iter()
        .filter(|c| c.status == hardening::CheckStatus::Good)
        .count();
    let security_checks_unknown = posture
        .checks
        .iter()
        .filter(|c| c.status == hardening::CheckStatus::Unknown)
        .count();
    let security_checks_not_fixable = posture
        .checks
        .iter()
        .filter(|c| !c.fix_available)
        .count();

    let security_fixes: Vec<PlannedAction> = posture
        .checks
        .iter()
        .filter(|c| c.fix_available && c.status != hardening::CheckStatus::Good)
        .map(|c| PlannedAction {
            id: c.id.clone(),
            category: "security_fix".to_string(),
            name: c.name.clone(),
            description: format!("{} → {}", c.current_value, c.recommended_value),
            severity: format!("{:?}", c.severity),
            reversible: true,
            requires_admin: true,
        })
        .collect();

    if security_fixes.iter().any(|a| a.requires_admin) {
        warnings.push(
            "Some security fixes require administrator privileges. Run as admin if any fail."
                .to_string(),
        );
    }

    // If a meaningful chunk of checks came back Unknown, the scan
    // probably failed — tell the user explicitly rather than letting
    // the UI claim "nothing to do."
    if security_checks_unknown >= 3 {
        warnings.push(format!(
            "{} security checks couldn't be read (PowerShell query failed or returned \
             unexpected output). The Security Hardening page has the full per-check \
             details — start there if something looks off.",
            security_checks_unknown
        ));
    }

    // ── Startup bloatware + high-impact ───────────────────────────
    let entries = startup::scan_startup_entries();
    let startup_entries_scanned = entries.iter().filter(|e| e.enabled).count();

    let bloatware_disables: Vec<PlannedAction> = entries
        .iter()
        .filter(|e| e.enabled && e.is_bloatware)
        .map(|e| PlannedAction {
            id: e.id.clone(),
            category: "startup_disable".to_string(),
            name: e.display_name.clone(),
            description: e
                .bloatware_reason
                .clone()
                .unwrap_or_else(|| "Windows 11 bloatware".to_string()),
            severity: "High".to_string(),
            reversible: true,
            requires_admin: matches!(
                e.source,
                startup::StartupSource::RegistryHKLM | startup::StartupSource::Service
            ),
        })
        .collect();

    let high_impact_disables: Vec<PlannedAction> = entries
        .iter()
        .filter(|e| {
            e.enabled
                && !e.is_bloatware
                && e.boot_impact == startup::BootImpact::High
        })
        .map(|e| PlannedAction {
            id: e.id.clone(),
            category: "startup_disable".to_string(),
            name: e.display_name.clone(),
            description: format!("High boot impact: {}", e.command),
            severity: "Medium".to_string(),
            reversible: true,
            requires_admin: matches!(
                e.source,
                startup::StartupSource::RegistryHKLM | startup::StartupSource::Service
            ),
        })
        .collect();

    if !high_impact_disables.is_empty() {
        warnings.push(format!(
            "{} high-impact startup items found. These are not bloatware but slow boot significantly. \
             Disabling them is off by default — review before enabling.",
            high_impact_disables.len()
        ));
    }

    let total_actions =
        security_fixes.len() + bloatware_disables.len() + high_impact_disables.len();

    HardenPreview {
        security_fixes,
        bloatware_disables,
        high_impact_disables,
        total_actions,
        warnings,
        security_checks_total,
        security_checks_passed,
        security_checks_unknown,
        security_checks_not_fixable,
        startup_entries_scanned,
    }
}

/// Execute the harden operation with the given options. Every action
/// is captured in `steps` with its success state and a human-readable
/// message, so failures are visible and isolated.
///
/// `excluded_ids` lets the user opt specific items out of execution
/// even when their category checkbox is on. This is how the Review
/// Actions modal supports per-item "I want to keep this one" toggles
/// without throwing away the convenient category grouping.
pub fn execute_harden(
    apply_security_fixes: bool,
    disable_bloatware: bool,
    disable_high_impact: bool,
    trigger_defender_scan: bool,
    excluded_ids: Vec<String>,
) -> HardenResult {
    let started_at = chrono::Local::now()
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    let mut steps: Vec<HardenStepResult> = Vec::new();

    // Build a lookup set for O(1) exclusion checks
    let excluded: std::collections::HashSet<String> = excluded_ids.into_iter().collect();

    // ── 1. Apply security fixes ───────────────────────────────────
    if apply_security_fixes {
        let posture = hardening::run_security_posture_check();
        for check in posture
            .checks
            .iter()
            .filter(|c| c.fix_available && c.status != hardening::CheckStatus::Good)
        {
            // Skip any security fix the user unchecked in the preview
            let fix_action_id = format!("sec_{}", check.id);
            if excluded.contains(&fix_action_id) || excluded.contains(&check.id) {
                continue;
            }
            let result = hardening::apply_fix(&check.id);
            steps.push(HardenStepResult {
                action_id: check.id.clone(),
                action_name: check.name.clone(),
                category: "security_fix".to_string(),
                success: result.success,
                message: result.message,
            });
        }
    }

    // ── 2. Disable startup bloatware and/or high-impact items ─────
    if disable_bloatware || disable_high_impact {
        let entries = startup::scan_startup_entries();
        for entry in &entries {
            if !entry.enabled {
                continue;
            }
            // Skip any startup entry the user unchecked
            if excluded.contains(&entry.id) {
                continue;
            }
            let should_disable = (disable_bloatware && entry.is_bloatware)
                || (disable_high_impact
                    && !entry.is_bloatware
                    && entry.boot_impact == startup::BootImpact::High);

            if !should_disable {
                continue;
            }

            let result = startup::toggle_startup_entry(entry, false);
            steps.push(HardenStepResult {
                action_id: entry.id.clone(),
                action_name: entry.display_name.clone(),
                category: if entry.is_bloatware {
                    "bloatware_disable".to_string()
                } else {
                    "high_impact_disable".to_string()
                },
                success: result.success,
                message: if result.success {
                    "Disabled (moved to AutorunsDisabled, reversible)".to_string()
                } else {
                    result.error.unwrap_or_else(|| "Failed".to_string())
                },
            });
        }
    }

    // ── 3. Trigger Defender quick scan (last, runs in background) ─
    let (scan_triggered, scan_message) = if trigger_defender_scan {
        let op = defender::run_quick_scan();
        (op.started, op.message)
    } else {
        (false, "Skipped by user".to_string())
    };

    let total_attempted = steps.len();
    let total_succeeded = steps.iter().filter(|s| s.success).count();
    let total_failed = total_attempted - total_succeeded;
    let completed_at = chrono::Local::now()
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();

    HardenResult {
        started_at,
        completed_at,
        total_attempted,
        total_succeeded,
        total_failed,
        steps,
        scan_triggered,
        scan_message,
    }
}
