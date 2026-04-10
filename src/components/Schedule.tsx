import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./Schedule.css";

interface ScheduledScan {
  id: string;
  name: string;
  description: string;
  enabled: boolean;
  interval_days: number;
  last_run: string | null;
  last_result_summary: string | null;
  last_issue_count: number;
  last_status: string | null;
}

interface ScheduleConfig {
  scans: ScheduledScan[];
  last_check: string | null;
}

interface ScanHistoryEntry {
  scan_id: string;
  scan_name: string;
  ran_at: string;
  duration_ms: number;
  issue_count: number;
  summary: string;
  status: string;
}

interface DueScanResult {
  ran_count: number;
  skipped_count: number;
  total_issues_found: number;
  entries: ScanHistoryEntry[];
}

function formatInterval(days: number): string {
  if (days === 1) return "daily";
  if (days === 3) return "every 3 days";
  if (days === 7) return "weekly";
  if (days === 14) return "every 2 weeks";
  if (days === 30) return "monthly";
  if (days === 90) return "quarterly";
  return `every ${days} days`;
}

function formatRelativeDate(iso: string | null): string {
  if (!iso) return "Never";
  try {
    const d = new Date(iso);
    return d.toLocaleString();
  } catch {
    return iso;
  }
}

function statusColor(status: string | null): string {
  switch (status) {
    case "ok":
      return "var(--success)";
    case "issues_found":
      return "var(--warning)";
    case "error":
      return "var(--danger)";
    default:
      return "var(--text-secondary)";
  }
}

function statusLabel(status: string | null): string {
  switch (status) {
    case "ok":
      return "Clean";
    case "issues_found":
      return "Issues found";
    case "error":
      return "Error";
    default:
      return "Never run";
  }
}

function Schedule() {
  const [config, setConfig] = useState<ScheduleConfig | null>(null);
  const [history, setHistory] = useState<ScanHistoryEntry[]>([]);
  const [loading, setLoading] = useState(false);
  const [runningScans, setRunningScans] = useState<Set<string>>(new Set());
  const [runAllInProgress, setRunAllInProgress] = useState(false);
  const [lastRunResult, setLastRunResult] = useState<DueScanResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  const loadData = async () => {
    setLoading(true);
    try {
      const [cfg, hist] = await Promise.all([
        invoke<ScheduleConfig>("get_schedule_config"),
        invoke<ScanHistoryEntry[]>("get_scan_history"),
      ]);
      setConfig(cfg);
      // Most recent first
      setHistory([...hist].reverse());
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const toggleScan = async (scan: ScheduledScan) => {
    try {
      await invoke("update_scan_settings", {
        scanId: scan.id,
        enabled: !scan.enabled,
        intervalDays: scan.interval_days,
      });
      await loadData();
    } catch (err) {
      setError(String(err));
    }
  };

  const changeInterval = async (scan: ScheduledScan, newDays: number) => {
    try {
      await invoke("update_scan_settings", {
        scanId: scan.id,
        enabled: scan.enabled,
        intervalDays: newDays,
      });
      await loadData();
    } catch (err) {
      setError(String(err));
    }
  };

  const runScanNow = async (scanId: string) => {
    setRunningScans((s) => new Set(s).add(scanId));
    try {
      await invoke<ScanHistoryEntry>("run_scan_now", { scanId });
      await loadData();
    } catch (err) {
      setError(String(err));
    } finally {
      setRunningScans((s) => {
        const next = new Set(s);
        next.delete(scanId);
        return next;
      });
    }
  };

  const runAllDue = async () => {
    setRunAllInProgress(true);
    setError(null);
    try {
      const result = await invoke<DueScanResult>("run_due_scans");
      setLastRunResult(result);
      await loadData();
    } catch (err) {
      setError(String(err));
    } finally {
      setRunAllInProgress(false);
    }
  };

  useEffect(() => {
    loadData();
  }, []);

  return (
    <div className="schedule">
      <h2 className="page-title">Scheduled Scans</h2>

      <div className="sched-intro">
        <p>
          Configure which scans run automatically and how often. Enabled
          scans run the next time you open OSOK Sentinel after their
          interval has passed — we don't register background services
          or tasks with your system, so nothing runs when OSOK Sentinel
          is closed.
        </p>
        <p>
          You can also trigger any scan manually at any time from this
          page or from the scan's dedicated page.
        </p>
      </div>

      {/* Last result banner */}
      {lastRunResult && (
        <div
          className={`sched-result ${lastRunResult.total_issues_found > 0 ? "warning" : "success"}`}
        >
          <strong>
            Ran {lastRunResult.ran_count} scan
            {lastRunResult.ran_count === 1 ? "" : "s"}
          </strong>
          {lastRunResult.skipped_count > 0 &&
            ` · ${lastRunResult.skipped_count} not due yet`}
          {lastRunResult.total_issues_found > 0 &&
            ` · ${lastRunResult.total_issues_found} issues found in total`}
          {lastRunResult.ran_count === 0 &&
            lastRunResult.total_issues_found === 0 &&
            " · Nothing was due"}
        </div>
      )}

      {error && (
        <div className="sched-error">
          {error}
          <button onClick={() => setError(null)}>dismiss</button>
        </div>
      )}

      {/* Action bar */}
      <div className="sched-action-bar">
        <button className="btn btn-primary" onClick={loadData} disabled={loading}>
          Refresh
        </button>
        <div style={{ flex: 1 }} />
        {config && config.last_check && (
          <span className="sched-last-check">
            Last checked: {formatRelativeDate(config.last_check)}
          </span>
        )}
        <button
          className="btn btn-danger"
          onClick={runAllDue}
          disabled={runAllInProgress}
        >
          {runAllInProgress ? "Running..." : "Run Due Scans Now"}
        </button>
      </div>

      {/* Scan config cards */}
      {loading && !config ? (
        <div className="page-loading">Loading schedule...</div>
      ) : config ? (
        <div className="sched-list">
          {config.scans.map((scan) => {
            const isRunning = runningScans.has(scan.id);
            return (
              <div
                key={scan.id}
                className={`sched-card ${scan.enabled ? "enabled" : "disabled"}`}
              >
                <div className="sched-card-top">
                  <div className="sched-card-info">
                    <div className="sched-card-name">
                      {scan.name}
                      <span
                        className="sched-status"
                        style={{ color: statusColor(scan.last_status) }}
                      >
                        {statusLabel(scan.last_status)}
                        {scan.last_issue_count > 0 && (
                          <> · {scan.last_issue_count}</>
                        )}
                      </span>
                    </div>
                    <div className="sched-card-desc">{scan.description}</div>
                  </div>

                  <label className="sched-toggle">
                    <input
                      type="checkbox"
                      checked={scan.enabled}
                      onChange={() => toggleScan(scan)}
                    />
                    <span className="sched-slider" />
                  </label>
                </div>

                {scan.enabled && (
                  <div className="sched-card-controls">
                    <div className="sched-interval-control">
                      <label>Frequency:</label>
                      <select
                        value={scan.interval_days}
                        onChange={(e) =>
                          changeInterval(scan, Number(e.target.value))
                        }
                      >
                        <option value={1}>Daily</option>
                        <option value={3}>Every 3 days</option>
                        <option value={7}>Weekly</option>
                        <option value={14}>Every 2 weeks</option>
                        <option value={30}>Monthly</option>
                        <option value={90}>Quarterly</option>
                      </select>
                      <span className="sched-interval-label">
                        Runs {formatInterval(scan.interval_days)}
                      </span>
                    </div>

                    <button
                      className="quick-btn"
                      onClick={() => runScanNow(scan.id)}
                      disabled={isRunning}
                    >
                      {isRunning ? "Running..." : "Run Now"}
                    </button>
                  </div>
                )}

                {scan.last_run && (
                  <div className="sched-card-last">
                    <span className="sched-last-label">Last run:</span>
                    <span className="sched-last-time">
                      {formatRelativeDate(scan.last_run)}
                    </span>
                    {scan.last_result_summary && (
                      <span className="sched-last-summary">
                        — {scan.last_result_summary}
                      </span>
                    )}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      ) : null}

      {/* History */}
      {history.length > 0 && (
        <div className="sched-history">
          <h3>Scan History</h3>
          <div className="sched-history-list">
            {history.slice(0, 20).map((entry, i) => (
              <div
                key={`${entry.ran_at}-${i}`}
                className={`sched-history-item status-${entry.status}`}
              >
                <div className="sched-history-header">
                  <span className="sched-history-name">{entry.scan_name}</span>
                  <span
                    className="sched-history-status"
                    style={{ color: statusColor(entry.status) }}
                  >
                    {statusLabel(entry.status)}
                  </span>
                </div>
                <div className="sched-history-summary">{entry.summary}</div>
                <div className="sched-history-meta">
                  {formatRelativeDate(entry.ran_at)} ·{" "}
                  {(entry.duration_ms / 1000).toFixed(1)}s
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}

export default Schedule;
