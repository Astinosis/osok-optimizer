import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./HardwareHealth.css";

type HealthStatus = "Ok" | "Monitor" | "Warning" | "Critical" | "NotAvailable";

interface DiskHealth {
  device_id: string;
  model: string;
  size_gb: number;
  media_type: string;
  smart_predict_failure: boolean;
  smart_reason: string | null;
  power_on_hours: number | null;
  wear_percent: number | null;
  status: HealthStatus;
  tech_recommendation: string;
  plain_english_explanation: string;
}

interface BatteryHealth {
  available: boolean;
  name: string | null;
  manufacturer: string | null;
  design_capacity_mwh: number | null;
  full_charge_capacity_mwh: number | null;
  cycle_count: number | null;
  health_percent: number | null;
  status: HealthStatus;
  tech_recommendation: string;
  plain_english_explanation: string;
}

interface CpuThermal {
  available: boolean;
  current_celsius: number | null;
  max_celsius_seen: number | null;
  status: HealthStatus;
  tech_recommendation: string;
  plain_english_explanation: string;
}

interface MemoryErrors {
  available: boolean;
  whea_events_30d: number;
  last_event_time: string | null;
  status: HealthStatus;
  tech_recommendation: string;
  plain_english_explanation: string;
}

interface HardwareHealthReport {
  scanned_at: string;
  disks: DiskHealth[];
  battery: BatteryHealth;
  cpu_thermal: CpuThermal;
  memory_errors: MemoryErrors;
  overall_status: HealthStatus;
  critical_count: number;
  warning_count: number;
  monitor_count: number;
}

function statusColor(s: HealthStatus): string {
  switch (s) {
    case "Critical":
      return "var(--danger)";
    case "Warning":
      return "#e67e22";
    case "Monitor":
      return "var(--warning)";
    case "Ok":
      return "var(--success)";
    case "NotAvailable":
      return "var(--text-secondary)";
  }
}

function statusLabel(s: HealthStatus): string {
  switch (s) {
    case "Critical":
      return "CRITICAL";
    case "Warning":
      return "Warning";
    case "Monitor":
      return "Monitor";
    case "Ok":
      return "OK";
    case "NotAvailable":
      return "Not Available";
  }
}

function statusIcon(s: HealthStatus): string {
  switch (s) {
    case "Critical":
      return "✗";
    case "Warning":
      return "!";
    case "Monitor":
      return "●";
    case "Ok":
      return "✓";
    case "NotAvailable":
      return "?";
  }
}

function HardwareHealth() {
  const [report, setReport] = useState<HardwareHealthReport | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const runScan = async () => {
    setLoading(true);
    setError(null);
    try {
      const r = await invoke<HardwareHealthReport>("scan_hardware_health");
      setReport(r);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  // NOTE: we deliberately do NOT auto-scan on mount. Hardware health
  // scans spawn multiple PowerShell queries which bog the machine down
  // for a few seconds. The user clicks "Scan Hardware" when they want
  // a report. Nothing should ever run without the user asking.

  return (
    <div className="hardware-health">
      <h2 className="page-title">Hardware Health</h2>

      {/* Prominent disclaimer — this is THE page for the positioning */}
      <div className="hh-positioning">
        <div className="hh-positioning-icon">🔧</div>
        <div className="hh-positioning-text">
          <h3>This is where OSOK Sentinel hands you off to a real tech.</h3>
          <p>
            Everything on this page is a <strong>hardware issue</strong>.
            We can <em>identify</em> problems so you know what's wrong,
            but we <strong>cannot fix</strong> failing drives, swollen
            batteries, overheating, or bad RAM through software. Those
            need physical intervention: replacement parts, thermal paste,
            fan cleaning, hands on hardware.
          </p>
          <p>
            What this page is for: making sure you <strong>don't get
            scammed</strong>. When a shady tech says "your drive is
            failing, it'll be $400 to recover," you can come here first
            and verify. If it matches what we report, they're telling
            you the truth. If they're saying something's wrong that we
            show as OK, get a second opinion.
          </p>
        </div>
      </div>

      {/* Initial landing — click to scan */}
      {!report && !loading && (
        <div className="hh-landing">
          <div className="hh-landing-icon">🩺</div>
          <h3>Ready when you are.</h3>
          <p>
            Hardware health scans are run <strong>only when you ask</strong>.
            They take 10–30 seconds and read SMART disk status, battery
            capacity, CPU thermal sensors (if available), and Windows
            hardware error logs. Nothing is modified — purely read-only.
          </p>
          <button className="btn btn-primary" onClick={runScan}>
            Scan Hardware Now
          </button>
        </div>
      )}

      {/* Overall status + scan button */}
      {report && (
        <div className={`hh-overall status-${report.overall_status.toLowerCase()}`}>
          <div className="hh-overall-icon">
            {statusIcon(report.overall_status)}
          </div>
          <div className="hh-overall-text">
            <h3>
              {report.overall_status === "Ok"
                ? "Hardware looks healthy"
                : report.overall_status === "Monitor"
                  ? "Monitor — not urgent"
                  : report.overall_status === "Warning"
                    ? "Issues worth a tech's eyes"
                    : report.overall_status === "Critical"
                      ? "CRITICAL — take action now"
                      : "Checking..."}
            </h3>
            <p>
              {report.critical_count > 0 && (
                <>
                  <strong>{report.critical_count} critical</strong>
                </>
              )}
              {report.critical_count > 0 && report.warning_count > 0 && " · "}
              {report.warning_count > 0 && (
                <>
                  <strong>{report.warning_count} warnings</strong>
                </>
              )}
              {(report.critical_count > 0 || report.warning_count > 0) &&
                report.monitor_count > 0 &&
                " · "}
              {report.monitor_count > 0 && (
                <>{report.monitor_count} to monitor</>
              )}
              {report.critical_count === 0 &&
                report.warning_count === 0 &&
                report.monitor_count === 0 &&
                "Everything we can check looks good."}
            </p>
          </div>
          <button
            className="btn btn-primary"
            onClick={runScan}
            disabled={loading}
          >
            {loading ? "Scanning..." : "Re-scan"}
          </button>
        </div>
      )}

      {loading && !report && (
        <div className="page-loading">Checking hardware health...</div>
      )}

      {error && <div className="hh-error">{error}</div>}

      {report && (
        <>
          {/* Disks */}
          <div className="hh-section">
            <h3 className="hh-section-title">💾 Storage (Drives)</h3>
            {report.disks.length === 0 ? (
              <div className="hh-empty">No physical disks detected.</div>
            ) : (
              <div className="hh-cards">
                {report.disks.map((d) => (
                  <div
                    key={d.device_id}
                    className={`hh-card status-${d.status.toLowerCase()}`}
                    style={{ borderLeftColor: statusColor(d.status) }}
                  >
                    <div className="hh-card-header">
                      <div className="hh-card-title">
                        <span className="hh-card-name">{d.model}</span>
                        <span className="hh-card-meta">
                          {d.media_type} · {d.size_gb.toFixed(1)} GB
                        </span>
                      </div>
                      <span
                        className="hh-badge"
                        style={{
                          background: statusColor(d.status),
                          color: "white",
                        }}
                      >
                        {statusLabel(d.status)}
                      </span>
                    </div>
                    {d.wear_percent !== null && (
                      <div className="hh-metric">
                        SSD Wear: <strong>{d.wear_percent}%</strong>
                      </div>
                    )}
                    <div className="hh-recommendation">
                      <strong>{d.tech_recommendation}</strong>
                    </div>
                    <div className="hh-explanation">
                      {d.plain_english_explanation}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          {/* Battery */}
          <div className="hh-section">
            <h3 className="hh-section-title">🔋 Battery</h3>
            <div
              className={`hh-card status-${report.battery.status.toLowerCase()}`}
              style={{ borderLeftColor: statusColor(report.battery.status) }}
            >
              <div className="hh-card-header">
                <div className="hh-card-title">
                  <span className="hh-card-name">
                    {report.battery.name || "Battery"}
                  </span>
                  {report.battery.manufacturer && (
                    <span className="hh-card-meta">
                      {report.battery.manufacturer}
                    </span>
                  )}
                </div>
                <span
                  className="hh-badge"
                  style={{
                    background: statusColor(report.battery.status),
                    color: "white",
                  }}
                >
                  {statusLabel(report.battery.status)}
                </span>
              </div>
              {report.battery.health_percent !== null && (
                <div className="hh-battery-bar-wrapper">
                  <div className="hh-metric">
                    Battery Health:{" "}
                    <strong>{report.battery.health_percent}%</strong>
                    {report.battery.cycle_count !== null && (
                      <span className="hh-meta-inline">
                        · {report.battery.cycle_count} charge cycles
                      </span>
                    )}
                  </div>
                  <div className="hh-bar-track">
                    <div
                      className="hh-bar-fill"
                      style={{
                        width: `${report.battery.health_percent}%`,
                        background: statusColor(report.battery.status),
                      }}
                    />
                  </div>
                </div>
              )}
              <div className="hh-recommendation">
                <strong>{report.battery.tech_recommendation}</strong>
              </div>
              <div className="hh-explanation">
                {report.battery.plain_english_explanation}
              </div>
            </div>
          </div>

          {/* CPU Thermal */}
          <div className="hh-section">
            <h3 className="hh-section-title">🌡 CPU Temperature</h3>
            <div
              className={`hh-card status-${report.cpu_thermal.status.toLowerCase()}`}
              style={{ borderLeftColor: statusColor(report.cpu_thermal.status) }}
            >
              <div className="hh-card-header">
                <div className="hh-card-title">
                  <span className="hh-card-name">
                    {report.cpu_thermal.current_celsius !== null
                      ? `${report.cpu_thermal.current_celsius.toFixed(0)}°C`
                      : "Temperature"}
                  </span>
                </div>
                <span
                  className="hh-badge"
                  style={{
                    background: statusColor(report.cpu_thermal.status),
                    color: "white",
                  }}
                >
                  {statusLabel(report.cpu_thermal.status)}
                </span>
              </div>
              <div className="hh-recommendation">
                <strong>{report.cpu_thermal.tech_recommendation}</strong>
              </div>
              <div className="hh-explanation">
                {report.cpu_thermal.plain_english_explanation}
              </div>
            </div>
          </div>

          {/* Memory / WHEA */}
          <div className="hh-section">
            <h3 className="hh-section-title">
              🧠 Memory &amp; Hardware Errors
            </h3>
            <div
              className={`hh-card status-${report.memory_errors.status.toLowerCase()}`}
              style={{
                borderLeftColor: statusColor(report.memory_errors.status),
              }}
            >
              <div className="hh-card-header">
                <div className="hh-card-title">
                  <span className="hh-card-name">
                    {report.memory_errors.whea_events_30d} hardware errors in
                    last 30 days
                  </span>
                  {report.memory_errors.last_event_time && (
                    <span className="hh-card-meta">
                      Last: {report.memory_errors.last_event_time}
                    </span>
                  )}
                </div>
                <span
                  className="hh-badge"
                  style={{
                    background: statusColor(report.memory_errors.status),
                    color: "white",
                  }}
                >
                  {statusLabel(report.memory_errors.status)}
                </span>
              </div>
              <div className="hh-recommendation">
                <strong>{report.memory_errors.tech_recommendation}</strong>
              </div>
              <div className="hh-explanation">
                {report.memory_errors.plain_english_explanation}
              </div>
            </div>
          </div>

          <div className="hh-footer">
            Last scan: {report.scanned_at} · OSOK Sentinel handles software
            only — hardware issues still need a real tech
          </div>
        </>
      )}
    </div>
  );
}

export default HardwareHealth;
