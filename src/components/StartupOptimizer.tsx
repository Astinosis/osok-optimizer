import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useMode } from "../contexts/ModeContext";
import "./StartupOptimizer.css";

interface StartupEntry {
  id: string;
  name: string;
  display_name: string;
  command: string;
  source: string;
  source_path: string;
  enabled: boolean;
  boot_impact: string;
  is_bloatware: boolean;
  bloatware_reason: string | null;
  publisher: string | null;
}

interface BootOptimizationSummary {
  total_items: number;
  enabled_items: number;
  disabled_items: number;
  high_impact_count: number;
  medium_impact_count: number;
  low_impact_count: number;
  bloatware_count: number;
  estimated_current_boot_seconds: number;
  estimated_optimized_boot_seconds: number;
  items_recommended_to_disable: string[];
}

interface ToggleResult {
  id: string;
  name: string;
  new_state: boolean;
  success: boolean;
  error: string | null;
}

type FilterType = "all" | "bloatware" | "high" | "medium" | "low" | "enabled" | "disabled";

function impactColor(impact: string): string {
  switch (impact) {
    case "High": return "var(--danger)";
    case "Medium": return "var(--warning)";
    case "Low": return "var(--success)";
    default: return "var(--text-secondary)";
  }
}

function sourceLabel(source: string): string {
  switch (source) {
    case "RegistryHKCU": return "Registry (User)";
    case "RegistryHKLM": return "Registry (System)";
    case "TaskScheduler": return "Task Scheduler";
    case "StartupFolder": return "Startup Folder";
    case "Service": return "Windows Service";
    default: return source;
  }
}

function formatBootTime(seconds: number): string {
  if (seconds >= 60) {
    const mins = Math.floor(seconds / 60);
    const secs = seconds % 60;
    return `${mins}m ${secs}s`;
  }
  return `${seconds}s`;
}

function StartupOptimizer() {
  const { isSimple } = useMode();
  const [entries, setEntries] = useState<StartupEntry[]>([]);
  const [summary, setSummary] = useState<BootOptimizationSummary | null>(null);
  const [scanning, setScanning] = useState(false);
  const [filter, setFilter] = useState<FilterType>("all");
  const [search, setSearch] = useState("");
  const [toggling, setToggling] = useState<Set<string>>(new Set());
  const [errors, setErrors] = useState<Map<string, string>>(new Map());
  const [showSummary, setShowSummary] = useState(false);

  const handleScan = async () => {
    setScanning(true);
    setErrors(new Map());
    try {
      const [scannedEntries, bootSummary] = await Promise.all([
        invoke<StartupEntry[]>("scan_startup_entries"),
        invoke<BootOptimizationSummary>("get_boot_optimization_summary"),
      ]);
      setEntries(scannedEntries);
      setSummary(bootSummary);
    } catch (err) {
      console.error("Scan failed:", err);
    } finally {
      setScanning(false);
    }
  };

  const handleToggle = async (entry: StartupEntry) => {
    const newEnabled = !entry.enabled;
    setToggling((prev) => new Set(prev).add(entry.id));
    setErrors((prev) => {
      const next = new Map(prev);
      next.delete(entry.id);
      return next;
    });

    try {
      const result = await invoke<ToggleResult>("toggle_startup_entry", {
        entry,
        enable: newEnabled,
      });

      if (result.success) {
        setEntries((prev) =>
          prev.map((e) =>
            e.id === entry.id ? { ...e, enabled: result.new_state } : e,
          ),
        );
        // Refresh summary
        const bootSummary = await invoke<BootOptimizationSummary>(
          "get_boot_optimization_summary",
        );
        setSummary(bootSummary);
      } else {
        setErrors((prev) => new Map(prev).set(entry.id, result.error || "Unknown error"));
      }
    } catch (err) {
      setErrors((prev) => new Map(prev).set(entry.id, String(err)));
    } finally {
      setToggling((prev) => {
        const next = new Set(prev);
        next.delete(entry.id);
        return next;
      });
    }
  };

  const handleDisableRecommended = async () => {
    if (!summary) return;
    const toDisable = entries.filter(
      (e) => e.enabled && summary.items_recommended_to_disable.includes(e.id),
    );

    for (const entry of toDisable) {
      await handleToggle(entry);
    }
  };

  useEffect(() => {
    handleScan();
  }, []);

  const filteredEntries = entries.filter((e) => {
    if (search && !e.display_name.toLowerCase().includes(search.toLowerCase()) &&
        !e.command.toLowerCase().includes(search.toLowerCase())) {
      return false;
    }
    switch (filter) {
      case "bloatware": return e.is_bloatware;
      case "high": return e.boot_impact === "High";
      case "medium": return e.boot_impact === "Medium";
      case "low": return e.boot_impact === "Low";
      case "enabled": return e.enabled;
      case "disabled": return !e.enabled;
      default: return true;
    }
  });

  const enabledBloatware = entries.filter((e) => e.enabled && e.is_bloatware);
  const enabledHighImpact = entries.filter(
    (e) => e.enabled && e.boot_impact === "High" && !e.is_bloatware,
  );

  return (
    <div className="startup-optimizer">
      <h2 className="page-title">Startup Optimizer</h2>

      {/* Before/After Summary */}
      {summary && (
        <div className="boot-summary-bar">
          <button
            className="summary-toggle"
            onClick={() => setShowSummary(!showSummary)}
          >
            {showSummary ? "Hide" : "Show"} Boot Analysis
          </button>

          <div className="boot-times">
            <div className="boot-time current">
              <span className="boot-label">Current Boot</span>
              <span className="boot-value">
                ~{formatBootTime(summary.estimated_current_boot_seconds)}
              </span>
            </div>
            <span className="boot-arrow">→</span>
            <div className="boot-time optimized">
              <span className="boot-label">After Optimization</span>
              <span className="boot-value">
                ~{formatBootTime(summary.estimated_optimized_boot_seconds)}
              </span>
            </div>
            <div className="boot-savings">
              Save ~
              {formatBootTime(
                summary.estimated_current_boot_seconds -
                  summary.estimated_optimized_boot_seconds,
              )}
            </div>
          </div>
        </div>
      )}

      {showSummary && summary && (
        <div className="boot-detail-summary">
          <div className="summary-grid">
            <div className="summary-stat">
              <span className="stat-number">{summary.total_items}</span>
              <span className="stat-label">Total Items</span>
            </div>
            <div className="summary-stat">
              <span className="stat-number enabled">{summary.enabled_items}</span>
              <span className="stat-label">Enabled</span>
            </div>
            <div className="summary-stat">
              <span className="stat-number disabled">{summary.disabled_items}</span>
              <span className="stat-label">Disabled</span>
            </div>
            <div className="summary-stat">
              <span className="stat-number high">{summary.high_impact_count}</span>
              <span className="stat-label">High Impact</span>
            </div>
            <div className="summary-stat">
              <span className="stat-number medium">{summary.medium_impact_count}</span>
              <span className="stat-label">Medium Impact</span>
            </div>
            <div className="summary-stat">
              <span className="stat-number bloat">{summary.bloatware_count}</span>
              <span className="stat-label">Bloatware</span>
            </div>
          </div>

          {summary.items_recommended_to_disable.length > 0 && (
            <div className="recommendation-bar">
              <span>
                {summary.items_recommended_to_disable.length} items recommended to
                disable
              </span>
              <button
                className="btn btn-danger"
                onClick={handleDisableRecommended}
              >
                Disable All Recommended
              </button>
            </div>
          )}
        </div>
      )}

      {/* Bloatware Alert */}
      {enabledBloatware.length > 0 && (
        <div className="alert alert-bloatware">
          <strong>Windows 11 Bloatware Detected:</strong>{" "}
          {enabledBloatware.length} items are running that slow your boot.
          {enabledBloatware.slice(0, 5).map((e) => (
            <span key={e.id} className="bloatware-tag">
              {e.display_name}
            </span>
          ))}
          {enabledBloatware.length > 5 && (
            <span className="bloatware-more">
              +{enabledBloatware.length - 5} more
            </span>
          )}
        </div>
      )}

      {/* High Impact Alert */}
      {enabledHighImpact.length > 0 && (
        <div className="alert alert-high-impact">
          <strong>{enabledHighImpact.length} High-Impact Items:</strong>{" "}
          These add significant time to your boot.
        </div>
      )}

      {/* Toolbar */}
      <div className="optimizer-toolbar">
        <input
          type="text"
          placeholder="Search startup items..."
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          className="search-input"
        />
        <select
          value={filter}
          onChange={(e) => setFilter(e.target.value as FilterType)}
          className="filter-select"
        >
          <option value="all">All Items</option>
          <option value="bloatware">Bloatware</option>
          <option value="high">High Impact</option>
          <option value="medium">Medium Impact</option>
          <option value="low">Low Impact</option>
          <option value="enabled">Enabled</option>
          <option value="disabled">Disabled</option>
        </select>
        <button
          className="btn btn-primary"
          onClick={handleScan}
          disabled={scanning}
        >
          {scanning ? "Scanning..." : "Re-scan"}
        </button>
      </div>

      {/* Entry List */}
      {scanning && entries.length === 0 ? (
        <div className="page-loading">Scanning startup entries...</div>
      ) : (
        <div className="entry-list">
          {filteredEntries.map((entry) => (
            <div
              key={entry.id}
              className={`entry-card ${entry.is_bloatware ? "bloatware" : ""} ${!entry.enabled ? "entry-disabled" : ""}`}
            >
              <div className="entry-toggle">
                <label className="toggle-switch">
                  <input
                    type="checkbox"
                    checked={entry.enabled}
                    disabled={toggling.has(entry.id)}
                    onChange={() => handleToggle(entry)}
                  />
                  <span className="toggle-slider"></span>
                </label>
              </div>

              <div className="entry-info">
                <div className="entry-header">
                  <span className="entry-name">{entry.display_name}</span>
                  <span
                    className="impact-badge"
                    style={{ color: impactColor(entry.boot_impact) }}
                  >
                    {entry.boot_impact}
                  </span>
                  {entry.is_bloatware && (
                    <span className="bloatware-badge">BLOATWARE</span>
                  )}
                </div>
                {!isSimple && (
                  <div className="entry-command" title={entry.command}>
                    {entry.command}
                  </div>
                )}
                <div className="entry-meta">
                  <span className="entry-source">{sourceLabel(entry.source)}</span>
                  {entry.publisher && (
                    <span className="entry-publisher">{entry.publisher}</span>
                  )}
                </div>
                {entry.bloatware_reason && (
                  <div className="bloatware-reason">{entry.bloatware_reason}</div>
                )}
                {errors.get(entry.id) && (
                  <div className="entry-error">{errors.get(entry.id)}</div>
                )}
              </div>

              {toggling.has(entry.id) && (
                <div className="entry-spinner">...</div>
              )}
            </div>
          ))}

          {filteredEntries.length === 0 && !scanning && (
            <div className="empty-state">
              {entries.length === 0
                ? "No startup entries found. Click Re-scan to search."
                : "No items match your filter."}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

export default StartupOptimizer;
