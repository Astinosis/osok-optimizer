import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./HardenPanel.css";

interface PlannedAction {
  id: string;
  category: string;
  name: string;
  description: string;
  severity: string;
  reversible: boolean;
  requires_admin: boolean;
}

interface HardenPreview {
  security_fixes: PlannedAction[];
  bloatware_disables: PlannedAction[];
  high_impact_disables: PlannedAction[];
  total_actions: number;
  warnings: string[];
  security_checks_total: number;
  security_checks_passed: number;
  security_checks_unknown: number;
  security_checks_not_fixable: number;
  startup_entries_scanned: number;
}

interface HardenStepResult {
  action_id: string;
  action_name: string;
  category: string;
  success: boolean;
  message: string;
}

interface HardenResult {
  started_at: string;
  completed_at: string;
  total_attempted: number;
  total_succeeded: number;
  total_failed: number;
  steps: HardenStepResult[];
  scan_triggered: boolean;
  scan_message: string;
}

type Mode = "idle" | "loading" | "preview" | "running" | "result";

interface HardenOptions {
  apply_security_fixes: boolean;
  disable_bloatware: boolean;
  disable_high_impact: boolean;
  trigger_defender_scan: boolean;
}

function HardenPanel() {
  const [mode, setMode] = useState<Mode>("idle");
  const [preview, setPreview] = useState<HardenPreview | null>(null);
  const [result, setResult] = useState<HardenResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [options, setOptions] = useState<HardenOptions>({
    apply_security_fixes: true,
    disable_bloatware: true,
    disable_high_impact: false, // off by default — more invasive
    trigger_defender_scan: true,
  });

  // Per-item opt-out. When the preview loads, EVERY action starts
  // selected (id NOT in excluded set). User clicks a checkbox to
  // toggle a specific item's exclusion. This is how you keep Discord
  // and Steam while still disabling the rest.
  const [excludedIds, setExcludedIds] = useState<Set<string>>(new Set());

  const toggleExclusion = (id: string) => {
    setExcludedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  };

  const openPreview = async () => {
    setMode("loading");
    setError(null);
    setResult(null);
    setExcludedIds(new Set()); // reset per-item selections on fresh open
    try {
      const p = await invoke<HardenPreview>("preview_harden_actions");
      setPreview(p);
      setMode("preview");
    } catch (err) {
      setError(String(err));
      setMode("idle");
    }
  };

  const execute = async () => {
    setMode("running");
    setError(null);
    try {
      // Tauri v2 expects camelCase on the JS side, snake_case on Rust side
      const r = await invoke<HardenResult>("execute_harden", {
        applySecurityFixes: options.apply_security_fixes,
        disableBloatware: options.disable_bloatware,
        disableHighImpact: options.disable_high_impact,
        triggerDefenderScan: options.trigger_defender_scan,
        excludedIds: Array.from(excludedIds),
      });
      setResult(r);
      setMode("result");
    } catch (err) {
      setError(String(err));
      setMode("preview");
    }
  };

  const close = () => {
    setMode("idle");
    setPreview(null);
    setResult(null);
    setError(null);
    setExcludedIds(new Set());
  };

  // Count how many items would actually run (category checked AND
  // the individual item is not excluded)
  const countActiveInList = (list: PlannedAction[]): number =>
    list.filter((a) => !excludedIds.has(a.id)).length;

  const computePlannedCount = (): number => {
    if (!preview) return 0;
    let count = 0;
    if (options.apply_security_fixes)
      count += countActiveInList(preview.security_fixes);
    if (options.disable_bloatware)
      count += countActiveInList(preview.bloatware_disables);
    if (options.disable_high_impact)
      count += countActiveInList(preview.high_impact_disables);
    return count;
  };

  // Render a section's actions with per-item checkboxes so the user
  // can keep specific items even when the category is enabled.
  // emptyMessage is shown instead of "Nothing to do" when the list
  // is empty — allows each section to give honest diagnostic feedback
  // about what was actually scanned vs just saying "nothing".
  const renderActionList = (
    actions: PlannedAction[],
    enabled: boolean,
    emptyMessage: React.ReactNode,
  ) => {
    if (actions.length === 0) {
      return <div className="action-empty">{emptyMessage}</div>;
    }
    return (
      <ul className={`action-list ${!enabled ? "dimmed" : ""}`}>
        {actions.map((a) => {
          const isExcluded = excludedIds.has(a.id);
          return (
            <li
              key={a.id}
              className={`action-item ${isExcluded ? "excluded" : ""}`}
            >
              <label className="action-checkbox-label">
                <input
                  type="checkbox"
                  checked={!isExcluded}
                  disabled={!enabled}
                  onChange={() => toggleExclusion(a.id)}
                  className="action-checkbox"
                />
                <div className="action-item-body">
                  <span className="action-name">{a.name}</span>
                  <span className="action-desc">{a.description}</span>
                  <div className="action-meta">
                    <span
                      className={`meta-tag severity-${a.severity.toLowerCase()}`}
                    >
                      {a.severity}
                    </span>
                    {a.requires_admin && (
                      <span className="meta-tag admin">Admin required</span>
                    )}
                    {a.reversible && (
                      <span className="meta-tag reversible">Reversible</span>
                    )}
                  </div>
                </div>
              </label>
            </li>
          );
        })}
      </ul>
    );
  };

  return (
    <>
      {/* The card on the dashboard */}
      <div className="harden-card">
        <div className="harden-card-icon">🛡</div>
        <div className="harden-card-info">
          <h3>Harden My PC</h3>
          <p>
            Apply security fixes, disable Windows 11 bloatware, and trigger a
            Defender scan — all in one go. Shows you exactly what will change
            before touching anything.
          </p>
        </div>
        <button className="harden-card-btn" onClick={openPreview}>
          Start Harden
        </button>
      </div>

      {/* Modal */}
      {mode !== "idle" && (
        <div className="modal-overlay" onClick={close}>
          <div
            className="modal harden-modal"
            onClick={(e) => e.stopPropagation()}
          >
            {mode === "loading" && (
              <div className="harden-loading">
                <div className="spinner" />
                <p>Analyzing your system...</p>
              </div>
            )}

            {mode === "running" && (
              <div className="harden-loading">
                <div className="spinner" />
                <p>Applying changes...</p>
                <p className="subtle">This should take 10–30 seconds.</p>
              </div>
            )}

            {error && (
              <div className="harden-error">
                <strong>Error:</strong> {error}
              </div>
            )}

            {mode === "preview" && preview && (
              <>
                <div className="harden-header">
                  <h2>Review Actions</h2>
                  <button className="close-btn" onClick={close}>
                    ×
                  </button>
                </div>

                <p className="harden-intro">
                  The following changes will be made to your system. Review and
                  uncheck anything you want to skip. All actions are reversible.
                </p>

                {preview.warnings.length > 0 && (
                  <div className="harden-warnings">
                    {preview.warnings.map((w, i) => (
                      <div key={i} className="warning-item">
                        ⚠ {w}
                      </div>
                    ))}
                  </div>
                )}

                {/* Security fixes */}
                <div className="harden-section">
                  <label className="section-header">
                    <input
                      type="checkbox"
                      checked={options.apply_security_fixes}
                      onChange={(e) =>
                        setOptions({
                          ...options,
                          apply_security_fixes: e.target.checked,
                        })
                      }
                    />
                    <span className="section-title">
                      🔒 Security Fixes
                      <span className="section-count">
                        {preview.security_fixes.length}
                      </span>
                    </span>
                  </label>
                  {renderActionList(
                    preview.security_fixes,
                    options.apply_security_fixes,
                    <>
                      <div className="empty-good">
                        <span className="empty-good-icon">✓</span>
                        <div>
                          <strong>Your Windows security looks good.</strong>
                          <br />
                          We checked {preview.security_checks_total} important
                          settings (Defender, Firewall, UAC, SmartScreen,
                          ransomware protection, and more) — nothing needs
                          fixing right now.
                          {preview.security_checks_unknown > 0 && (
                            <>
                              <br />
                              <br />
                              <span className="warn-inline">
                                ⚠ {preview.security_checks_unknown} check
                                {preview.security_checks_unknown === 1
                                  ? ""
                                  : "s"}{" "}
                                couldn't be read on your PC. Visit the{" "}
                                <strong>Security Hardening</strong> page to see
                                which ones.
                              </span>
                            </>
                          )}
                        </div>
                      </div>
                    </>,
                  )}
                </div>

                {/* Bloatware */}
                <div className="harden-section">
                  <label className="section-header">
                    <input
                      type="checkbox"
                      checked={options.disable_bloatware}
                      onChange={(e) =>
                        setOptions({
                          ...options,
                          disable_bloatware: e.target.checked,
                        })
                      }
                    />
                    <span className="section-title">
                      🗑 Disable Bloatware
                      <span className="section-count">
                        {preview.bloatware_disables.length}
                      </span>
                    </span>
                  </label>
                  {renderActionList(
                    preview.bloatware_disables,
                    options.disable_bloatware,
                    <>
                      <div className="empty-good">
                        <span className="empty-good-icon">✓</span>
                        <div>
                          <strong>No Windows 11 bloatware found.</strong>
                          <br />
                          We looked at {preview.startup_entries_scanned}{" "}
                          startup entries and none of them are the usual
                          suspects (Teams, Widgets, Cortana, OneDrive, Xbox
                          services, Edge auto-run, etc.).
                        </div>
                      </div>
                    </>,
                  )}
                </div>

                {/* High impact */}
                <div className="harden-section">
                  <label className="section-header">
                    <input
                      type="checkbox"
                      checked={options.disable_high_impact}
                      onChange={(e) =>
                        setOptions({
                          ...options,
                          disable_high_impact: e.target.checked,
                        })
                      }
                    />
                    <span className="section-title">
                      ⚡ Disable High-Impact Startup Items
                      <span className="section-count">
                        {preview.high_impact_disables.length}
                      </span>
                      <span className="opt-in-note">(off by default)</span>
                    </span>
                  </label>
                  {renderActionList(
                    preview.high_impact_disables,
                    options.disable_high_impact,
                    <>
                      <div className="empty-good">
                        <span className="empty-good-icon">✓</span>
                        <div>
                          <strong>No heavy startup apps found.</strong>
                          <br />
                          Nothing on your startup list is known to
                          significantly slow your boot.
                        </div>
                      </div>
                    </>,
                  )}
                </div>

                {/* Defender scan */}
                <div className="harden-section">
                  <label className="section-header">
                    <input
                      type="checkbox"
                      checked={options.trigger_defender_scan}
                      onChange={(e) =>
                        setOptions({
                          ...options,
                          trigger_defender_scan: e.target.checked,
                        })
                      }
                    />
                    <span className="section-title">
                      🛡 Run Defender Quick Scan
                    </span>
                  </label>
                </div>

                <div className="harden-actions">
                  <button className="btn-cancel" onClick={close}>
                    Cancel
                  </button>
                  <button
                    className="btn-apply"
                    onClick={execute}
                    disabled={
                      computePlannedCount() === 0 &&
                      !options.trigger_defender_scan
                    }
                  >
                    Apply {computePlannedCount()} Actions
                    {options.trigger_defender_scan && " + Scan"}
                  </button>
                </div>
              </>
            )}

            {mode === "result" && result && (
              <>
                <div className="harden-header">
                  <h2>Harden Complete</h2>
                  <button className="close-btn" onClick={close}>
                    ×
                  </button>
                </div>

                <div className="result-summary">
                  <div className="result-stat succeeded">
                    <span className="stat-big">{result.total_succeeded}</span>
                    <span className="stat-lbl">Succeeded</span>
                  </div>
                  <div className="result-stat failed">
                    <span className="stat-big">{result.total_failed}</span>
                    <span className="stat-lbl">Failed</span>
                  </div>
                  <div className="result-stat total">
                    <span className="stat-big">{result.total_attempted}</span>
                    <span className="stat-lbl">Attempted</span>
                  </div>
                </div>

                {result.scan_triggered && (
                  <div className="scan-triggered">
                    ✓ Defender quick scan started in background. Check the
                    Defender Center for progress.
                  </div>
                )}

                <div className="result-steps">
                  <h4>Actions Taken</h4>
                  {result.steps.length === 0 ? (
                    <div className="action-empty">
                      No actions were applied.
                    </div>
                  ) : (
                    <ul className="steps-list">
                      {result.steps.map((step, i) => (
                        <li
                          key={i}
                          className={`step-item ${step.success ? "ok" : "fail"}`}
                        >
                          <span className="step-icon">
                            {step.success ? "✓" : "✗"}
                          </span>
                          <div className="step-info">
                            <div className="step-name">{step.action_name}</div>
                            <div className="step-msg">{step.message}</div>
                          </div>
                          <span className="step-category">{step.category}</span>
                        </li>
                      ))}
                    </ul>
                  )}
                </div>

                <div className="harden-actions">
                  <button className="btn-apply" onClick={close}>
                    Done
                  </button>
                </div>
              </>
            )}
          </div>
        </div>
      )}
    </>
  );
}

export default HardenPanel;
