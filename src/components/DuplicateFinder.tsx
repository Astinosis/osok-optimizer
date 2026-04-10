import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./DuplicateFinder.css";

interface DuplicateFile {
  path: string;
  name: string;
  parent_dir: string;
  modified: string;
}

interface DuplicateGroup {
  id: string;
  size_bytes: number;
  file_count: number;
  wasted_bytes: number;
  sha256: string;
  files: DuplicateFile[];
}

interface DuplicateScanResult {
  scanned_at: string;
  root_path: string;
  files_scanned: number;
  files_hashed: number;
  total_groups: number;
  total_duplicate_files: number;
  total_wasted_bytes: number;
  groups: DuplicateGroup[];
}

interface DuplicateCleanResult {
  files_quarantined: number;
  files_failed: number;
  bytes_freed: number;
  errors: string[];
}

function formatBytes(bytes: number): string {
  if (bytes >= 1073741824) return (bytes / 1073741824).toFixed(2) + " GB";
  if (bytes >= 1048576) return (bytes / 1048576).toFixed(1) + " MB";
  if (bytes >= 1024) return (bytes / 1024).toFixed(0) + " KB";
  return bytes + " B";
}

function defaultScanRoot(): string {
  if (navigator.userAgent.includes("Windows")) {
    return "C:\\Users";
  }
  return "/home";
}

function DuplicateFinder() {
  const [result, setResult] = useState<DuplicateScanResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [scanRoot, setScanRoot] = useState(defaultScanRoot());
  const [minSizeKb, setMinSizeKb] = useState(1024); // 1 MB default
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [cleaning, setCleaning] = useState(false);
  const [cleanResult, setCleanResult] = useState<DuplicateCleanResult | null>(
    null,
  );
  const [error, setError] = useState<string | null>(null);

  const runScan = async () => {
    if (!scanRoot.trim()) return;
    setLoading(true);
    setError(null);
    setCleanResult(null);
    try {
      const r = await invoke<DuplicateScanResult>("scan_duplicates", {
        root: scanRoot,
        minSizeKb,
      });
      setResult(r);
      setSelected(new Set());
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const handleClean = async () => {
    if (selected.size === 0) return;
    if (
      !confirm(
        `Move ${selected.size} duplicate files to quarantine?\n\nThey'll live in quarantine for 30 days and can be restored at any time from the Quarantine page.`,
      )
    ) {
      return;
    }
    setCleaning(true);
    setError(null);
    try {
      const paths = Array.from(selected);
      const r = await invoke<DuplicateCleanResult>("quarantine_duplicates", {
        paths,
      });
      setCleanResult(r);
      await runScan();
    } catch (err) {
      setError(String(err));
    } finally {
      setCleaning(false);
    }
  };

  const toggleFile = (path: string) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(path)) {
        next.delete(path);
      } else {
        next.add(path);
      }
      return next;
    });
  };

  const toggleGroup = (id: string) => {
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

  // "Smart select" — keep the newest file in each group, mark the rest for removal
  const smartSelectNewest = () => {
    if (!result) return;
    const next = new Set<string>();
    for (const group of result.groups) {
      const sorted = [...group.files].sort((a, b) =>
        b.modified.localeCompare(a.modified),
      );
      // Keep sorted[0] (newest), mark all others
      for (let i = 1; i < sorted.length; i++) {
        next.add(sorted[i].path);
      }
    }
    setSelected(next);
  };

  const clearSelection = () => setSelected(new Set());

  useEffect(() => {
    // Don't auto-scan — requires path input
  }, []);

  const totalSelectedSize = result
    ? result.groups
        .flatMap((g) =>
          g.files.filter((f) => selected.has(f.path)).map(() => g.size_bytes),
        )
        .reduce((a, b) => a + b, 0)
    : 0;

  return (
    <div className="duplicate-finder">
      <h2 className="page-title">Duplicate Finder</h2>

      {/* Intro */}
      <div className="df-intro">
        <p>
          Finds byte-identical files so you can reclaim disk space. We hash
          files to verify they're truly identical — not just same name or
          same size. Every removal goes through <strong>Quarantine</strong>,
          so you can restore anything for 30 days.
        </p>
        <p className="df-warning">
          <strong>Be careful with duplicates.</strong> Sometimes having two
          copies is intentional (backups, synced folders, different projects
          referencing the same asset). Always glance at the paths before
          removing — the "Smart Select" button below keeps the newest copy
          of each duplicate and flags the older ones.
        </p>
      </div>

      {/* Scan options */}
      <div className="df-options">
        <div className="df-option-group">
          <label>Scan Directory</label>
          <input
            type="text"
            className="search-input"
            placeholder={defaultScanRoot()}
            value={scanRoot}
            onChange={(e) => setScanRoot(e.target.value)}
          />
        </div>
        <div className="df-option-group df-size-group">
          <label>Min Size</label>
          <select
            value={minSizeKb}
            onChange={(e) => setMinSizeKb(Number(e.target.value))}
            className="filter-select"
          >
            <option value={100}>100 KB</option>
            <option value={1024}>1 MB</option>
            <option value={10240}>10 MB</option>
            <option value={51200}>50 MB</option>
            <option value={102400}>100 MB</option>
          </select>
        </div>
        <button
          className="btn btn-primary"
          onClick={runScan}
          disabled={loading}
        >
          {loading ? "Scanning..." : "Find Duplicates"}
        </button>
      </div>

      {/* Result banner */}
      {cleanResult && (
        <div
          className={`df-result ${cleanResult.files_failed > 0 ? "warning" : "success"}`}
        >
          <strong>{cleanResult.files_quarantined}</strong> duplicate files
          moved to quarantine ·{" "}
          <strong>{formatBytes(cleanResult.bytes_freed)}</strong> reclaimed.
          {cleanResult.files_failed > 0 && (
            <> {cleanResult.files_failed} failed.</>
          )}
        </div>
      )}

      {error && <div className="df-error">{error}</div>}

      {/* Summary stats */}
      {result && (
        <div className="df-summary">
          <div className="df-stat">
            <span className="df-big">{result.files_scanned}</span>
            <span className="df-lbl">Files Scanned</span>
          </div>
          <div className="df-stat">
            <span className="df-big">{result.total_groups}</span>
            <span className="df-lbl">Duplicate Groups</span>
          </div>
          <div className="df-stat">
            <span className="df-big">{result.total_duplicate_files}</span>
            <span className="df-lbl">Duplicate Files</span>
          </div>
          <div className="df-stat highlight">
            <span className="df-big">
              {formatBytes(result.total_wasted_bytes)}
            </span>
            <span className="df-lbl">Reclaimable</span>
          </div>
        </div>
      )}

      {/* Action bar */}
      {result && result.groups.length > 0 && (
        <div className="df-action-bar">
          <button className="quick-btn" onClick={smartSelectNewest}>
            Smart Select (keep newest)
          </button>
          <button className="quick-btn" onClick={clearSelection}>
            Clear Selection
          </button>
          <div className="df-selected-info">
            {selected.size > 0 && (
              <>
                <strong>{selected.size}</strong> files selected ·{" "}
                <strong>{formatBytes(totalSelectedSize)}</strong>
              </>
            )}
          </div>
          <button
            className="btn btn-danger"
            onClick={handleClean}
            disabled={cleaning || selected.size === 0}
          >
            {cleaning ? "Quarantining..." : "Move to Quarantine"}
          </button>
        </div>
      )}

      {/* Groups list */}
      {loading && !result ? (
        <div className="page-loading">
          Walking directory tree and hashing files...
        </div>
      ) : result && result.groups.length === 0 ? (
        <div className="empty-state">
          <div className="empty-icon">✓</div>
          <h3>No duplicates found</h3>
          <p>
            {result.files_scanned} files scanned in {result.root_path}. No
            byte-identical duplicates found at or above{" "}
            {formatBytes(minSizeKb * 1024)}.
          </p>
        </div>
      ) : result ? (
        <div className="df-groups">
          {result.groups.map((group) => {
            const isExpanded = expanded.has(group.id);
            const selectedInGroup = group.files.filter((f) =>
              selected.has(f.path),
            ).length;
            return (
              <div key={group.id} className="df-group">
                <div
                  className="df-group-header"
                  onClick={() => toggleGroup(group.id)}
                >
                  <div className="df-group-info">
                    <div className="df-group-title">
                      <span className="df-group-size">
                        {formatBytes(group.size_bytes)}
                      </span>
                      <span className="df-group-count">
                        × {group.file_count} copies
                      </span>
                      <span className="df-group-waste">
                        {formatBytes(group.wasted_bytes)} reclaimable
                      </span>
                    </div>
                    <div className="df-group-sample">
                      {group.files[0].name}
                    </div>
                  </div>
                  <div className="df-group-toggle">
                    {selectedInGroup > 0 && (
                      <span className="df-group-selected">
                        {selectedInGroup}/{group.file_count}
                      </span>
                    )}
                    <span className="df-group-arrow">
                      {isExpanded ? "▲" : "▼"}
                    </span>
                  </div>
                </div>

                {isExpanded && (
                  <div className="df-files">
                    {group.files.map((file) => {
                      const isSelected = selected.has(file.path);
                      return (
                        <label
                          key={file.path}
                          className={`df-file ${isSelected ? "selected" : ""}`}
                        >
                          <input
                            type="checkbox"
                            checked={isSelected}
                            onChange={() => toggleFile(file.path)}
                          />
                          <div className="df-file-info">
                            <div className="df-file-name">{file.name}</div>
                            <div className="df-file-path" title={file.path}>
                              {file.path}
                            </div>
                            <div className="df-file-meta">
                              Modified: {file.modified}
                            </div>
                          </div>
                        </label>
                      );
                    })}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      ) : (
        <div className="empty-state">
          <p>
            Pick a directory above and click <strong>Find Duplicates</strong>.
            Larger directories take longer — we hash every candidate file to
            be sure.
          </p>
        </div>
      )}
    </div>
  );
}

export default DuplicateFinder;
