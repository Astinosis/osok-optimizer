import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./RegistryCleaner.css";

interface DeadUninstallEntry {
  id: string;
  display_name: string;
  publisher: string | null;
  version: string | null;
  hive: string;
  key_name: string;
  full_key_path: string;
  uninstall_string: string | null;
  install_location: string | null;
  display_icon: string | null;
  missing_target: string;
  reason: string;
  safe_to_remove: boolean;
}

interface RegistryScanSummary {
  scanned_at: string;
  entries: DeadUninstallEntry[];
  total_count: number;
  hklm_count: number;
  hklm_wow_count: number;
  hkcu_count: number;
}

interface RegistryBackup {
  id: string;
  display_name: string;
  hive: string;
  key_name: string;
  backup_file: string;
  backed_up_at: string;
}

interface RegistryCleanResult {
  entries_removed: number;
  entries_failed: number;
  bytes_backed_up: number;
  backup_directory: string;
  backups: RegistryBackup[];
  errors: string[];
}

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024) return (bytes / (1024 * 1024)).toFixed(1) + " MB";
  if (bytes >= 1024) return (bytes / 1024).toFixed(0) + " KB";
  return bytes + " B";
}

function RegistryCleaner() {
  const [summary, setSummary] = useState<RegistryScanSummary | null>(null);
  const [backups, setBackups] = useState<RegistryBackup[]>([]);
  const [loading, setLoading] = useState(false);
  const [cleaning, setCleaning] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [cleanResult, setCleanResult] = useState<RegistryCleanResult | null>(
    null,
  );
  const [error, setError] = useState<string | null>(null);
  const [showBackups, setShowBackups] = useState(false);

  const runScan = async () => {
    setLoading(true);
    setError(null);
    setCleanResult(null);
    try {
      const data = await invoke<RegistryScanSummary>(
        "scan_dead_uninstall_entries",
      );
      setSummary(data);
      setSelected(new Set());
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const loadBackups = async () => {
    try {
      const list = await invoke<RegistryBackup[]>("list_registry_backups");
      setBackups(list);
    } catch (err) {
      console.error("Load backups failed:", err);
    }
  };

  const handleClean = async () => {
    if (selected.size === 0) return;
    if (
      !confirm(
        `Remove ${selected.size} dead registry entries? Every one will be exported to a .reg file first. You can restore any of them by double-clicking the .reg file in the backups folder.`,
      )
    ) {
      return;
    }
    setCleaning(true);
    setError(null);
    try {
      const r = await invoke<RegistryCleanResult>(
        "clean_dead_uninstall_entries",
        { ids: Array.from(selected) },
      );
      setCleanResult(r);
      await runScan();
      await loadBackups();
    } catch (err) {
      setError(String(err));
    } finally {
      setCleaning(false);
    }
  };

  const toggleEntry = (id: string) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  };

  const toggleAll = () => {
    if (!summary) return;
    if (selected.size === summary.entries.length) {
      setSelected(new Set());
    } else {
      setSelected(new Set(summary.entries.map((e) => e.id)));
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

  useEffect(() => {
    runScan();
    loadBackups();
  }, []);

  return (
    <div className="registry-cleaner">
      <h2 className="page-title">Registry Cleaner</h2>

      {/* Intro / honesty banner */}
      <div className="rc-intro">
        <p>
          <strong>Intentionally narrow scope.</strong> Most "registry
          cleaners" are scams that find "thousands of errors" in places
          they shouldn't touch. This tool only detects{" "}
          <strong>one very specific thing</strong>: programs listed in
          Windows Add/Remove Programs whose uninstaller executable no
          longer exists. These are real, broken entries that can't be
          uninstalled normally — removing them just cleans up the list.
        </p>
        <p className="rc-intro-safety">
          Every deletion is preceded by an automatic <code>.reg</code>{" "}
          backup saved to{" "}
          <code>%APPDATA%\osok-sentinel\registry-backups\</code>. If you
          regret any deletion, just double-click the <code>.reg</code> file
          and Windows will restore the key.
        </p>
      </div>

      {/* Stats */}
      {summary && (
        <div className="rc-stats">
          <div className="rc-stat total">
            <span className="rc-big">{summary.total_count}</span>
            <span className="rc-lbl">Dead Entries</span>
          </div>
          <div className="rc-stat">
            <span className="rc-big">{summary.hklm_count}</span>
            <span className="rc-lbl">HKLM (System)</span>
          </div>
          <div className="rc-stat">
            <span className="rc-big">{summary.hklm_wow_count}</span>
            <span className="rc-lbl">HKLM 32-bit</span>
          </div>
          <div className="rc-stat">
            <span className="rc-big">{summary.hkcu_count}</span>
            <span className="rc-lbl">HKCU (User)</span>
          </div>
        </div>
      )}

      {/* Result banner */}
      {cleanResult && (
        <div
          className={`rc-result ${cleanResult.entries_failed > 0 ? "warning" : "success"}`}
        >
          <strong>{cleanResult.entries_removed}</strong> entries removed,
          backed up to <code>{cleanResult.backup_directory}</code>.
          {cleanResult.entries_failed > 0 && (
            <span> {cleanResult.entries_failed} failed.</span>
          )}
        </div>
      )}

      {error && <div className="rc-error">{error}</div>}

      {/* Action bar */}
      <div className="rc-action-bar">
        <button className="btn btn-primary" onClick={runScan} disabled={loading}>
          {loading ? "Scanning..." : "Re-scan"}
        </button>
        {summary && summary.entries.length > 0 && (
          <button className="quick-btn" onClick={toggleAll}>
            {selected.size === summary.entries.length
              ? "Deselect all"
              : "Select all"}
          </button>
        )}
        <button
          className="quick-btn"
          onClick={() => setShowBackups(!showBackups)}
        >
          {showBackups ? "Hide" : "Show"} Backups ({backups.length})
        </button>
        <div className="rc-selected-count">
          {selected.size > 0 && (
            <>
              <strong>{selected.size}</strong> selected
            </>
          )}
        </div>
        <button
          className="btn btn-danger"
          onClick={handleClean}
          disabled={cleaning || selected.size === 0}
        >
          {cleaning ? "Backing up & removing..." : "Back Up & Remove Selected"}
        </button>
      </div>

      {/* Backups panel */}
      {showBackups && (
        <div className="rc-backups">
          <h3>Registry Backups</h3>
          {backups.length === 0 ? (
            <p className="rc-backups-empty">
              No backups yet. Any keys you clean will be exported here first.
            </p>
          ) : (
            <div className="rc-backup-list">
              {backups.map((b) => (
                <div key={b.id + b.backed_up_at} className="rc-backup-item">
                  <div className="rc-backup-name">{b.display_name}</div>
                  <div className="rc-backup-meta">
                    {b.hive} · {new Date(b.backed_up_at).toLocaleString()}
                  </div>
                  <div className="rc-backup-path" title={b.backup_file}>
                    {b.backup_file}
                  </div>
                  <div className="rc-backup-hint">
                    Double-click the .reg file above to restore this entry.
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* Entry list */}
      {loading && !summary ? (
        <div className="page-loading">Scanning registry for dead entries...</div>
      ) : summary && summary.entries.length === 0 ? (
        <div className="empty-state">
          <div className="empty-icon">✓</div>
          <h3>No dead uninstall entries found</h3>
          <p>
            Every program listed in Windows Add/Remove Programs has a valid
            uninstaller. Nothing to clean up.
          </p>
        </div>
      ) : summary ? (
        <div className="rc-list">
          {summary.entries.map((entry) => {
            const isExpanded = expanded.has(entry.id);
            const isSelected = selected.has(entry.id);
            return (
              <div
                key={entry.id}
                className={`rc-card ${isSelected ? "selected" : ""}`}
              >
                <div className="rc-card-main">
                  <input
                    type="checkbox"
                    checked={isSelected}
                    onChange={() => toggleEntry(entry.id)}
                    className="rc-check"
                  />
                  <div
                    className="rc-info"
                    onClick={() => toggleExpanded(entry.id)}
                  >
                    <div className="rc-header">
                      <span className="rc-name">{entry.display_name}</span>
                      {entry.version && (
                        <span className="rc-version">v{entry.version}</span>
                      )}
                      <span className="rc-hive">{entry.hive}</span>
                    </div>
                    {entry.publisher && (
                      <div className="rc-publisher">{entry.publisher}</div>
                    )}
                    <div className="rc-reason">{entry.reason}</div>
                    <div className="rc-expand-hint">
                      {isExpanded ? "▲ Hide details" : "▼ Show details"}
                    </div>
                  </div>
                </div>

                {isExpanded && (
                  <div className="rc-details">
                    <div className="rc-detail-row">
                      <span className="rc-detail-label">Registry key:</span>
                      <span className="rc-detail-value mono">
                        {entry.full_key_path}
                      </span>
                    </div>
                    {entry.uninstall_string && (
                      <div className="rc-detail-row">
                        <span className="rc-detail-label">UninstallString:</span>
                        <span className="rc-detail-value mono">
                          {entry.uninstall_string}
                        </span>
                      </div>
                    )}
                    {entry.install_location && (
                      <div className="rc-detail-row">
                        <span className="rc-detail-label">InstallLocation:</span>
                        <span className="rc-detail-value mono">
                          {entry.install_location}
                        </span>
                      </div>
                    )}
                    <div className="rc-detail-row">
                      <span className="rc-detail-label">Missing target:</span>
                      <span className="rc-detail-value mono rc-missing">
                        {entry.missing_target}
                      </span>
                    </div>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      ) : null}
    </div>
  );
}

export default RegistryCleaner;
