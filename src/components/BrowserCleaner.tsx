import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./BrowserCleaner.css";

interface CleanableItem {
  id: string;
  name: string;
  description: string;
  path: string;
  size_bytes: number;
  item_type: string;
  warning: string | null;
  category: string;
}

interface BrowserProfile {
  id: string;
  browser: string;
  profile: string;
  is_running: boolean;
  items: CleanableItem[];
  total_size_bytes: number;
}

interface BrowserCleanResult {
  items_moved: number;
  items_failed: number;
  bytes_quarantined: number;
  errors: string[];
  running_browsers_detected: string[];
}

function formatBytes(bytes: number): string {
  if (bytes >= 1073741824) return (bytes / 1073741824).toFixed(2) + " GB";
  if (bytes >= 1048576) return (bytes / 1048576).toFixed(1) + " MB";
  if (bytes >= 1024) return (bytes / 1024).toFixed(0) + " KB";
  return bytes + " B";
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

function categoryColor(cat: string): string {
  switch (cat) {
    case "tracking":
      return "var(--danger)";
    case "storage":
      return "var(--warning)";
    case "cache":
      return "var(--success)";
    case "settings":
      return "var(--accent)";
    default:
      return "var(--text-secondary)";
  }
}

function BrowserCleaner() {
  const [profiles, setProfiles] = useState<BrowserProfile[]>([]);
  const [loading, setLoading] = useState(false);
  const [cleaning, setCleaning] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [result, setResult] = useState<BrowserCleanResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  const runScan = async () => {
    setLoading(true);
    setError(null);
    setResult(null);
    try {
      const data = await invoke<BrowserProfile[]>("scan_browser_data");
      setProfiles(data);
      // Pre-select safe items (cache only) by default
      const safe = new Set<string>();
      for (const p of data) {
        for (const item of p.items) {
          if (item.category === "cache") safe.add(item.id);
        }
      }
      setSelected(safe);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const handleClean = async () => {
    if (selected.size === 0) return;
    setCleaning(true);
    setError(null);
    try {
      const paths: string[] = [];
      for (const p of profiles) {
        for (const item of p.items) {
          if (selected.has(item.id)) {
            paths.push(item.path);
          }
        }
      }
      const r = await invoke<BrowserCleanResult>("clean_browser_items", {
        paths,
      });
      setResult(r);
      setSelected(new Set());
      await runScan();
    } catch (err) {
      setError(String(err));
    } finally {
      setCleaning(false);
    }
  };

  const toggleItem = (id: string) => {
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

  const toggleAllInProfile = (profile: BrowserProfile) => {
    setSelected((prev) => {
      const next = new Set(prev);
      const allSelected = profile.items.every((i) => next.has(i.id));
      if (allSelected) {
        profile.items.forEach((i) => next.delete(i.id));
      } else {
        profile.items.forEach((i) => next.add(i.id));
      }
      return next;
    });
  };

  const toggleOnlyCacheInProfile = (profile: BrowserProfile) => {
    setSelected((prev) => {
      const next = new Set(prev);
      profile.items.forEach((i) => {
        if (i.category === "cache") {
          next.add(i.id);
        } else {
          next.delete(i.id);
        }
      });
      return next;
    });
  };

  // No auto-scan on mount — walks profile dirs and enumerates
  // processes. User clicks "Scan Browser Data" when they want to.

  const totalSelectedSize = profiles.reduce(
    (sum, p) =>
      sum +
      p.items
        .filter((i) => selected.has(i.id))
        .reduce((s, i) => s + i.size_bytes, 0),
    0,
  );

  const selectedCount = selected.size;
  const anyBrowserRunning = profiles.some((p) => p.is_running);

  return (
    <div className="browser-cleaner">
      <h2 className="page-title">Browser Data Cleaner</h2>

      {/* Intro + safety banner */}
      <div className="bc-intro">
        <p>
          Clears browsing history, cookies, cache, and tracking data from
          Chrome, Edge, Brave, and Firefox. <strong>Safe cache items are
          pre-selected.</strong> Anything destructive is behind a warning.
        </p>
      </div>

      <div className="safety-banner">
        <span className="safety-icon">🛡</span>
        <div className="safety-text">
          <strong>Everything goes to Quarantine for 30 days.</strong> If you
          accidentally clean something you needed, restore it from the
          Quarantine page. Browsers recreate clean databases on next launch.
        </div>
      </div>

      {/* Running browser warning */}
      {anyBrowserRunning && (
        <div className="running-warning">
          <strong>⚠ Close your browsers before cleaning.</strong>{" "}
          {profiles
            .filter((p) => p.is_running)
            .map((p) => p.browser)
            .join(", ")}{" "}
          {profiles.filter((p) => p.is_running).length === 1 ? "is" : "are"}{" "}
          currently running. Files can't be moved while the browser has them
          open. Save any work, close the browser completely, then re-scan.
        </div>
      )}

      {/* Result banner */}
      {result && (
        <div
          className={`result-banner ${result.items_failed > 0 ? "warning" : "success"}`}
        >
          <strong>
            {result.items_moved} items moved to quarantine (
            {formatBytes(result.bytes_quarantined)}).
          </strong>{" "}
          {result.items_failed > 0 && (
            <>
              {result.items_failed} failed (usually because the browser was
              still running).
            </>
          )}
        </div>
      )}

      {error && <div className="bc-error">{error}</div>}

      {/* Action bar */}
      <div className="bc-action-bar">
        <button className="btn btn-primary" onClick={runScan} disabled={loading}>
          {loading ? "Scanning..." : "Re-scan"}
        </button>
        <div className="bc-selection-info">
          {selectedCount > 0 && (
            <>
              <strong>{selectedCount}</strong> items selected ·{" "}
              <strong>{formatBytes(totalSelectedSize)}</strong>
            </>
          )}
        </div>
        <button
          className="btn btn-danger"
          onClick={handleClean}
          disabled={cleaning || selectedCount === 0}
        >
          {cleaning ? "Cleaning..." : "Move Selected to Quarantine"}
        </button>
      </div>

      {/* Profile list */}
      {loading && profiles.length === 0 ? (
        <div className="page-loading">Scanning browser profiles...</div>
      ) : profiles.length === 0 ? (
        <div className="empty-state">
          No supported browsers found. Install Chrome, Edge, Brave, or Firefox
          and re-scan.
        </div>
      ) : (
        <div className="bc-profiles">
          {profiles.map((profile) => {
            const allChecked = profile.items.every((i) => selected.has(i.id));
            return (
              <div
                key={profile.id}
                className={`bc-profile ${profile.is_running ? "running" : ""}`}
              >
                <div className="bc-profile-header">
                  <div className="bc-profile-title">
                    <span className="bc-profile-icon">
                      {browserIcon(profile.browser)}
                    </span>
                    <div>
                      <div className="bc-profile-name">
                        {profile.browser} — {profile.profile}
                      </div>
                      <div className="bc-profile-size">
                        {profile.items.length} items ·{" "}
                        {formatBytes(profile.total_size_bytes)}
                        {profile.is_running && (
                          <span className="running-badge">RUNNING</span>
                        )}
                      </div>
                    </div>
                  </div>
                  <div className="bc-profile-quick">
                    <button
                      className="quick-btn"
                      onClick={() => toggleOnlyCacheInProfile(profile)}
                    >
                      Select cache only
                    </button>
                    <button
                      className="quick-btn"
                      onClick={() => toggleAllInProfile(profile)}
                    >
                      {allChecked ? "Deselect all" : "Select all"}
                    </button>
                  </div>
                </div>

                <div className="bc-items">
                  {profile.items.map((item) => {
                    const isSelected = selected.has(item.id);
                    return (
                      <label
                        key={item.id}
                        className={`bc-item ${isSelected ? "selected" : ""}`}
                      >
                        <input
                          type="checkbox"
                          checked={isSelected}
                          onChange={() => toggleItem(item.id)}
                        />
                        <div className="bc-item-info">
                          <div className="bc-item-header">
                            <span className="bc-item-name">{item.name}</span>
                            <span
                              className="bc-item-category"
                              style={{
                                color: categoryColor(item.category),
                                borderColor: categoryColor(item.category),
                              }}
                            >
                              {item.category}
                            </span>
                            <span className="bc-item-size">
                              {formatBytes(item.size_bytes)}
                            </span>
                          </div>
                          <div className="bc-item-desc">{item.description}</div>
                          {item.warning && (
                            <div className="bc-item-warning">
                              ⚠ {item.warning}
                            </div>
                          )}
                        </div>
                      </label>
                    );
                  })}
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

export default BrowserCleaner;
