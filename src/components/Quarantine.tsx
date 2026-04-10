import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./Quarantine.css";

interface QuarantineEntry {
  id: string;
  original_path: string;
  quarantine_path: string;
  original_name: string;
  size_bytes: number;
  category: string;
  quarantined_at: string;
  expires_at: string;
}

interface QuarantineStats {
  total_entries: number;
  total_bytes: number;
  oldest_quarantined_at: string | null;
  next_auto_purge_at: string | null;
  categories: [string, number][];
  by_date: [string, number][];
}

interface RestoreResult {
  id: string;
  original_path: string;
  success: boolean;
  message: string;
}

interface PurgeResult {
  total_purged: number;
  bytes_freed: number;
  errors: string[];
}

type Filter = "all" | "temp" | "browser_cache" | "logs" | "crash_dumps" | "thumbnails";

function formatBytes(bytes: number): string {
  if (bytes >= 1073741824) return (bytes / 1073741824).toFixed(2) + " GB";
  if (bytes >= 1048576) return (bytes / 1048576).toFixed(2) + " MB";
  if (bytes >= 1024) return (bytes / 1024).toFixed(2) + " KB";
  return bytes + " B";
}

function formatRelativeDate(iso: string | null): string {
  if (!iso) return "—";
  try {
    const d = new Date(iso);
    return d.toLocaleString();
  } catch {
    return iso;
  }
}

function daysUntilPurge(expires: string): number {
  try {
    const expiry = new Date(expires).getTime();
    const now = Date.now();
    const days = Math.ceil((expiry - now) / (1000 * 60 * 60 * 24));
    return days;
  } catch {
    return 0;
  }
}

function categoryLabel(cat: string): string {
  switch (cat) {
    case "temp":
      return "Temp Files";
    case "browser_cache":
      return "Browser Cache";
    case "logs":
      return "System Logs";
    case "crash_dumps":
      return "Crash Dumps";
    case "thumbnails":
      return "Thumbnails";
    default:
      return cat;
  }
}

function Quarantine() {
  const [entries, setEntries] = useState<QuarantineEntry[]>([]);
  const [stats, setStats] = useState<QuarantineStats | null>(null);
  const [loading, setLoading] = useState(true);
  const [filter, setFilter] = useState<Filter>("all");
  const [search, setSearch] = useState("");
  const [working, setWorking] = useState<Set<string>>(new Set());
  const [lastAction, setLastAction] = useState<{
    kind: "restore" | "purge" | "purgeAll" | "purgeExpired";
    message: string;
    success: boolean;
  } | null>(null);
  const [confirmPurgeAll, setConfirmPurgeAll] = useState(false);

  const refresh = async () => {
    setLoading(true);
    try {
      const [list, s] = await Promise.all([
        invoke<QuarantineEntry[]>("list_quarantine"),
        invoke<QuarantineStats>("get_quarantine_stats"),
      ]);
      setEntries(list);
      setStats(s);
    } catch (err) {
      console.error("Failed to load quarantine:", err);
    } finally {
      setLoading(false);
    }
  };

  const handleRestore = async (entry: QuarantineEntry) => {
    setWorking((s) => new Set(s).add(entry.id));
    setLastAction(null);
    try {
      const r = await invoke<RestoreResult>("restore_quarantine_entry", {
        id: entry.id,
      });
      setLastAction({
        kind: "restore",
        success: r.success,
        message: r.success
          ? `Restored "${entry.original_name}" to its original location`
          : r.message,
      });
      if (r.success) {
        await refresh();
      }
    } catch (err) {
      setLastAction({
        kind: "restore",
        success: false,
        message: String(err),
      });
    } finally {
      setWorking((s) => {
        const next = new Set(s);
        next.delete(entry.id);
        return next;
      });
    }
  };

  const handlePurge = async (entry: QuarantineEntry) => {
    if (
      !confirm(
        `Permanently delete "${entry.original_name}"?\n\nThis cannot be undone.`,
      )
    ) {
      return;
    }
    setWorking((s) => new Set(s).add(entry.id));
    setLastAction(null);
    try {
      await invoke("purge_quarantine_entry", { id: entry.id });
      setLastAction({
        kind: "purge",
        success: true,
        message: `Permanently deleted "${entry.original_name}"`,
      });
      await refresh();
    } catch (err) {
      setLastAction({
        kind: "purge",
        success: false,
        message: String(err),
      });
    } finally {
      setWorking((s) => {
        const next = new Set(s);
        next.delete(entry.id);
        return next;
      });
    }
  };

  const handlePurgeAll = async () => {
    try {
      const r = await invoke<PurgeResult>("purge_all_quarantine");
      setLastAction({
        kind: "purgeAll",
        success: r.errors.length === 0,
        message: `Permanently deleted ${r.total_purged} files (${formatBytes(r.bytes_freed)} freed)${r.errors.length > 0 ? `. ${r.errors.length} errors.` : ""}`,
      });
      setConfirmPurgeAll(false);
      await refresh();
    } catch (err) {
      setLastAction({
        kind: "purgeAll",
        success: false,
        message: String(err),
      });
    }
  };

  const handlePurgeExpired = async () => {
    try {
      const r = await invoke<PurgeResult>("purge_expired_quarantine");
      setLastAction({
        kind: "purgeExpired",
        success: true,
        message: `Auto-purged ${r.total_purged} expired files (${formatBytes(r.bytes_freed)} freed)`,
      });
      await refresh();
    } catch (err) {
      setLastAction({
        kind: "purgeExpired",
        success: false,
        message: String(err),
      });
    }
  };

  useEffect(() => {
    refresh();
  }, []);

  const filtered = entries.filter((e) => {
    if (search) {
      const q = search.toLowerCase();
      if (
        !e.original_name.toLowerCase().includes(q) &&
        !e.original_path.toLowerCase().includes(q) &&
        !e.category.toLowerCase().includes(q)
      ) {
        return false;
      }
    }
    if (filter !== "all" && e.category !== filter) {
      return false;
    }
    return true;
  });

  return (
    <div className="quarantine">
      <h2 className="page-title">Quarantine</h2>

      {/* Explanation */}
      <div className="quarantine-explain">
        <p>
          Anything the System Cleaner moves out of the way lives here for{" "}
          <strong>30 days</strong> before being automatically deleted. You can
          restore any file to its original location, or permanently delete
          items sooner to reclaim disk space.
        </p>
      </div>

      {/* Stats strip */}
      {stats && (
        <div className="q-stats">
          <div className="q-stat primary">
            <span className="q-big">{stats.total_entries}</span>
            <span className="q-lbl">Files in Quarantine</span>
          </div>
          <div className="q-stat">
            <span className="q-big">{formatBytes(stats.total_bytes)}</span>
            <span className="q-lbl">Total Size</span>
          </div>
          <div className="q-stat">
            <span className="q-big">
              {stats.by_date.length > 0 ? stats.by_date.length : 0}
            </span>
            <span className="q-lbl">Cleanup Sessions</span>
          </div>
          {stats.oldest_quarantined_at && (
            <div className="q-stat">
              <span className="q-small">
                {formatRelativeDate(stats.oldest_quarantined_at)}
              </span>
              <span className="q-lbl">Oldest Entry</span>
            </div>
          )}
        </div>
      )}

      {/* Last action banner */}
      {lastAction && (
        <div
          className={`action-banner ${lastAction.success ? "success" : "error"}`}
        >
          {lastAction.success ? "✓" : "✗"} {lastAction.message}
        </div>
      )}

      {/* Confirm purge-all inline */}
      {confirmPurgeAll && (
        <div className="confirm-bar">
          <strong>
            Permanently delete all {entries.length} quarantined files? This
            cannot be undone.
          </strong>
          <div className="confirm-actions">
            <button
              className="btn btn-danger"
              onClick={handlePurgeAll}
            >
              Yes, Delete All
            </button>
            <button
              className="btn"
              onClick={() => setConfirmPurgeAll(false)}
              style={{
                background: "var(--bg-hover)",
                color: "var(--text-primary)",
              }}
            >
              Cancel
            </button>
          </div>
        </div>
      )}

      {/* Toolbar */}
      <div className="q-toolbar">
        <input
          type="text"
          className="search-input"
          placeholder="Search file name, path, or category..."
          value={search}
          onChange={(e) => setSearch(e.target.value)}
        />
        <select
          className="filter-select"
          value={filter}
          onChange={(e) => setFilter(e.target.value as Filter)}
        >
          <option value="all">All Categories</option>
          <option value="temp">Temp Files</option>
          <option value="browser_cache">Browser Cache</option>
          <option value="logs">System Logs</option>
          <option value="crash_dumps">Crash Dumps</option>
          <option value="thumbnails">Thumbnails</option>
        </select>
        <button className="btn btn-primary" onClick={refresh}>
          Refresh
        </button>
        {entries.length > 0 && (
          <>
            <button
              className="btn btn-warning"
              onClick={handlePurgeExpired}
              title="Delete entries past their 30-day expiration"
            >
              Purge Expired
            </button>
            <button
              className="btn btn-danger"
              onClick={() => setConfirmPurgeAll(true)}
              disabled={confirmPurgeAll}
              title="Permanently delete every quarantined file"
            >
              Empty Quarantine
            </button>
          </>
        )}
      </div>

      {/* List */}
      {loading ? (
        <div className="page-loading">Loading quarantine...</div>
      ) : filtered.length === 0 ? (
        <div className="q-empty-state">
          {entries.length === 0 ? (
            <>
              <div className="empty-icon">📦</div>
              <h3>Quarantine is empty</h3>
              <p>
                No files are currently in quarantine. Files you clean will
                appear here and stay for 30 days before being auto-deleted.
              </p>
            </>
          ) : (
            <p>No entries match your filter.</p>
          )}
        </div>
      ) : (
        <div className="q-list">
          {filtered.map((entry) => {
            const daysLeft = daysUntilPurge(entry.expires_at);
            const isExpiringSoon = daysLeft <= 3;
            const isWorking = working.has(entry.id);

            return (
              <div key={entry.id} className="q-card">
                <div className="q-info">
                  <div className="q-header">
                    <span className="q-name">{entry.original_name}</span>
                    <span className="q-category">
                      {categoryLabel(entry.category)}
                    </span>
                    <span className="q-size">
                      {formatBytes(entry.size_bytes)}
                    </span>
                    <span
                      className={`q-expires ${isExpiringSoon ? "soon" : ""}`}
                    >
                      {daysLeft > 0
                        ? `${daysLeft} days left`
                        : "Expired — next purge"}
                    </span>
                  </div>
                  <div className="q-path" title={entry.original_path}>
                    Original: {entry.original_path}
                  </div>
                  <div className="q-meta">
                    Quarantined: {formatRelativeDate(entry.quarantined_at)}
                  </div>
                </div>
                <div className="q-actions">
                  <button
                    className="q-btn restore"
                    onClick={() => handleRestore(entry)}
                    disabled={isWorking}
                    title="Move back to original location"
                  >
                    {isWorking ? "..." : "Restore"}
                  </button>
                  <button
                    className="q-btn purge"
                    onClick={() => handlePurge(entry)}
                    disabled={isWorking}
                    title="Permanently delete"
                  >
                    Delete
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

export default Quarantine;
