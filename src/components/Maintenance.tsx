import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./Maintenance.css";

type MaintenanceStatus = "Ok" | "DueSoon" | "Overdue" | "Unknown";

interface MaintenanceTask {
  id: string;
  title: string;
  category: string;
  description: string;
  why_it_matters: string;
  how_to_do_it: string;
  frequency_days: number;
  last_completed: string | null;
  next_due: string | null;
  days_since_completed: number | null;
  days_until_due: number | null;
  status: MaintenanceStatus;
  auto_detected: boolean;
  tech_help_recommended: boolean;
  applies_to_laptop: boolean;
  applies_to_desktop: boolean;
}

interface MaintenanceSummary {
  total_tasks: number;
  ok_count: number;
  due_soon_count: number;
  overdue_count: number;
  unknown_count: number;
  top_overdue: MaintenanceTask[];
  all_tasks: MaintenanceTask[];
}

type Filter = "all" | "overdue" | "physical" | "data" | "network" | "power";

function statusLabel(status: MaintenanceStatus, daysUntil: number | null): string {
  if (status === "Overdue") {
    if (daysUntil !== null && daysUntil < 0) {
      return `${Math.abs(daysUntil)} days overdue`;
    }
    return "Overdue";
  }
  if (status === "DueSoon") {
    if (daysUntil !== null) return `Due in ${daysUntil} days`;
    return "Due soon";
  }
  if (status === "Unknown") return "Never marked done";
  if (daysUntil !== null) return `Due in ${daysUntil} days`;
  return "OK";
}

function statusColor(status: MaintenanceStatus): string {
  switch (status) {
    case "Ok":
      return "var(--success)";
    case "DueSoon":
      return "var(--warning)";
    case "Overdue":
      return "var(--danger)";
    case "Unknown":
      return "var(--text-secondary)";
  }
}

function formatFrequency(days: number): string {
  if (days === 1) return "daily";
  if (days === 7) return "weekly";
  if (days === 14) return "every 2 weeks";
  if (days === 30) return "monthly";
  if (days === 90) return "every 3 months";
  if (days === 120) return "every 4 months";
  if (days === 180) return "every 6 months";
  if (days === 365) return "yearly";
  return `every ${days} days`;
}

function formatLast(iso: string | null): string {
  if (!iso) return "Never";
  try {
    const d = new Date(iso);
    return d.toLocaleDateString();
  } catch {
    return iso;
  }
}

function Maintenance() {
  const [summary, setSummary] = useState<MaintenanceSummary | null>(null);
  const [filter, setFilter] = useState<Filter>("all");
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [working, setWorking] = useState<Set<string>>(new Set());
  const [error, setError] = useState<string | null>(null);

  const fetchSummary = async () => {
    try {
      const s = await invoke<MaintenanceSummary>("get_maintenance_summary");
      setSummary(s);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleMarkDone = async (taskId: string) => {
    setWorking((s) => new Set(s).add(taskId));
    try {
      await invoke("mark_maintenance_task_completed", { taskId });
      await fetchSummary();
    } catch (err) {
      setError(String(err));
    } finally {
      setWorking((s) => {
        const next = new Set(s);
        next.delete(taskId);
        return next;
      });
    }
  };

  const handleReset = async (taskId: string) => {
    if (
      !confirm(
        "Reset this task's completion history? Status will show as 'Never marked done' until you mark it complete again.",
      )
    ) {
      return;
    }
    setWorking((s) => new Set(s).add(taskId));
    try {
      await invoke("reset_maintenance_task", { taskId });
      await fetchSummary();
    } catch (err) {
      setError(String(err));
    } finally {
      setWorking((s) => {
        const next = new Set(s);
        next.delete(taskId);
        return next;
      });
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
    fetchSummary();
  }, []);

  const filtered = summary
    ? summary.all_tasks.filter((t) => {
        switch (filter) {
          case "overdue":
            return t.status === "Overdue" || t.status === "DueSoon";
          case "physical":
            return t.category === "Physical";
          case "data":
            return t.category === "Data";
          case "network":
            return t.category === "Network";
          case "power":
            return t.category === "Power";
          default:
            return true;
        }
      })
    : [];

  // Sort: overdue → due soon → unknown → ok, then by days_until_due
  const sortedTasks = [...filtered].sort((a, b) => {
    const order = (s: MaintenanceStatus): number => {
      if (s === "Overdue") return 0;
      if (s === "DueSoon") return 1;
      if (s === "Unknown") return 2;
      return 3;
    };
    const diff = order(a.status) - order(b.status);
    if (diff !== 0) return diff;
    return (a.days_until_due ?? 999) - (b.days_until_due ?? 999);
  });

  return (
    <div className="maintenance">
      <h2 className="page-title">Maintenance</h2>

      <div className="maintenance-intro">
        <p>
          These are tasks a computer tech would <em>actually</em> charge you
          for if you called them — and almost all of them take 5–10 minutes
          to do yourself. Each task explains why it matters and exactly how
          to do it, so you don't need to trust anyone.
        </p>
        <p className="disclaimer">
          <strong>Hardware is different.</strong> If something physically
          breaks — a screen, a drive, a fan — you still need a real tech
          with real tools. OSOK Sentinel just helps you avoid getting
          charged $200 for things that cost $5 and 10 minutes.
        </p>
      </div>

      {/* Stats */}
      {summary && (
        <div className="m-stats">
          <div className="m-stat overdue">
            <span className="m-big">{summary.overdue_count}</span>
            <span className="m-lbl">Overdue</span>
          </div>
          <div className="m-stat due-soon">
            <span className="m-big">{summary.due_soon_count}</span>
            <span className="m-lbl">Due Soon</span>
          </div>
          <div className="m-stat ok">
            <span className="m-big">{summary.ok_count}</span>
            <span className="m-lbl">Up to Date</span>
          </div>
          <div className="m-stat unknown">
            <span className="m-big">{summary.unknown_count}</span>
            <span className="m-lbl">Never Done</span>
          </div>
        </div>
      )}

      {error && (
        <div className="m-error">
          {error}
          <button onClick={() => setError(null)}>dismiss</button>
        </div>
      )}

      {/* Filter bar */}
      <div className="m-filter-bar">
        <button
          className={`filter-btn ${filter === "all" ? "active" : ""}`}
          onClick={() => setFilter("all")}
        >
          All Tasks
        </button>
        <button
          className={`filter-btn ${filter === "overdue" ? "active" : ""}`}
          onClick={() => setFilter("overdue")}
        >
          Needs Attention
        </button>
        <button
          className={`filter-btn ${filter === "physical" ? "active" : ""}`}
          onClick={() => setFilter("physical")}
        >
          🔧 Physical
        </button>
        <button
          className={`filter-btn ${filter === "data" ? "active" : ""}`}
          onClick={() => setFilter("data")}
        >
          💾 Data
        </button>
        <button
          className={`filter-btn ${filter === "network" ? "active" : ""}`}
          onClick={() => setFilter("network")}
        >
          🌐 Network
        </button>
        <button
          className={`filter-btn ${filter === "power" ? "active" : ""}`}
          onClick={() => setFilter("power")}
        >
          🔋 Power
        </button>
      </div>

      {/* Task list */}
      {!summary ? (
        <div className="page-loading">Loading tasks...</div>
      ) : sortedTasks.length === 0 ? (
        <div className="empty-state">No tasks match your filter.</div>
      ) : (
        <div className="m-list">
          {sortedTasks.map((task) => {
            const isExpanded = expanded.has(task.id);
            const isWorking = working.has(task.id);

            return (
              <div
                key={task.id}
                className={`m-card status-${task.status.toLowerCase()}`}
                style={{ borderLeftColor: statusColor(task.status) }}
              >
                <div
                  className="m-card-main"
                  onClick={() => toggleExpanded(task.id)}
                >
                  <div className="m-card-top">
                    <div className="m-card-title-group">
                      <span className="m-title">{task.title}</span>
                      <span className="m-category">{task.category}</span>
                      {task.auto_detected && (
                        <span className="m-auto-badge">Auto-detected</span>
                      )}
                    </div>
                    <span
                      className="m-status"
                      style={{ color: statusColor(task.status) }}
                    >
                      {statusLabel(task.status, task.days_until_due)}
                    </span>
                  </div>

                  <div className="m-description">{task.description}</div>

                  <div className="m-meta">
                    <span>Recommended: {formatFrequency(task.frequency_days)}</span>
                    {!task.auto_detected && (
                      <span>Last done: {formatLast(task.last_completed)}</span>
                    )}
                    <span className="expand-hint">
                      {isExpanded ? "▲ Hide details" : "▼ Show details"}
                    </span>
                  </div>
                </div>

                {isExpanded && (
                  <div className="m-details">
                    <div className="m-detail-section">
                      <h4>Why it matters</h4>
                      <p>{task.why_it_matters}</p>
                    </div>

                    <div className="m-detail-section">
                      <h4>How to do it</h4>
                      <p>{task.how_to_do_it}</p>
                    </div>

                    {task.tech_help_recommended && (
                      <div className="tech-note">
                        <strong>Heads up:</strong> A technician can help with
                        this if you're not comfortable doing it yourself.
                        It's optional — the task is doable by anyone
                        patient enough to read the instructions.
                      </div>
                    )}

                    {!task.auto_detected && (
                      <div className="m-actions">
                        <button
                          className="btn-mark-done"
                          onClick={() => handleMarkDone(task.id)}
                          disabled={isWorking}
                        >
                          {isWorking ? "..." : "Mark Done"}
                        </button>
                        {task.last_completed && (
                          <button
                            className="btn-reset"
                            onClick={() => handleReset(task.id)}
                            disabled={isWorking}
                          >
                            Reset History
                          </button>
                        )}
                      </div>
                    )}

                    {task.auto_detected && (
                      <div className="auto-note">
                        This task is automatically detected from live system
                        state — no "Mark Done" button needed. Do the action
                        and it will update on the next refresh.
                      </div>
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

export default Maintenance;
