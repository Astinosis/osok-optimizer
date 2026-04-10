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
  files_deleted: number;
  bytes_freed: number;
  errors: string[];
}

interface CleanSummary {
  results: CleanResult[];
  total_files_deleted: number;
  total_bytes_freed: number;
  total_errors: number;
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
        logPaths: selected.logs
          ? scanResult.log_files.map((f) => f.path)
          : [],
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
            {cleaning ? "Cleaning..." : "Clean Selected"}
          </button>
        )}
      </div>

      {cleanSummary && (
        <div className="clean-summary">
          <h3>Clean Complete</h3>
          <p>
            Deleted <strong>{cleanSummary.total_files_deleted}</strong> files,
            freed <strong>{formatBytes(cleanSummary.total_bytes_freed)}</strong>
          </p>
          {cleanSummary.total_errors > 0 && (
            <p className="error-count">
              {cleanSummary.total_errors} files could not be deleted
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
