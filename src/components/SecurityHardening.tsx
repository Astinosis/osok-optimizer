import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Tooltip, TECH_TERMS } from "./shared/Tooltip";
import "./SecurityHardening.css";

interface SecurityCheck {
  id: string;
  name: string;
  description: string;
  status: "Good" | "Warning" | "Critical" | "Unknown";
  current_value: string;
  recommended_value: string;
  fix_available: boolean;
  severity: "High" | "Medium" | "Low";
  details: string | null;
}

interface SecurityPosture {
  score: number;
  grade: string;
  checks: SecurityCheck[];
  good_count: number;
  warning_count: number;
  critical_count: number;
  fixable_count: number;
}

interface FixResult {
  check_id: string;
  success: boolean;
  message: string;
}

function statusColor(status: string): string {
  switch (status) {
    case "Good": return "var(--success)";
    case "Warning": return "var(--warning)";
    case "Critical": return "var(--danger)";
    default: return "var(--text-secondary)";
  }
}

function statusIcon(status: string): string {
  switch (status) {
    case "Good": return "✓";
    case "Warning": return "!";
    case "Critical": return "✗";
    default: return "?";
  }
}

function gradeColor(grade: string): string {
  switch (grade) {
    case "A": return "var(--success)";
    case "B": return "#a0d468";
    case "C": return "var(--warning)";
    case "D": return "#e67e22";
    default: return "var(--danger)";
  }
}

// Look up a plain-English explanation by matching known technical
// terms inside the check name. If we find a match, wrap the name
// in a tooltip. If not, render it plain.
function renderCheckName(name: string) {
  const lower = name.toLowerCase();
  const terms = [
    "uac",
    "smartscreen",
    "controlled folder access",
    "real-time protection",
    "bitlocker",
    "firewall",
    "defender",
  ];
  const match = terms.find((t) => lower.includes(t));
  if (match && TECH_TERMS[match]) {
    return (
      <Tooltip text={TECH_TERMS[match]}>
        <span className="check-name">{name}</span>
      </Tooltip>
    );
  }
  return <span className="check-name">{name}</span>;
}

function SecurityHardening() {
  const [posture, setPosture] = useState<SecurityPosture | null>(null);
  const [scanning, setScanning] = useState(false);
  const [fixing, setFixing] = useState<Set<string>>(new Set());
  const [fixResults, setFixResults] = useState<Map<string, FixResult>>(new Map());
  const [fixingAll, setFixingAll] = useState(false);

  const runCheck = async () => {
    setScanning(true);
    try {
      const result = await invoke<SecurityPosture>("run_security_posture_check");
      setPosture(result);
    } catch (err) {
      console.error("Posture check failed:", err);
    } finally {
      setScanning(false);
    }
  };

  const applyFix = async (checkId: string) => {
    setFixing((prev) => new Set(prev).add(checkId));
    try {
      const result = await invoke<FixResult>("apply_hardening_fix", {
        checkId,
      });
      setFixResults((prev) => new Map(prev).set(checkId, result));
      if (result.success) {
        await runCheck();
      }
    } catch (err) {
      setFixResults((prev) =>
        new Map(prev).set(checkId, {
          check_id: checkId,
          success: false,
          message: String(err),
        }),
      );
    } finally {
      setFixing((prev) => {
        const next = new Set(prev);
        next.delete(checkId);
        return next;
      });
    }
  };

  const applyAllFixes = async () => {
    setFixingAll(true);
    try {
      const results = await invoke<FixResult[]>("apply_all_hardening_fixes");
      const resultMap = new Map<string, FixResult>();
      results.forEach((r) => resultMap.set(r.check_id, r));
      setFixResults(resultMap);
      await runCheck();
    } catch (err) {
      console.error("Fix all failed:", err);
    } finally {
      setFixingAll(false);
    }
  };

  // No auto-check on mount — the posture check runs a dozen PowerShell
  // queries (Defender, Firewall, UAC, SmartScreen, etc). User clicks
  // "Check Security Posture" when they want a report.

  return (
    <div className="security-hardening">
      <h2 className="page-title">Security Hardening</h2>

      {scanning && !posture ? (
        <div className="page-loading">Checking security posture...</div>
      ) : posture ? (
        <>
          {/* Score card */}
          <div className="score-card">
            <div
              className="score-circle"
              style={{ borderColor: gradeColor(posture.grade) }}
            >
              <span
                className="score-grade"
                style={{ color: gradeColor(posture.grade) }}
              >
                {posture.grade}
              </span>
              <span className="score-value">{posture.score}/100</span>
            </div>
            <div className="score-info">
              <h3>Security Score</h3>
              <div className="score-stats">
                <div className="score-stat">
                  <span className="stat-num good">{posture.good_count}</span>
                  <span className="stat-lbl">Passing</span>
                </div>
                <div className="score-stat">
                  <span className="stat-num warn">{posture.warning_count}</span>
                  <span className="stat-lbl">Warnings</span>
                </div>
                <div className="score-stat">
                  <span className="stat-num crit">{posture.critical_count}</span>
                  <span className="stat-lbl">Critical</span>
                </div>
                <div className="score-stat">
                  <span className="stat-num fix">{posture.fixable_count}</span>
                  <span className="stat-lbl">Fixable</span>
                </div>
              </div>
            </div>
            <div className="score-actions">
              {posture.fixable_count > 0 && (
                <button
                  className="btn btn-danger fix-all"
                  onClick={applyAllFixes}
                  disabled={fixingAll}
                >
                  {fixingAll
                    ? "Fixing..."
                    : `Fix All (${posture.fixable_count})`}
                </button>
              )}
              <button
                className="btn btn-primary"
                onClick={runCheck}
                disabled={scanning}
              >
                Re-scan
              </button>
            </div>
          </div>

          {/* Check list */}
          <div className="checks-list">
            {posture.checks.map((check) => {
              const result = fixResults.get(check.id);
              const isFixing = fixing.has(check.id);

              return (
                <div
                  key={check.id}
                  className={`check-card status-${check.status.toLowerCase()}`}
                >
                  <div
                    className="check-icon"
                    style={{
                      background: statusColor(check.status),
                    }}
                  >
                    {statusIcon(check.status)}
                  </div>

                  <div className="check-info">
                    <div className="check-header">
                      {renderCheckName(check.name)}
                      <span className={`severity-tag severity-${check.severity.toLowerCase()}`}>
                        {check.severity}
                      </span>
                    </div>
                    <div className="check-description">{check.description}</div>
                    <div className="check-values">
                      <span className="check-current">
                        Current: <strong>{check.current_value}</strong>
                      </span>
                      <span className="check-arrow">→</span>
                      <span className="check-recommended">
                        Recommended: <strong>{check.recommended_value}</strong>
                      </span>
                    </div>
                    {check.details && (
                      <div className="check-details">{check.details}</div>
                    )}
                    {result && (
                      <div
                        className={`fix-result ${result.success ? "success" : "error"}`}
                      >
                        {result.success ? "✓" : "✗"} {result.message}
                      </div>
                    )}
                  </div>

                  {check.fix_available && check.status !== "Good" && (
                    <button
                      className="btn-fix"
                      onClick={() => applyFix(check.id)}
                      disabled={isFixing}
                    >
                      {isFixing ? "..." : "Fix"}
                    </button>
                  )}
                </div>
              );
            })}
          </div>

          <div className="admin-note">
            <strong>Note:</strong> Some fixes require administrator privileges.
            Run OSOK Sentinel as Administrator for full functionality.
          </div>
        </>
      ) : null}
    </div>
  );
}

export default SecurityHardening;
