import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./PrivacyCleaner.css";

type PrivacyStatus = "Private" | "NotPrivate" | "Unknown" | "NotSupported";

interface PrivacySetting {
  id: string;
  name: string;
  category: string;
  description: string;
  why_it_matters: string;
  current_value: string;
  current_raw: number | null;
  recommended_value: string;
  recommended_raw: number;
  status: PrivacyStatus;
  requires_admin: boolean;
  can_apply: boolean;
  hive: string;
  key_path: string;
  value_name: string;
}

interface PrivacySummary {
  total_settings: number;
  private_count: number;
  not_private_count: number;
  unknown_count: number;
  settings: PrivacySetting[];
}

interface PrivacyChangeResult {
  setting_id: string;
  setting_name: string;
  success: boolean;
  message: string;
  previous_value: number | null;
  new_value: number | null;
  backup_id: string | null;
}

interface PrivacyBackup {
  id: string;
  setting_id: string;
  setting_name: string;
  hive: string;
  key_path: string;
  value_name: string;
  previous_value: number | null;
  new_value: number;
  applied_at: string;
  reverted: boolean;
}

function statusColor(s: PrivacyStatus): string {
  switch (s) {
    case "Private":
      return "var(--success)";
    case "NotPrivate":
      return "var(--warning)";
    case "Unknown":
      return "var(--text-secondary)";
    case "NotSupported":
      return "var(--text-secondary)";
  }
}

function statusLabel(s: PrivacyStatus): string {
  switch (s) {
    case "Private":
      return "Private ✓";
    case "NotPrivate":
      return "Not Private";
    case "Unknown":
      return "Unknown";
    case "NotSupported":
      return "Not Supported";
  }
}

type Filter = "all" | "not-private" | "telemetry" | "ads" | "cortana" | "activity" | "suggestions";

function PrivacyCleaner() {
  const [summary, setSummary] = useState<PrivacySummary | null>(null);
  const [backups, setBackups] = useState<PrivacyBackup[]>([]);
  const [loading, setLoading] = useState(false);
  const [filter, setFilter] = useState<Filter>("not-private");
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [working, setWorking] = useState<Set<string>>(new Set());
  const [applyingAll, setApplyingAll] = useState(false);
  const [showBackups, setShowBackups] = useState(false);
  const [lastResult, setLastResult] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const loadData = async () => {
    setLoading(true);
    setError(null);
    try {
      const [s, b] = await Promise.all([
        invoke<PrivacySummary>("scan_privacy_settings"),
        invoke<PrivacyBackup[]>("list_privacy_backups"),
      ]);
      setSummary(s);
      setBackups(b);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const applyOne = async (setting: PrivacySetting) => {
    setWorking((s) => new Set(s).add(setting.id));
    setError(null);
    try {
      const r = await invoke<PrivacyChangeResult>("apply_privacy_setting", {
        settingId: setting.id,
      });
      if (r.success) {
        setLastResult(`✓ ${r.setting_name}: ${r.message}`);
      } else {
        setError(`Failed to apply ${setting.name}: ${r.message}`);
      }
      await loadData();
    } catch (err) {
      setError(String(err));
    } finally {
      setWorking((s) => {
        const next = new Set(s);
        next.delete(setting.id);
        return next;
      });
    }
  };

  const applyAll = async () => {
    if (
      !confirm(
        "Apply all privacy fixes?\n\nEvery change will be backed up and can be individually reverted from the Backups panel. Some changes require administrator privileges — those may fail if you're not running as admin.",
      )
    ) {
      return;
    }
    setApplyingAll(true);
    setError(null);
    try {
      const results = await invoke<PrivacyChangeResult[]>(
        "apply_all_privacy_fixes",
      );
      const succeeded = results.filter((r) => r.success).length;
      const failed = results.filter((r) => !r.success).length;
      setLastResult(
        `Applied ${succeeded} fixes${failed > 0 ? `, ${failed} failed (probably need admin)` : ""}`,
      );
      await loadData();
    } catch (err) {
      setError(String(err));
    } finally {
      setApplyingAll(false);
    }
  };

  const revertBackup = async (backup: PrivacyBackup) => {
    if (
      !confirm(
        `Revert "${backup.setting_name}" back to ${backup.previous_value ?? "unset"}?`,
      )
    ) {
      return;
    }
    try {
      await invoke("revert_privacy_change", { backupId: backup.id });
      setLastResult(`✓ Reverted ${backup.setting_name}`);
      await loadData();
    } catch (err) {
      setError(String(err));
    }
  };

  const toggleExpanded = (id: string) => {
    setExpanded((s) => {
      const next = new Set(s);
      if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
  };

  useEffect(() => {
    loadData();
  }, []);

  const filtered = summary
    ? summary.settings.filter((s) => {
        switch (filter) {
          case "not-private":
            return s.status === "NotPrivate";
          case "telemetry":
            return s.category === "Telemetry";
          case "ads":
            return s.category === "Ads";
          case "cortana":
            return s.category === "Cortana";
          case "activity":
            return s.category === "Activity";
          case "suggestions":
            return s.category === "Suggestions";
          default:
            return true;
        }
      })
    : [];

  return (
    <div className="privacy-cleaner">
      <h2 className="page-title">Windows Privacy</h2>

      {/* Intro */}
      <div className="pc-intro">
        <p>
          Toggles off Windows 10/11 telemetry, advertising IDs, Cortana data
          collection, activity history, and suggested "content" in the Start
          menu and lock screen. Each setting explains exactly what it does
          and what flipping it changes.
        </p>
        <p className="pc-safety">
          <strong>Every change is backed up and reversible.</strong> Before
          any value is changed, the current value is saved to a backup log.
          You can revert any individual change from the Backups panel below,
          or leave them — this is purely your call.
        </p>
      </div>

      {/* Stats */}
      {summary && (
        <div className="pc-stats">
          <div className="pc-stat total">
            <span className="pc-big">{summary.total_settings}</span>
            <span className="pc-lbl">Settings Tracked</span>
          </div>
          <div className="pc-stat private">
            <span className="pc-big">{summary.private_count}</span>
            <span className="pc-lbl">Already Private</span>
          </div>
          <div className="pc-stat notprivate">
            <span className="pc-big">{summary.not_private_count}</span>
            <span className="pc-lbl">Not Private</span>
          </div>
          <div className="pc-stat backups">
            <span className="pc-big">{backups.length}</span>
            <span className="pc-lbl">Backups</span>
          </div>
        </div>
      )}

      {/* Result / error banners */}
      {lastResult && (
        <div className="pc-result success">
          {lastResult}{" "}
          <button onClick={() => setLastResult(null)}>dismiss</button>
        </div>
      )}
      {error && (
        <div className="pc-error">
          {error} <button onClick={() => setError(null)}>dismiss</button>
        </div>
      )}

      {/* Action bar */}
      <div className="pc-action-bar">
        <button
          className="btn btn-primary"
          onClick={loadData}
          disabled={loading}
        >
          {loading ? "Scanning..." : "Re-scan"}
        </button>
        <button
          className="quick-btn"
          onClick={() => setShowBackups(!showBackups)}
        >
          {showBackups ? "Hide" : "Show"} Backups ({backups.length})
        </button>
        <div style={{ flex: 1 }} />
        <button
          className="btn btn-danger"
          onClick={applyAll}
          disabled={
            applyingAll || !summary || summary.not_private_count === 0
          }
        >
          {applyingAll
            ? "Applying all..."
            : `Apply All Fixes (${summary?.not_private_count ?? 0})`}
        </button>
      </div>

      {/* Backups panel */}
      {showBackups && (
        <div className="pc-backups-panel">
          <h3>Privacy Change Backups</h3>
          {backups.length === 0 ? (
            <p className="pc-backups-empty">
              No changes have been applied yet. When you apply any privacy
              fix, a backup is recorded here so you can revert it.
            </p>
          ) : (
            <div className="pc-backup-list">
              {backups.map((b) => (
                <div
                  key={b.id}
                  className={`pc-backup-item ${b.reverted ? "reverted" : ""}`}
                >
                  <div className="pc-backup-info">
                    <div className="pc-backup-name">
                      {b.setting_name}
                      {b.reverted && (
                        <span className="reverted-badge">REVERTED</span>
                      )}
                    </div>
                    <div className="pc-backup-meta">
                      Changed {new Date(b.applied_at).toLocaleString()} ·{" "}
                      {b.previous_value ?? "unset"} → {b.new_value}
                    </div>
                    <div className="pc-backup-key">
                      {b.hive}\{b.key_path}\{b.value_name}
                    </div>
                  </div>
                  {!b.reverted && (
                    <button
                      className="pc-revert-btn"
                      onClick={() => revertBackup(b)}
                    >
                      Revert
                    </button>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* Filter bar */}
      <div className="pc-filter-bar">
        <button
          className={`filter-btn ${filter === "not-private" ? "active" : ""}`}
          onClick={() => setFilter("not-private")}
        >
          Needs Attention
        </button>
        <button
          className={`filter-btn ${filter === "all" ? "active" : ""}`}
          onClick={() => setFilter("all")}
        >
          All
        </button>
        <button
          className={`filter-btn ${filter === "telemetry" ? "active" : ""}`}
          onClick={() => setFilter("telemetry")}
        >
          Telemetry
        </button>
        <button
          className={`filter-btn ${filter === "ads" ? "active" : ""}`}
          onClick={() => setFilter("ads")}
        >
          Ads
        </button>
        <button
          className={`filter-btn ${filter === "cortana" ? "active" : ""}`}
          onClick={() => setFilter("cortana")}
        >
          Cortana
        </button>
        <button
          className={`filter-btn ${filter === "activity" ? "active" : ""}`}
          onClick={() => setFilter("activity")}
        >
          Activity
        </button>
        <button
          className={`filter-btn ${filter === "suggestions" ? "active" : ""}`}
          onClick={() => setFilter("suggestions")}
        >
          Suggestions
        </button>
      </div>

      {/* Settings list */}
      {loading && !summary ? (
        <div className="page-loading">Reading privacy settings...</div>
      ) : filtered.length === 0 ? (
        <div className="empty-state">
          {filter === "not-private" && summary && summary.not_private_count === 0
            ? "All tracked privacy settings are already set to private. Nothing to do."
            : "No settings match your filter."}
        </div>
      ) : (
        <div className="pc-list">
          {filtered.map((s) => {
            const isExpanded = expanded.has(s.id);
            const isWorking = working.has(s.id);
            return (
              <div
                key={s.id}
                className={`pc-card status-${s.status.toLowerCase()}`}
                style={{ borderLeftColor: statusColor(s.status) }}
              >
                <div
                  className="pc-card-main"
                  onClick={() => toggleExpanded(s.id)}
                >
                  <div className="pc-card-top">
                    <div className="pc-card-title-row">
                      <span className="pc-name">{s.name}</span>
                      <span className="pc-category">{s.category}</span>
                      {s.requires_admin && (
                        <span className="pc-admin-badge">Admin</span>
                      )}
                    </div>
                    <span
                      className="pc-status"
                      style={{ color: statusColor(s.status) }}
                    >
                      {statusLabel(s.status)}
                    </span>
                  </div>
                  <div className="pc-description">{s.description}</div>
                  <div className="pc-values">
                    <span>
                      Current: <strong>{s.current_value}</strong>
                    </span>
                    <span className="pc-arrow">→</span>
                    <span>
                      Private: <strong>{s.recommended_value}</strong>
                    </span>
                  </div>
                  <div className="pc-expand-hint">
                    {isExpanded ? "▲ Hide why it matters" : "▼ Why this matters"}
                  </div>
                </div>

                {isExpanded && (
                  <div className="pc-details">
                    <p>{s.why_it_matters}</p>
                    <div className="pc-registry-info">
                      <code>
                        {s.hive}\{s.key_path}\{s.value_name}
                      </code>
                    </div>
                    {s.status === "NotPrivate" && s.can_apply && (
                      <button
                        className="pc-apply-btn"
                        onClick={() => applyOne(s)}
                        disabled={isWorking}
                      >
                        {isWorking ? "Applying..." : "Make Private"}
                      </button>
                    )}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

export default PrivacyCleaner;
