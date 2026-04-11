import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useMode } from "../contexts/ModeContext";
import HardenPanel from "./HardenPanel";
import "./Dashboard.css";

interface SystemInfo {
  cpu_name: string;
  cpu_usage: number;
  cpu_cores: number;
  total_memory_mb: number;
  used_memory_mb: number;
  memory_percent: number;
  total_disk_gb: number;
  used_disk_gb: number;
  free_disk_gb: number;
  disk_percent: number;
  uptime_seconds: number;
  os_name: string;
  os_version: string;
  hostname: string;
}

interface SecurityCheck {
  id: string;
  name: string;
  status: "Good" | "Warning" | "Critical" | "Unknown";
  fix_available: boolean;
  severity: "High" | "Medium" | "Low";
}

interface SecurityPosture {
  score: number;
  grade: string;
  good_count: number;
  warning_count: number;
  critical_count: number;
  fixable_count: number;
  checks: SecurityCheck[];
}

// Build a plain-English name list of checks in a given state,
// truncated to 3 items max so the hero subtitle stays compact.
function listFailingCheckNames(
  posture: SecurityPosture | null,
  states: ("Warning" | "Critical")[],
): { names: string[]; more: number } {
  if (!posture) return { names: [], more: 0 };
  const failing = posture.checks.filter((c) => states.includes(c.status as any));
  const names = failing.slice(0, 3).map((c) => c.name);
  return { names, more: Math.max(0, failing.length - names.length) };
}

interface DefenderStatus {
  is_running: boolean;
  real_time_protection: boolean;
  signature_age_days: number | null;
}

interface QuarantineStats {
  total_entries: number;
  total_bytes: number;
}

type MaintenanceStatus = "Ok" | "DueSoon" | "Overdue" | "Unknown";

interface MaintenanceTask {
  id: string;
  title: string;
  category: string;
  description: string;
  why_it_matters: string;
  how_to_do_it: string;
  frequency_days: number;
  days_since_completed: number | null;
  days_until_due: number | null;
  status: MaintenanceStatus;
  auto_detected: boolean;
  tech_help_recommended: boolean;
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

type OverallHealth = "protected" | "warning" | "critical" | "loading" | "unchecked";

function formatUptime(seconds: number): string {
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const mins = Math.floor((seconds % 3600) / 60);
  if (days > 0) return `${days}d ${hours}h ${mins}m`;
  if (hours > 0) return `${hours}h ${mins}m`;
  return `${mins}m`;
}

function formatBytes(bytes: number): string {
  if (bytes >= 1073741824) return (bytes / 1073741824).toFixed(1) + " GB";
  if (bytes >= 1048576) return (bytes / 1048576).toFixed(0) + " MB";
  if (bytes >= 1024) return (bytes / 1024).toFixed(0) + " KB";
  return bytes + " B";
}

function GaugeRing({
  value,
  label,
  detail,
  color,
}: {
  value: number;
  label: string;
  detail: string;
  color: string;
}) {
  const radius = 54;
  const circumference = 2 * Math.PI * radius;
  const offset = circumference - (value / 100) * circumference;

  return (
    <div className="gauge">
      <svg width="140" height="140" viewBox="0 0 140 140">
        <circle
          cx="70"
          cy="70"
          r={radius}
          fill="none"
          stroke="var(--border)"
          strokeWidth="10"
        />
        <circle
          cx="70"
          cy="70"
          r={radius}
          fill="none"
          stroke={color}
          strokeWidth="10"
          strokeDasharray={circumference}
          strokeDashoffset={offset}
          strokeLinecap="round"
          transform="rotate(-90 70 70)"
          style={{ transition: "stroke-dashoffset 0.6s ease" }}
        />
        <text
          x="70"
          y="65"
          textAnchor="middle"
          fill="var(--text-primary)"
          fontSize="22"
          fontWeight="bold"
        >
          {Math.round(value)}%
        </text>
        <text
          x="70"
          y="85"
          textAnchor="middle"
          fill="var(--text-secondary)"
          fontSize="11"
        >
          {label}
        </text>
      </svg>
      <span className="gauge-detail">{detail}</span>
    </div>
  );
}

interface DashboardProps {
  onNavigate?: (page: string) => void;
}

function Dashboard({ onNavigate }: DashboardProps) {
  const { isSimple } = useMode();
  const [info, setInfo] = useState<SystemInfo | null>(null);
  const [posture, setPosture] = useState<SecurityPosture | null>(null);
  const [defender, setDefender] = useState<DefenderStatus | null>(null);
  const [quarantine, setQuarantine] = useState<QuarantineStats | null>(null);
  const [maintenance, setMaintenance] = useState<MaintenanceSummary | null>(
    null,
  );
  const [postureLoading, setPostureLoading] = useState(true);
  const [defenderLoading, setDefenderLoading] = useState(true);
  const [markingDone, setMarkingDone] = useState<Set<string>>(new Set());

  const fetchInfo = async () => {
    try {
      const data = await invoke<SystemInfo>("get_system_info");
      setInfo(data);
    } catch (err) {
      console.error("Failed to get system info:", err);
    }
  };

  // Cheap on-mount fetches: these only read JSON config files and
  // in-process sysinfo, no PowerShell and no filesystem walks.
  const fetchCheapData = async () => {
    invoke<QuarantineStats>("get_quarantine_stats")
      .then((q) => setQuarantine(q))
      .catch((e) => console.error("quarantine:", e));

    invoke<MaintenanceSummary>("get_maintenance_summary")
      .then((m) => setMaintenance(m))
      .catch((e) => console.error("maintenance:", e));
  };

  // Explicit, user-initiated security check. Runs a dozen PowerShell
  // queries so it's only fired when the user clicks the button.
  const runSecurityCheck = async () => {
    setPostureLoading(true);
    setDefenderLoading(true);

    invoke<SecurityPosture>("run_security_posture_check")
      .then((p) => setPosture(p))
      .catch((e) => console.error("posture:", e))
      .finally(() => setPostureLoading(false));

    invoke<DefenderStatus>("get_defender_status")
      .then((d) => setDefender(d))
      .catch((e) => console.error("defender:", e))
      .finally(() => setDefenderLoading(false));
  };

  useEffect(() => {
    // On mount: only the CHEAP fetches (JSON reads + in-process
    // sysinfo). Security posture and Defender status require an
    // explicit user click via runSecurityCheck() below.
    fetchInfo();
    fetchCheapData();
    setPostureLoading(false);
    setDefenderLoading(false);
    const interval = setInterval(fetchInfo, 3000);
    return () => clearInterval(interval);
  }, []);

  const handleMarkDone = async (taskId: string) => {
    setMarkingDone((s) => new Set(s).add(taskId));
    try {
      await invoke("mark_maintenance_task_completed", { taskId });
      const updated = await invoke<MaintenanceSummary>(
        "get_maintenance_summary",
      );
      setMaintenance(updated);
    } catch (err) {
      console.error("Mark done failed:", err);
    } finally {
      setMarkingDone((s) => {
        const next = new Set(s);
        next.delete(taskId);
        return next;
      });
    }
  };

  // Compute overall health status
  const computeOverallHealth = (): OverallHealth => {
    if (postureLoading || defenderLoading) return "loading";

    // If we haven't actually run the security check yet, don't lie
    // about the result. Show an "unchecked" state that prompts the
    // user to click Check Now.
    if (!posture && !defender) {
      // Maintenance-only check — still mark overdue maintenance visible
      // but the banner says "unchecked" overall.
      return "unchecked";
    }

    const criticalSecurity =
      (posture?.critical_count ?? 0) > 0 ||
      (defender && !defender.real_time_protection);
    const overdueMaintenance = (maintenance?.overdue_count ?? 0) > 0;
    const warningSecurity = (posture?.warning_count ?? 0) > 0;

    if (criticalSecurity) return "critical";
    if (overdueMaintenance || warningSecurity) return "warning";
    return "protected";
  };

  const overallHealth = computeOverallHealth();

  // Build plain-English status summary
  const getHeroText = (): { title: string; subtitle: string } => {
    switch (overallHealth) {
      case "loading":
        return {
          title: "Checking your system...",
          subtitle: "Running security and health checks.",
        };
      case "unchecked": {
        const overdue = maintenance?.overdue_count ?? 0;
        const suffix =
          overdue > 0
            ? ` ${overdue} maintenance task${overdue === 1 ? "" : "s"} already overdue.`
            : "";
        return {
          title: "Ready When You Are",
          subtitle: `No scans have been run yet. Click "Check Now" on the Digital Health card below for a security report.${suffix}`,
        };
      }
      case "protected": {
        const tasks = maintenance?.total_tasks ?? 0;
        return {
          title: "Your PC is Protected and Optimized",
          subtitle: `Security is in good shape. ${
            tasks > 0
              ? `${tasks} maintenance tasks tracked — check the Maintenance page for upcoming items.`
              : "Run a scan to see your maintenance schedule."
          }`,
        };
      }
      case "warning": {
        // Name specific warning checks so the user knows WHAT needs
        // reviewing, not just that "1 thing" needs it.
        const { names, more } = listFailingCheckNames(posture, ["Warning"]);
        const parts: string[] = [];

        if (names.length > 0) {
          const nameList =
            more > 0
              ? `${names.join(", ")} and ${more} more`
              : names.join(", ");
          parts.push(nameList);
        }

        if ((maintenance?.overdue_count ?? 0) > 0) {
          parts.push(
            `${maintenance!.overdue_count} maintenance task${maintenance!.overdue_count === 1 ? "" : "s"} overdue`,
          );
        }

        return {
          title: "A Few Things Need Attention",
          subtitle:
            parts.length > 0
              ? `${parts.join(" · ")}. Click anywhere on this banner to review.`
              : "Click this banner to see what needs review.",
        };
      }
      case "critical": {
        // Name specific critical issues so the user knows the exact
        // problem to address.
        const { names, more } = listFailingCheckNames(posture, [
          "Critical",
          "Warning",
        ]);
        const parts: string[] = [];

        if (defender && !defender.real_time_protection) {
          parts.push("Windows Defender real-time protection is OFF");
        }
        if (names.length > 0) {
          const nameList =
            more > 0
              ? `${names.join(", ")} and ${more} more`
              : names.join(", ");
          parts.push(nameList);
        }

        return {
          title: "Critical Issues Detected",
          subtitle:
            parts.length > 0
              ? `${parts.join(" · ")}. Click this banner to fix them.`
              : "Click this banner to see what's wrong.",
        };
      }
    }
  };

  const hero = getHeroText();

  if (!info) {
    return <div className="page-loading">Loading system info...</div>;
  }

  // The hero becomes an actual clickable link when there's something
  // to act on — warning/critical states navigate to Security Hardening
  // so the user can see exactly which checks are failing.
  const heroClickable =
    onNavigate !== undefined &&
    (overallHealth === "warning" || overallHealth === "critical");
  const handleHeroClick = () => {
    if (heroClickable) {
      onNavigate!("hardening");
    }
  };

  return (
    <div className="dashboard">
      {/* ── Health Hero ─────────────────────── */}
      <div
        className={`health-hero ${overallHealth} ${heroClickable ? "clickable" : ""}`}
        onClick={handleHeroClick}
        role={heroClickable ? "button" : undefined}
        tabIndex={heroClickable ? 0 : undefined}
        onKeyDown={
          heroClickable
            ? (e) => {
                if (e.key === "Enter" || e.key === " ") handleHeroClick();
              }
            : undefined
        }
      >
        <div className="health-hero-icon">
          {overallHealth === "protected"
            ? "✓"
            : overallHealth === "warning"
              ? "!"
              : overallHealth === "critical"
                ? "✗"
                : overallHealth === "unchecked"
                  ? "🛡"
                  : "…"}
        </div>
        <div className="health-hero-text">
          <h2>{hero.title}</h2>
          <p>{hero.subtitle}</p>
        </div>
        {heroClickable && (
          <span className="health-hero-cta" aria-hidden="true">
            Review →
          </span>
        )}
      </div>

      {/* ── Harden My PC (existing) ─────────── */}
      <HardenPanel />

      {/* ── Two-column health report ────────── */}
      <div className="health-grid">
        {/* Digital Health Card */}
        <div className="health-card">
          <div className="health-card-header">
            <span className="health-card-icon">🛡</span>
            <h3>Digital Health</h3>
            {!posture && !defender && !postureLoading && !defenderLoading && (
              <button
                className="health-card-action"
                onClick={runSecurityCheck}
                title="Runs a dozen read-only PowerShell queries to check Defender, Firewall, UAC, and more."
              >
                Check Now
              </button>
            )}
            {(posture || defender) && !postureLoading && !defenderLoading && (
              <button
                className="health-card-action"
                onClick={runSecurityCheck}
              >
                Re-check
              </button>
            )}
          </div>

          <div className="health-card-body">
            {/* Security score */}
            <div className="health-row">
              <span className="health-row-label">Security Score</span>
              {postureLoading ? (
                <span className="health-row-value loading">Checking...</span>
              ) : posture ? (
                <span
                  className={`health-row-value grade-${posture.grade.toLowerCase()}`}
                >
                  {posture.grade} ({posture.score}/100)
                </span>
              ) : (
                <span className="health-row-value not-run">Not checked yet</span>
              )}
            </div>

            {/* Defender */}
            <div className="health-row">
              <span className="health-row-label">Windows Defender</span>
              {defenderLoading ? (
                <span className="health-row-value loading">Checking...</span>
              ) : defender ? (
                <span
                  className={`health-row-value ${defender.real_time_protection ? "good" : "critical"}`}
                >
                  {defender.real_time_protection ? "Active ✓" : "OFF ✗"}
                </span>
              ) : (
                <span className="health-row-value not-run">Not checked yet</span>
              )}
            </div>

            {/* Signature freshness */}
            {defender && defender.signature_age_days !== null && (
              <div className="health-row">
                <span className="health-row-label">Virus Definitions</span>
                <span
                  className={`health-row-value ${defender.signature_age_days <= 1 ? "good" : defender.signature_age_days <= 7 ? "warning" : "critical"}`}
                >
                  {defender.signature_age_days} day
                  {defender.signature_age_days === 1 ? "" : "s"} old
                </span>
              </div>
            )}

            {/* Quarantine */}
            <div className="health-row">
              <span className="health-row-label">Quarantine</span>
              <span className="health-row-value">
                {quarantine
                  ? `${quarantine.total_entries} files · ${formatBytes(quarantine.total_bytes)}`
                  : "—"}
              </span>
            </div>

            {/* Fixable issues */}
            {posture && posture.fixable_count > 0 && (
              <div className="health-card-footer warning">
                <strong>{posture.fixable_count}</strong> fixable issue
                {posture.fixable_count === 1 ? "" : "s"}. Use the{" "}
                <strong>Harden My PC</strong> button above to fix them
                all at once.
              </div>
            )}
          </div>
        </div>

        {/* Maintenance Card */}
        <div className="health-card">
          <div className="health-card-header">
            <span className="health-card-icon">🔧</span>
            <h3>Maintenance</h3>
          </div>

          <div className="health-card-body">
            {maintenance ? (
              <>
                <div className="health-row">
                  <span className="health-row-label">Tracked Tasks</span>
                  <span className="health-row-value">
                    {maintenance.total_tasks}
                  </span>
                </div>
                <div className="health-row">
                  <span className="health-row-label">Up to date</span>
                  <span className="health-row-value good">
                    {maintenance.ok_count}
                  </span>
                </div>
                <div className="health-row">
                  <span className="health-row-label">Due soon</span>
                  <span className="health-row-value warning">
                    {maintenance.due_soon_count}
                  </span>
                </div>
                <div className="health-row">
                  <span className="health-row-label">Overdue</span>
                  <span
                    className={`health-row-value ${maintenance.overdue_count > 0 ? "critical" : ""}`}
                  >
                    {maintenance.overdue_count}
                  </span>
                </div>

                {maintenance.top_overdue.length > 0 && (
                  <div className="overdue-tasks">
                    <div className="overdue-title">Needs attention now:</div>
                    {maintenance.top_overdue.slice(0, 3).map((task) => (
                      <div key={task.id} className="overdue-task">
                        <div className="overdue-task-info">
                          <div className="overdue-task-name">
                            {task.title}
                          </div>
                          <div className="overdue-task-meta">
                            {task.days_until_due !== null &&
                              (task.days_until_due < 0
                                ? `${Math.abs(task.days_until_due)} days overdue`
                                : "Due now")}
                          </div>
                        </div>
                        {!task.auto_detected && (
                          <button
                            className="mark-done-btn"
                            onClick={() => handleMarkDone(task.id)}
                            disabled={markingDone.has(task.id)}
                            title="Mark this task as completed"
                          >
                            {markingDone.has(task.id) ? "..." : "Done"}
                          </button>
                        )}
                      </div>
                    ))}
                  </div>
                )}

                <div className="health-card-footer info">
                  See the <strong>Maintenance</strong> page for all tasks
                  and step-by-step instructions.
                </div>
              </>
            ) : (
              <div className="health-row">
                <span className="health-row-value loading">Loading...</span>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* ── System info block (Advanced only) ─ */}
      {!isSimple && (
        <div className="system-overview">
          <div className="info-card">
            <span className="info-label">Hostname</span>
            <span className="info-value">{info.hostname}</span>
          </div>
          <div className="info-card">
            <span className="info-label">OS</span>
            <span className="info-value">
              {info.os_name} {info.os_version}
            </span>
          </div>
          <div className="info-card">
            <span className="info-label">CPU</span>
            <span className="info-value">{info.cpu_name}</span>
          </div>
          <div className="info-card">
            <span className="info-label">Uptime</span>
            <span className="info-value">{formatUptime(info.uptime_seconds)}</span>
          </div>
        </div>
      )}

      {/* ── Live gauges ─────────────────────── */}
      <div className="gauges-row">
        <GaugeRing
          value={info.cpu_usage}
          label="CPU"
          detail={`${info.cpu_cores} cores`}
          color={info.cpu_usage > 80 ? "var(--danger)" : "var(--accent)"}
        />
        <GaugeRing
          value={info.memory_percent}
          label="Memory"
          detail={`${info.used_memory_mb.toLocaleString()} / ${info.total_memory_mb.toLocaleString()} MB`}
          color={info.memory_percent > 85 ? "var(--danger)" : "var(--success)"}
        />
        <GaugeRing
          value={info.disk_percent}
          label="Disk"
          detail={`${info.free_disk_gb.toFixed(1)} GB free`}
          color={info.disk_percent > 90 ? "var(--danger)" : "var(--warning)"}
        />
      </div>

      {/* ── Disclaimer footer ───────────────── */}
      <div className="dashboard-disclaimer">
        <strong>Heads up:</strong> OSOK Sentinel handles software only. For
        hardware issues — failing drives, overheating, physical damage — you
        still need a real tech with real tools and real hands. This tool just
        makes sure you don't get nickel-and-dimed for software work you could
        do yourself.
      </div>
    </div>
  );
}

export default Dashboard;
