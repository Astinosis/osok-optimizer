import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./NetworkMonitor.css";

type ThreatLevel = "Clean" | "Watch" | "Suspicious" | "Malicious";

interface NetworkConnection {
  id: string;
  protocol: string;
  local_address: string;
  local_port: number;
  remote_address: string;
  remote_port: number;
  state: string;
  pid: number;
  process_name: string;
  process_path: string | null;
  is_signed: boolean | null;
  in_user_writable_dir: boolean;
  remote_is_private: boolean;
  remote_is_loopback: boolean;
  threat_level: ThreatLevel;
  reasons: string[];
}

interface NetScanResult {
  scanned_at: string;
  total_connections: number;
  established_count: number;
  listening_count: number;
  clean_count: number;
  watch_count: number;
  suspicious_count: number;
  malicious_count: number;
  connections: NetworkConnection[];
}

interface VirusTotalResult {
  sha256: string;
  malicious_count: number;
  suspicious_count: number;
  harmless_count: number;
  undetected_count: number;
  threat_level: string;
  verdict: string;
  permalink: string | null;
  scan_date: string | null;
}

type Filter = "all" | "suspicious" | "established" | "listening";

function threatColor(level: ThreatLevel): string {
  switch (level) {
    case "Malicious":
      return "var(--danger)";
    case "Suspicious":
      return "var(--warning)";
    case "Watch":
      return "#e67e22";
    case "Clean":
      return "var(--success)";
  }
}

function formatRemote(c: NetworkConnection): string {
  if (c.state === "Listen") {
    return `${c.local_address}:${c.local_port}`;
  }
  return `${c.remote_address}:${c.remote_port}`;
}

function NetworkMonitor() {
  const [result, setResult] = useState<NetScanResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [filter, setFilter] = useState<Filter>("suspicious");
  const [search, setSearch] = useState("");
  const [vtResults, setVtResults] = useState<Map<string, VirusTotalResult>>(
    new Map(),
  );
  const [vtScanning, setVtScanning] = useState<Set<string>>(new Set());
  const [killing, setKilling] = useState<Set<number>>(new Set());
  const [error, setError] = useState<string | null>(null);

  const runScan = async () => {
    setLoading(true);
    setError(null);
    try {
      const r = await invoke<NetScanResult>("scan_network_connections");
      setResult(r);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const scanWithVt = async (conn: NetworkConnection) => {
    if (!conn.process_path) return;
    setVtScanning((s) => new Set(s).add(conn.id));
    try {
      const vt = await invoke<VirusTotalResult>("scan_file_with_virustotal", {
        path: conn.process_path,
      });
      setVtResults((m) => new Map(m).set(conn.id, vt));
    } catch (err) {
      setError(`VirusTotal: ${err}`);
    } finally {
      setVtScanning((s) => {
        const next = new Set(s);
        next.delete(conn.id);
        return next;
      });
    }
  };

  const killProcess = async (pid: number) => {
    if (!confirm(`Kill process ${pid}? This cannot be undone.`)) return;
    setKilling((s) => new Set(s).add(pid));
    try {
      await invoke("kill_process", { pid });
      // Refresh after kill
      await runScan();
    } catch (err) {
      setError(`Kill failed: ${err}`);
    } finally {
      setKilling((s) => {
        const next = new Set(s);
        next.delete(pid);
        return next;
      });
    }
  };

  // No auto-scan on mount. Signature checking every process's binary
  // is expensive — user-initiated only.

  const filtered = result
    ? result.connections.filter((c) => {
        // Text search
        if (search) {
          const q = search.toLowerCase();
          if (
            !c.process_name.toLowerCase().includes(q) &&
            !c.remote_address.toLowerCase().includes(q) &&
            !String(c.remote_port).includes(q) &&
            !c.state.toLowerCase().includes(q)
          ) {
            return false;
          }
        }
        // Filter mode
        switch (filter) {
          case "suspicious":
            return (
              c.threat_level === "Suspicious" ||
              c.threat_level === "Malicious" ||
              c.threat_level === "Watch"
            );
          case "established":
            return c.state === "Established";
          case "listening":
            return c.state === "Listen";
          default:
            return true;
        }
      })
    : [];

  return (
    <div className="network-monitor">
      <h2 className="page-title">Network Monitor</h2>

      {/* Summary */}
      {result && (
        <div className="netmon-summary">
          <div className="summary-metric total">
            <span className="metric-big">{result.total_connections}</span>
            <span className="metric-lbl">Total</span>
          </div>
          <div className="summary-metric established">
            <span className="metric-big">{result.established_count}</span>
            <span className="metric-lbl">Established</span>
          </div>
          <div className="summary-metric listening">
            <span className="metric-big">{result.listening_count}</span>
            <span className="metric-lbl">Listening</span>
          </div>
          <div className="summary-divider" />
          <div className="summary-metric clean">
            <span className="metric-big">{result.clean_count}</span>
            <span className="metric-lbl">Clean</span>
          </div>
          <div className="summary-metric watch">
            <span className="metric-big">{result.watch_count}</span>
            <span className="metric-lbl">Watch</span>
          </div>
          <div className="summary-metric suspicious">
            <span className="metric-big">{result.suspicious_count}</span>
            <span className="metric-lbl">Suspicious</span>
          </div>
          <div className="summary-metric malicious">
            <span className="metric-big">{result.malicious_count}</span>
            <span className="metric-lbl">Malicious</span>
          </div>
        </div>
      )}

      {/* Malicious/Suspicious alert */}
      {result &&
        (result.malicious_count > 0 || result.suspicious_count > 0) && (
          <div className="netmon-alert">
            {result.malicious_count > 0 && (
              <strong>
                {result.malicious_count} potentially MALICIOUS connection
                {result.malicious_count === 1 ? "" : "s"} detected.{" "}
              </strong>
            )}
            {result.suspicious_count > 0 && (
              <span>
                {result.suspicious_count} suspicious connection
                {result.suspicious_count === 1 ? "" : "s"} worth investigating.
              </span>
            )}
          </div>
        )}

      {/* Toolbar */}
      <div className="netmon-toolbar">
        <input
          type="text"
          className="search-input"
          placeholder="Search process, IP, port..."
          value={search}
          onChange={(e) => setSearch(e.target.value)}
        />
        <select
          className="filter-select"
          value={filter}
          onChange={(e) => setFilter(e.target.value as Filter)}
        >
          <option value="suspicious">Flagged Only</option>
          <option value="established">Established</option>
          <option value="listening">Listening</option>
          <option value="all">All Connections</option>
        </select>
        <button
          className="btn btn-primary"
          onClick={runScan}
          disabled={loading}
        >
          {loading ? "Scanning..." : "Re-scan"}
        </button>
      </div>

      {error && <div className="netmon-error">{error}</div>}

      {/* Connection list */}
      {loading && !result ? (
        <div className="page-loading">Enumerating network connections...</div>
      ) : filtered.length === 0 ? (
        <div className="empty-state">
          {filter === "suspicious"
            ? "No suspicious connections detected. Your network looks clean."
            : "No connections match your filter."}
        </div>
      ) : (
        <div className="conn-list">
          {filtered.map((conn) => {
            const vt = vtResults.get(conn.id);
            const isVt = vtScanning.has(conn.id);
            const isKilling = killing.has(conn.pid);

            return (
              <div
                key={conn.id}
                className={`conn-card threat-${conn.threat_level.toLowerCase()}`}
                style={{
                  borderLeftColor: threatColor(conn.threat_level),
                }}
              >
                <div className="conn-main">
                  <div className="conn-header">
                    <span className="conn-process">{conn.process_name}</span>
                    <span className="conn-pid">PID {conn.pid}</span>
                    <span
                      className="conn-threat"
                      style={{ color: threatColor(conn.threat_level) }}
                    >
                      {conn.threat_level}
                    </span>
                    <span className={`conn-state state-${conn.state.toLowerCase()}`}>
                      {conn.state}
                    </span>
                  </div>

                  <div className="conn-route">
                    <span className="conn-local">
                      {conn.local_address}:{conn.local_port}
                    </span>
                    <span className="conn-arrow">→</span>
                    <span className="conn-remote">{formatRemote(conn)}</span>
                    {conn.remote_is_loopback && (
                      <span className="conn-tag">loopback</span>
                    )}
                    {conn.remote_is_private && !conn.remote_is_loopback && (
                      <span className="conn-tag">LAN</span>
                    )}
                  </div>

                  {conn.process_path && (
                    <div className="conn-path" title={conn.process_path}>
                      {conn.process_path}
                    </div>
                  )}

                  <div className="conn-flags">
                    {conn.is_signed === true && (
                      <span className="flag signed">Signed ✓</span>
                    )}
                    {conn.is_signed === false && (
                      <span className="flag unsigned">Unsigned ✗</span>
                    )}
                    {conn.is_signed === null && (
                      <span className="flag unknown">Unsigned (unknown)</span>
                    )}
                    {conn.in_user_writable_dir && (
                      <span className="flag user-dir">User-writable dir</span>
                    )}
                  </div>

                  {conn.reasons.length > 0 &&
                    conn.threat_level !== "Clean" && (
                      <ul className="conn-reasons">
                        {conn.reasons.map((r, i) => (
                          <li key={i}>{r}</li>
                        ))}
                      </ul>
                    )}

                  {vt && (
                    <div
                      className="conn-vt"
                      style={{ borderColor: threatColor(vt.threat_level as ThreatLevel) }}
                    >
                      <div className="vt-head">
                        <strong>VirusTotal:</strong> {vt.verdict}
                      </div>
                      <div className="vt-counts">
                        <span className="c-mal">
                          {vt.malicious_count} malicious
                        </span>
                        <span className="c-sus">
                          {vt.suspicious_count} suspicious
                        </span>
                        <span className="c-ok">
                          {vt.harmless_count} harmless
                        </span>
                      </div>
                      {vt.permalink && (
                        <a
                          href={vt.permalink}
                          target="_blank"
                          rel="noopener noreferrer"
                          className="vt-link-out"
                        >
                          Full report →
                        </a>
                      )}
                    </div>
                  )}
                </div>

                <div className="conn-actions">
                  {conn.process_path && (
                    <button
                      className="btn-mini vt-btn"
                      onClick={() => scanWithVt(conn)}
                      disabled={isVt}
                      title="Scan binary with VirusTotal"
                    >
                      {isVt ? "..." : "Scan VT"}
                    </button>
                  )}
                  <button
                    className="btn-mini kill-btn"
                    onClick={() => killProcess(conn.pid)}
                    disabled={isKilling || conn.pid === 0}
                    title="Kill the owning process"
                  >
                    {isKilling ? "..." : "Kill"}
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {result && (
        <div className="netmon-footer">
          Last scan: {result.scanned_at}
        </div>
      )}
    </div>
  );
}

export default NetworkMonitor;
