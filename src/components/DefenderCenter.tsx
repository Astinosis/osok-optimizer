import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./DefenderCenter.css";

interface DefenderStatus {
  is_running: boolean;
  real_time_protection: boolean;
  antivirus_enabled: boolean;
  antispyware_enabled: boolean;
  behavior_monitor_enabled: boolean;
  signature_version: string;
  signature_age_days: number | null;
  engine_version: string;
  last_quick_scan: string | null;
  last_full_scan: string | null;
  computer_state: string;
}

interface ThreatRecord {
  threat_id: string;
  threat_name: string;
  severity: string;
  category: string;
  detection_time: string;
  resources: string[];
  action_success: boolean;
}

interface ScanOperation {
  scan_type: string;
  started: boolean;
  message: string;
}

function DefenderCenter() {
  const [status, setStatus] = useState<DefenderStatus | null>(null);
  const [threats, setThreats] = useState<ThreatRecord[]>([]);
  const [loading, setLoading] = useState(true);
  const [operation, setOperation] = useState<ScanOperation | null>(null);
  const [running, setRunning] = useState<string | null>(null);

  const loadData = async () => {
    setLoading(true);
    try {
      const [statusData, threatData] = await Promise.all([
        invoke<DefenderStatus>("get_defender_status"),
        invoke<ThreatRecord[]>("get_defender_threat_history"),
      ]);
      setStatus(statusData);
      setThreats(threatData);
    } catch (err) {
      console.error("Failed to load Defender data:", err);
    } finally {
      setLoading(false);
    }
  };

  const runOperation = async (command: string, opName: string) => {
    setRunning(opName);
    setOperation(null);
    try {
      const result = await invoke<ScanOperation>(command);
      setOperation(result);
      setTimeout(loadData, 1500);
    } catch (err) {
      setOperation({
        scan_type: opName,
        started: false,
        message: String(err),
      });
    } finally {
      setRunning(null);
    }
  };

  // No auto-load on mount. Defender status queries several PowerShell
  // cmdlets — user clicks "Check Status" when they want a report.

  const statusItems = status
    ? [
        {
          label: "Real-time Protection",
          value: status.real_time_protection,
        },
        { label: "Antivirus", value: status.antivirus_enabled },
        { label: "Antispyware", value: status.antispyware_enabled },
        {
          label: "Behavior Monitor",
          value: status.behavior_monitor_enabled,
        },
      ]
    : [];

  return (
    <div className="defender-center">
      <h2 className="page-title">Defender Center</h2>

      {loading && !status ? (
        <div className="page-loading">Loading Defender status...</div>
      ) : status ? (
        <>
          {/* Status Panel */}
          <div className="defender-status-panel">
            <div className="status-main">
              <div
                className={`shield-icon ${status.is_running ? "active" : "inactive"}`}
              >
                {status.is_running ? "🛡" : "⚠"}
              </div>
              <div className="status-text">
                <h3>
                  {status.is_running
                    ? "Defender is Protecting Your PC"
                    : "Defender is Not Running"}
                </h3>
                <span className="state-value">{status.computer_state}</span>
              </div>
            </div>

            <div className="status-grid">
              {statusItems.map((item, i) => (
                <div key={i} className="status-item">
                  <span
                    className={`status-dot ${item.value ? "on" : "off"}`}
                  ></span>
                  <span className="status-label">{item.label}</span>
                </div>
              ))}
            </div>

            <div className="defender-versions">
              <div className="version-item">
                <span className="version-label">Signature Version</span>
                <span className="version-value">{status.signature_version}</span>
              </div>
              <div className="version-item">
                <span className="version-label">Engine</span>
                <span className="version-value">{status.engine_version}</span>
              </div>
              {status.signature_age_days !== null && (
                <div className="version-item">
                  <span className="version-label">Signatures Age</span>
                  <span
                    className={`version-value ${status.signature_age_days > 7 ? "stale" : ""}`}
                  >
                    {status.signature_age_days} days
                  </span>
                </div>
              )}
            </div>
          </div>

          {/* Scan Actions */}
          <div className="scan-actions-panel">
            <h3>Scan Actions</h3>
            <div className="scan-buttons">
              <button
                className="scan-btn quick"
                onClick={() => runOperation("run_defender_quick_scan", "Quick")}
                disabled={running !== null}
              >
                <span className="scan-btn-icon">⚡</span>
                <span className="scan-btn-title">Quick Scan</span>
                <span className="scan-btn-desc">
                  Scans common malware locations (~5 min)
                </span>
              </button>

              <button
                className="scan-btn full"
                onClick={() => runOperation("run_defender_full_scan", "Full")}
                disabled={running !== null}
              >
                <span className="scan-btn-icon">🔍</span>
                <span className="scan-btn-title">Full Scan</span>
                <span className="scan-btn-desc">
                  Scans every file on disk (hours)
                </span>
              </button>

              <button
                className="scan-btn offline"
                onClick={() =>
                  runOperation("run_defender_offline_scan", "Offline")
                }
                disabled={running !== null}
              >
                <span className="scan-btn-icon">💤</span>
                <span className="scan-btn-title">Offline Scan</span>
                <span className="scan-btn-desc">
                  Reboots, scans before Windows loads
                </span>
              </button>

              <button
                className="scan-btn update"
                onClick={() =>
                  runOperation("update_defender_signatures", "SignatureUpdate")
                }
                disabled={running !== null}
              >
                <span className="scan-btn-icon">↻</span>
                <span className="scan-btn-title">Update Definitions</span>
                <span className="scan-btn-desc">
                  Download latest virus signatures
                </span>
              </button>
            </div>

            {operation && (
              <div
                className={`operation-result ${operation.started ? "success" : "error"}`}
              >
                <strong>{operation.scan_type}:</strong> {operation.message}
              </div>
            )}
          </div>

          {/* Threat History */}
          <div className="threat-history-panel">
            <h3>
              Threat History{" "}
              <span className="threat-history-count">({threats.length})</span>
            </h3>
            {threats.length === 0 ? (
              <div className="empty-state">
                No threats detected in your history.
              </div>
            ) : (
              <div className="threat-history-list">
                {threats.map((t, i) => (
                  <div key={i} className="threat-record">
                    <div className="threat-record-header">
                      <span className="threat-record-name">{t.threat_name}</span>
                      <span
                        className={`threat-record-action ${t.action_success ? "success" : "fail"}`}
                      >
                        {t.severity}
                      </span>
                    </div>
                    <div className="threat-record-meta">
                      <span>{t.category}</span>
                      <span>{t.detection_time}</span>
                    </div>
                    {t.resources.length > 0 && (
                      <div className="threat-record-resources">
                        {t.resources.slice(0, 3).map((r, ri) => (
                          <div key={ri} className="resource-path">
                            {r}
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>
        </>
      ) : null}
    </div>
  );
}

export default DefenderCenter;
