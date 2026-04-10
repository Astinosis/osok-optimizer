import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./SystemCleaner.css";

interface JunkFile {
  path: string;
  size_bytes: number;
  category: string;
}

interface JunkScanResult {
  temp_files: JunkFile[];
  browser_cache: JunkFile[];
  log_files: JunkFile[];
  crash_dumps: JunkFile[];
  thumbnails: JunkFile[];
  total_size_bytes: number;
}

interface CleanResult {
  category: string;
  files_quarantined: number;
  bytes_quarantined: number;
  errors: string[];
  skipped_protected: number;
}

interface CleanSummary {
  results: CleanResult[];
  total_files_quarantined: number;
  total_bytes_quarantined: number;
  total_errors: number;
  total_skipped: number;
  quarantine_location: string;
}

function formatBytes(bytes: number): string {
  if (bytes >= 1073741824) return (bytes / 1073741824).toFixed(2) + " GB";
  if (bytes >= 1048576) return (bytes / 1048576).toFixed(2) + " MB";
  if (bytes >= 1024) return (bytes / 1024).toFixed(2) + " KB";
  return bytes + " B";
}

function SystemCleaner() {
  const [scanResult, setScanResult] = useState<JunkScanResult | null>(null);
  const [scanning, setScanning] = useState(false);
  const [cleaning, setCleaning] = useState(false);
  const [cleanSummary, setCleanSummary] = useState<CleanSummary | null>(null);
  const [selected, setSelected] = useState({
    temp: true,
    browser_cache: true,
    logs: true,
    crash_dumps: true,
    thumbnails: true,
  });

  const handleScan = async () => {
    setScanning(true);
    setCleanSummary(null);
    try {
      const result = await invoke<JunkScanResult>("scan_junk_files");
      setScanResult(result);
    } catch (err) {
      console.error("Scan failed:", err);
    } finally {
      setScanning(false);
    }
  };

  const handleClean = async () => {
    if (!scanResult) return;
    setCleaning(true);
    try {
      const summary = await invoke<CleanSummary>("clean_files", {
        tempPaths: selected.temp
          ? scanResult.temp_files.map((f) => f.path)
          : [],
        cachePaths: selected.browser_cache
          ? scanResult.browser_cache.map((f) => f.path)
          : [],
        logPaths: selected.logs ? scanResult.log_files.map((f) => f.path) : [],
        crashPaths: selected.crash_dumps
          ? scanResult.crash_dumps.map((f) => f.path)
          : [],
        thumbPaths: selected.thumbnails
          ? scanResult.thumbnails.map((f) => f.path)
          : [],
      });
      setCleanSummary(summary);
      setScanResult(null);
    } catch (err) {
      console.error("Clean failed:", err);
    } finally {
      setCleaning(false);
    }
  };

  const categories = scanResult
    ? [
        {
          key: "temp" as const,
          label: "Temporary Files",
          files: scanResult.temp_files,
        },
        {
          key: "browser_cache" as const,
          label: "Browser Cache",
          files: scanResult.browser_cache,
        },
        {
          key: "logs" as const,
          label: "System Logs",
          files: scanResult.log_files,
        },
        {
          key: "crash_dumps" as const,
          label: "Crash Dumps",
          files: scanResult.crash_dumps,
        },
        {
          key: "thumbnails" as const,
          label: "Thumbnails",
          files: scanResult.thumbnails,
        },
      ]
    : [];

  return (
    <div className="cleaner">
      <h2 className="page-title">System Cleaner</h2>

      {/* Safety banner — make it impossible to miss */}
      <div className="safety-banner">
        <span className="safety-icon">🛡</span>
        <div className="safety-text">
          <strong>Safe cleaning with 30-day undo.</strong> Files aren't deleted
          — they're moved to <strong>Quarantine</strong> and kept for 30 days
          so you can restore anything. Head to the Quarantine page to review,
          restore, or permanently delete.
        </div>
      </div>

      <div className="cleaner-actions">
        <button
          className="btn btn-primary"
          onClick={handleScan}
          disabled={scanning}
        >
          {scanning ? "Scanning..." : "Scan for Junk Files"}
        </button>
        {scanResult && (
          <button
            className="btn btn-danger"
            onClick={handleClean}
            disabled={cleaning}
          >
            {cleaning ? "Moving to Quarantine..." : "Move Selected to Quarantine"}
          </button>
        )}
      </div>

      {cleanSummary && (
        <div className="clean-summary">
          <h3>Moved to Quarantine</h3>
          <p>
            <strong>{cleanSummary.total_files_quarantined}</strong> files (
            <strong>
              {formatBytes(cleanSummary.total_bytes_quarantined)}
            </strong>
            ) moved to quarantine. You can restore anything from the{" "}
            <strong>Quarantine</strong> page for the next 30 days.
          </p>
          {cleanSummary.total_skipped > 0 && (
            <p className="skipped-count">
              {cleanSummary.total_skipped} protected system files skipped
              (guardrail).
            </p>
          )}
          {cleanSummary.total_errors > 0 && (
            <p className="error-count">
              {cleanSummary.total_errors} files could not be moved (likely
              locked by another process).
            </p>
          )}
        </div>
      )}

      {scanResult && (
        <div className="scan-results">
          <div className="total-size">
            Total junk found:{" "}
            <strong>{formatBytes(scanResult.total_size_bytes)}</strong>
          </div>

          <div className="category-list">
            {categories.map((cat) => {
              const size = cat.files.reduce((s, f) => s + f.size_bytes, 0);
              return (
                <div key={cat.key} className="category-card">
                  <label className="category-header">
                    <input
                      type="checkbox"
                      checked={selected[cat.key]}
                      onChange={(e) =>
                        setSelected((s) => ({
                          ...s,
                          [cat.key]: e.target.checked,
                        }))
                      }
                    />
                    <span className="category-name">{cat.label}</span>
                    <span className="category-stats">
                      {cat.files.length} files &middot; {formatBytes(size)}
                    </span>
                  </label>
                </div>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}

export default SystemCleaner;
