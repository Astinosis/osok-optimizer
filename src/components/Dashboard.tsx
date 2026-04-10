import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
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

function formatUptime(seconds: number): string {
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const mins = Math.floor((seconds % 3600) / 60);
  if (days > 0) return `${days}d ${hours}h ${mins}m`;
  if (hours > 0) return `${hours}h ${mins}m`;
  return `${mins}m`;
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

function Dashboard() {
  const [info, setInfo] = useState<SystemInfo | null>(null);
  const [loading, setLoading] = useState(true);

  const fetchInfo = async () => {
    try {
      const data = await invoke<SystemInfo>("get_system_info");
      setInfo(data);
    } catch (err) {
      console.error("Failed to get system info:", err);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    fetchInfo();
    const interval = setInterval(fetchInfo, 3000);
    return () => clearInterval(interval);
  }, []);

  if (loading || !info) {
    return <div className="page-loading">Loading system info...</div>;
  }

  return (
    <div className="dashboard">
      <h2 className="page-title">System Dashboard</h2>

      <HardenPanel />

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
    </div>
  );
}

export default Dashboard;
