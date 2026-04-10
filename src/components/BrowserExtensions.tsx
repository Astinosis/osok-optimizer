import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useMode } from "../contexts/ModeContext";
import "./BrowserExtensions.css";

type RiskLevel = "Low" | "Medium" | "High" | "Critical";

interface BrowserExtension {
  id: string;
  extension_id: string;
  name: string;
  version: string;
  description: string | null;
  browser: string;
  profile: string;
  permissions: string[];
  host_permissions: string[];
  is_sideloaded: boolean;
  store_url: string | null;
  update_url: string | null;
  risk_level: RiskLevel;
  risk_reasons: string[];
  install_path: string;
  enabled: boolean;
}

interface ExtensionScanResult {
  scanned_at: string;
  total: number;
  chrome_count: number;
  edge_count: number;
  firefox_count: number;
  low_risk_count: number;
  medium_risk_count: number;
  high_risk_count: number;
  critical_count: number;
  sideloaded_count: number;
  extensions: BrowserExtension[];
}

type Filter = "all" | "flagged" | "sideloaded" | "chrome" | "edge" | "firefox";

function riskColor(r: RiskLevel): string {
  switch (r) {
    case "Critical":
      return "var(--danger)";
    case "High":
      return "#e67e22";
    case "Medium":
      return "var(--warning)";
    case "Low":
      return "var(--success)";
  }
}

function browserIcon(browser: string): string {
  switch (browser) {
    case "Chrome":
      return "🌐";
    case "Edge":
      return "🅴";
    case "Firefox":
      return "🦊";
    case "Brave":
      return "🦁";
    default:
      return "🌐";
  }
}

function BrowserExtensions() {
  const { isSimple } = useMode();
  const [result, setResult] = useState<ExtensionScanResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [filter, setFilter] = useState<Filter>("flagged");
  const [search, setSearch] = useState("");
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [error, setError] = useState<string | null>(null);

  const runScan = async () => {
    setLoading(true);
    setError(null);
    try {
      const r = await invoke<ExtensionScanResult>("scan_browser_extensions");
      setResult(r);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const toggleExpanded = (id: string) => {
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  };

  // No auto-scan on mount — walks all browser profile directories.
  // User clicks "Scan Extensions" when they want a report.

  const filtered = result
    ? result.extensions.filter((ext) => {
        if (search) {
          const q = search.toLowerCase();
          if (
            !ext.name.toLowerCase().includes(q) &&
            !ext.extension_id.toLowerCase().includes(q) &&
            !(ext.description || "").toLowerCase().includes(q)
          ) {
            return false;
          }
        }
        switch (filter) {
          case "flagged":
            return ext.risk_level !== "Low";
          case "sideloaded":
            return ext.is_sideloaded;
          case "chrome":
            return ext.browser === "Chrome";
          case "edge":
            return ext.browser === "Edge";
          case "firefox":
            return ext.browser === "Firefox";
          default:
            return true;
        }
      })
    : [];

  return (
    <div className="browser-extensions">
      <h2 className="page-title">Browser Extension Audit</h2>

      {/* Summary */}
      {result && (
        <div className="ext-summary">
          <div className="ext-metric total">
            <span className="ext-metric-big">{result.total}</span>
            <span className="ext-metric-lbl">Total Extensions</span>
          </div>
          <div className="summary-divider" />
          <div className="ext-metric browser-count">
            <span className="ext-metric-big">{result.chrome_count}</span>
            <span className="ext-metric-lbl">Chrome</span>
          </div>
          <div className="ext-metric browser-count">
            <span className="ext-metric-big">{result.edge_count}</span>
            <span className="ext-metric-lbl">Edge</span>
          </div>
          <div className="ext-metric browser-count">
            <span className="ext-metric-big">{result.firefox_count}</span>
            <span className="ext-metric-lbl">Firefox</span>
          </div>
          <div className="summary-divider" />
          <div className="ext-metric low">
            <span className="ext-metric-big">{result.low_risk_count}</span>
            <span className="ext-metric-lbl">Low</span>
          </div>
          <div className="ext-metric medium">
            <span className="ext-metric-big">{result.medium_risk_count}</span>
            <span className="ext-metric-lbl">Medium</span>
          </div>
          <div className="ext-metric high">
            <span className="ext-metric-big">{result.high_risk_count}</span>
            <span className="ext-metric-lbl">High</span>
          </div>
          <div className="ext-metric critical">
            <span className="ext-metric-big">{result.critical_count}</span>
            <span className="ext-metric-lbl">Critical</span>
          </div>
        </div>
      )}

      {/* Alerts */}
      {result && result.critical_count > 0 && (
        <div className="ext-alert critical-alert">
          <strong>{result.critical_count} CRITICAL</strong> risk extensions
          detected. These have dangerous permission combinations — review
          immediately.
        </div>
      )}
      {result && result.sideloaded_count > 0 && (
        <div className="ext-alert sideload-alert">
          <strong>{result.sideloaded_count} sideloaded</strong> extensions
          (not installed from the official browser store). Not necessarily
          malicious, but worth verifying.
        </div>
      )}

      {/* Toolbar */}
      <div className="ext-toolbar">
        <input
          type="text"
          className="search-input"
          placeholder="Search extensions..."
          value={search}
          onChange={(e) => setSearch(e.target.value)}
        />
        <select
          className="filter-select"
          value={filter}
          onChange={(e) => setFilter(e.target.value as Filter)}
        >
          <option value="flagged">Flagged Only</option>
          <option value="sideloaded">Sideloaded</option>
          <option value="chrome">Chrome</option>
          <option value="edge">Edge</option>
          <option value="firefox">Firefox</option>
          <option value="all">All Extensions</option>
        </select>
        <button
          className="btn btn-primary"
          onClick={runScan}
          disabled={loading}
        >
          {loading ? "Scanning..." : "Re-scan"}
        </button>
      </div>

      {error && <div className="ext-error">{error}</div>}

      {/* List */}
      {loading && !result ? (
        <div className="page-loading">Reading browser profiles...</div>
      ) : filtered.length === 0 ? (
        <div className="empty-state">
          {filter === "flagged"
            ? "No flagged extensions. Your browser extensions look clean."
            : "No extensions match your filter."}
        </div>
      ) : (
        <div className="ext-list">
          {filtered.map((ext) => {
            const isExpanded = expanded.has(ext.id);
            return (
              <div
                key={ext.id}
                className={`ext-card risk-${ext.risk_level.toLowerCase()}`}
                style={{ borderLeftColor: riskColor(ext.risk_level) }}
              >
                <div
                  className="ext-main"
                  onClick={() => toggleExpanded(ext.id)}
                >
                  <div className="ext-header">
                    <span className="browser-badge">
                      {browserIcon(ext.browser)} {ext.browser}
                    </span>
                    <span className="ext-name">{ext.name}</span>
                    <span className="ext-version">v{ext.version}</span>
                    <span
                      className="risk-badge"
                      style={{
                        background: riskColor(ext.risk_level),
                        color: "white",
                      }}
                    >
                      {ext.risk_level}
                    </span>
                    {!ext.enabled && (
                      <span className="status-badge disabled">Disabled</span>
                    )}
                    {ext.is_sideloaded && (
                      <span className="status-badge sideloaded">Sideloaded</span>
                    )}
                  </div>

                  {ext.description && (
                    <div className="ext-description">{ext.description}</div>
                  )}

                  <div className="ext-meta">
                    <span>Profile: {ext.profile}</span>
                    {!isSimple && (
                      <span>ID: {ext.extension_id.substring(0, 16)}...</span>
                    )}
                    <span className="expand-hint">
                      {isExpanded ? "▲ Hide details" : "▼ Show details"}
                    </span>
                  </div>

                  {/* Top reasons always visible for High/Critical */}
                  {(ext.risk_level === "High" ||
                    ext.risk_level === "Critical") &&
                    ext.risk_reasons.length > 0 && (
                      <ul className="ext-reasons-summary">
                        {ext.risk_reasons.slice(0, 2).map((r, i) => (
                          <li key={i}>{r}</li>
                        ))}
                        {ext.risk_reasons.length > 2 && (
                          <li className="more-link">
                            +{ext.risk_reasons.length - 2} more reasons
                          </li>
                        )}
                      </ul>
                    )}
                </div>

                {isExpanded && (
                  <div className="ext-details">
                    {ext.risk_reasons.length > 0 && (
                      <div className="detail-section">
                        <h4>Risk Analysis</h4>
                        <ul className="reasons-list">
                          {ext.risk_reasons.map((r, i) => (
                            <li key={i}>{r}</li>
                          ))}
                        </ul>
                      </div>
                    )}

                    {ext.host_permissions.length > 0 && (
                      <div className="detail-section">
                        <h4>Host Access ({ext.host_permissions.length})</h4>
                        <div className="perm-chips">
                          {ext.host_permissions.map((h, i) => (
                            <span key={i} className="perm-chip host-chip">
                              {h}
                            </span>
                          ))}
                        </div>
                      </div>
                    )}

                    {ext.permissions.length > 0 && (
                      <div className="detail-section">
                        <h4>Permissions ({ext.permissions.length})</h4>
                        <div className="perm-chips">
                          {ext.permissions.map((p, i) => (
                            <span key={i} className="perm-chip">
                              {p}
                            </span>
                          ))}
                        </div>
                      </div>
                    )}

                    <div className="detail-section">
                      <h4>Links</h4>
                      <div className="detail-links">
                        {ext.store_url && (
                          <a
                            href={ext.store_url}
                            target="_blank"
                            rel="noopener noreferrer"
                            className="detail-link"
                          >
                            View in store →
                          </a>
                        )}
                        <span className="detail-path" title={ext.install_path}>
                          {ext.install_path}
                        </span>
                      </div>
                    </div>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}

      {result && (
        <div className="netmon-footer">Last scan: {result.scanned_at}</div>
      )}
    </div>
  );
}

export default BrowserExtensions;
