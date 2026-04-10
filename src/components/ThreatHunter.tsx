import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useMode } from "../contexts/ModeContext";
import "./ThreatHunter.css";

interface SuspiciousEntry {
  id: string;
  category: string;
  name: string;
  path: string;
  reason: string;
  threat_level: "Clean" | "Suspicious" | "Malicious" | "Unknown";
  is_signed: boolean | null;
  publisher: string | null;
  size_bytes: number | null;
  sha256: string | null;
}

interface ThreatScanResult {
  scanned_at: string;
  unsigned_binaries: SuspiciousEntry[];
  suspicious_tasks: SuspiciousEntry[];
  suspicious_persistence: SuspiciousEntry[];
  hosts_file_entries: SuspiciousEntry[];
  dns_anomalies: SuspiciousEntry[];
  total_threats: number;
}

interface VirusTotalResult {
  sha256: string;
  malicious_count: number;
  suspicious_count: number;
  harmless_count: number;
  undetected_count: number;
  threat_level: "Clean" | "Suspicious" | "Malicious" | "Unknown";
  verdict: string;
  permalink: string | null;
  scan_date: string | null;
}

function threatColor(level: string): string {
  switch (level) {
    case "Malicious": return "var(--danger)";
    case "Suspicious": return "var(--warning)";
    case "Clean": return "var(--success)";
    default: return "var(--text-secondary)";
  }
}

function ThreatHunter() {
  const { isSimple } = useMode();
  const [scanResult, setScanResult] = useState<ThreatScanResult | null>(null);
  const [scanning, setScanning] = useState(false);
  const [vtResults, setVtResults] = useState<Map<string, VirusTotalResult>>(
    new Map(),
  );
  const [vtScanning, setVtScanning] = useState<Set<string>>(new Set());
  const [hasVtKey, setHasVtKey] = useState(false);
  const [showKeyPrompt, setShowKeyPrompt] = useState(false);
  const [vtKeyInput, setVtKeyInput] = useState("");
  const [vtErrors, setVtErrors] = useState<Map<string, string>>(new Map());

  const checkVtKey = async () => {
    const has = await invoke<boolean>("has_virustotal_key");
    setHasVtKey(has);
  };

  const saveVtKey = async () => {
    if (!vtKeyInput.trim()) return;
    try {
      await invoke("set_virustotal_key", { key: vtKeyInput.trim() });
      setHasVtKey(true);
      setShowKeyPrompt(false);
      setVtKeyInput("");
    } catch (err) {
      console.error("Failed to save key:", err);
    }
  };

  const runScan = async () => {
    setScanning(true);
    setVtResults(new Map());
    setVtErrors(new Map());
    try {
      const result = await invoke<ThreatScanResult>("scan_for_threats");
      setScanResult(result);
    } catch (err) {
      console.error("Threat scan failed:", err);
    } finally {
      setScanning(false);
    }
  };

  const scanWithVirusTotal = async (entry: SuspiciousEntry) => {
    if (!hasVtKey) {
      setShowKeyPrompt(true);
      return;
    }

    setVtScanning((prev) => new Set(prev).add(entry.id));
    setVtErrors((prev) => {
      const next = new Map(prev);
      next.delete(entry.id);
      return next;
    });

    try {
      const result = await invoke<VirusTotalResult>(
        "scan_file_with_virustotal",
        { path: entry.path },
      );
      setVtResults((prev) => new Map(prev).set(entry.id, result));
    } catch (err) {
      setVtErrors((prev) => new Map(prev).set(entry.id, String(err)));
    } finally {
      setVtScanning((prev) => {
        const next = new Set(prev);
        next.delete(entry.id);
        return next;
      });
    }
  };

  // Only check the (cheap) VirusTotal key on mount. Do NOT auto-run
  // the threat hunt — it walks the filesystem and runs signature
  // checks on every binary, which is expensive and should only fire
  // when the user explicitly asks for it.
  useEffect(() => {
    checkVtKey();
  }, []);

  const sections = scanResult
    ? [
        {
          key: "persistence",
          label: "Suspicious Persistence",
          items: scanResult.suspicious_persistence,
          scannable: false,
        },
        {
          key: "unsigned",
          label: "Unsigned Binaries",
          items: scanResult.unsigned_binaries,
          scannable: true,
        },
        {
          key: "tasks",
          label: "Suspicious Scheduled Tasks",
          items: scanResult.suspicious_tasks,
          scannable: false,
        },
        {
          key: "hosts",
          label: "Hosts File Modifications",
          items: scanResult.hosts_file_entries,
          scannable: false,
        },
        {
          key: "dns",
          label: "DNS Anomalies",
          items: scanResult.dns_anomalies,
          scannable: false,
        },
      ]
    : [];

  return (
    <div className="threat-hunter">
      <h2 className="page-title">Threat Hunter</h2>

      {/* VirusTotal key prompt modal */}
      {showKeyPrompt && (
        <div className="modal-overlay" onClick={() => setShowKeyPrompt(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()}>
            <h3>VirusTotal API Key</h3>
            <p>
              To scan files with VirusTotal, you need a free API key.
              <br />
              <br />
              1. Sign up at{" "}
              <strong>https://www.virustotal.com/gui/my-apikey</strong>
              <br />
              2. Copy your API key
              <br />
              3. Paste it below
              <br />
              <br />
              The key is stored locally and never sent anywhere except to
              VirusTotal directly.
            </p>
            <input
              type="password"
              placeholder="Paste API key here..."
              value={vtKeyInput}
              onChange={(e) => setVtKeyInput(e.target.value)}
              className="search-input"
            />
            <div className="modal-actions">
              <button
                className="btn btn-primary"
                onClick={saveVtKey}
                disabled={!vtKeyInput.trim()}
              >
                Save Key
              </button>
              <button
                className="btn"
                onClick={() => setShowKeyPrompt(false)}
                style={{
                  background: "var(--bg-hover)",
                  color: "var(--text-primary)",
                }}
              >
                Cancel
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Summary bar */}
      {scanResult && (
        <div className="hunter-summary">
          <div className="threat-count">
            <span className="count-number">{scanResult.total_threats}</span>
            <span className="count-label">Suspicious Items Found</span>
          </div>
          <div className="summary-meta">
            <span>Last scan: {scanResult.scanned_at}</span>
            <div className="vt-status">
              VirusTotal:{" "}
              {hasVtKey ? (
                <span className="vt-configured">Configured ✓</span>
              ) : (
                <button
                  className="vt-link"
                  onClick={() => setShowKeyPrompt(true)}
                >
                  Set API Key
                </button>
              )}
            </div>
          </div>
          <button
            className="btn btn-primary"
            onClick={runScan}
            disabled={scanning}
          >
            {scanning ? "Scanning..." : "Re-scan"}
          </button>
        </div>
      )}

      {scanning && !scanResult ? (
        <div className="page-loading">Hunting for threats...</div>
      ) : scanResult && scanResult.total_threats === 0 ? (
        <div className="clean-card">
          <div className="clean-icon">✓</div>
          <h3>No Threats Detected</h3>
          <p>
            No unsigned binaries in user directories, suspicious scheduled tasks,
            malicious persistence entries, hosts file tampering, or DNS anomalies
            found.
          </p>
        </div>
      ) : (
        sections.map(
          (section) =>
            section.items.length > 0 && (
              <div key={section.key} className="threat-section">
                <h3 className="section-title">
                  {section.label}{" "}
                  <span className="section-count">{section.items.length}</span>
                </h3>
                <div className="threat-list">
                  {section.items.map((entry) => {
                    const vt = vtResults.get(entry.id);
                    const isScanning = vtScanning.has(entry.id);
                    const vtErr = vtErrors.get(entry.id);

                    return (
                      <div
                        key={entry.id}
                        className="threat-card"
                        style={{
                          borderLeftColor: threatColor(entry.threat_level),
                        }}
                      >
                        <div className="threat-info">
                          <div className="threat-header">
                            <span className="threat-name">{entry.name}</span>
                            <span
                              className="threat-level"
                              style={{ color: threatColor(entry.threat_level) }}
                            >
                              {entry.threat_level}
                            </span>
                          </div>
                          {!isSimple && (
                            <div className="threat-path" title={entry.path}>
                              {entry.path}
                            </div>
                          )}
                          <div className="threat-reason">{entry.reason}</div>
                          {entry.is_signed === false && (
                            <span className="badge-unsigned">UNSIGNED</span>
                          )}
                          {entry.publisher && (
                            <span className="badge-publisher">
                              {entry.publisher}
                            </span>
                          )}

                          {vt && (
                            <div
                              className="vt-result"
                              style={{
                                borderColor: threatColor(vt.threat_level),
                              }}
                            >
                              <div className="vt-header">
                                <strong>VirusTotal:</strong> {vt.verdict}
                              </div>
                              <div className="vt-stats">
                                <span className="vt-stat vt-malicious">
                                  {vt.malicious_count} malicious
                                </span>
                                <span className="vt-stat vt-suspicious">
                                  {vt.suspicious_count} suspicious
                                </span>
                                <span className="vt-stat vt-harmless">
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
                                  View full report →
                                </a>
                              )}
                            </div>
                          )}

                          {vtErr && (
                            <div className="vt-error">VirusTotal: {vtErr}</div>
                          )}
                        </div>

                        {section.scannable && (
                          <button
                            className="btn-vt-scan"
                            onClick={() => scanWithVirusTotal(entry)}
                            disabled={isScanning}
                          >
                            {isScanning ? "Scanning..." : "Scan with VT"}
                          </button>
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>
            ),
        )
      )}
    </div>
  );
}

export default ThreatHunter;
