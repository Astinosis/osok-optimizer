import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open as shellOpen } from "@tauri-apps/plugin-shell";
import "./DriverFinder.css";

type UpdateRecommendation =
  | "LikelyCurrent"
  | "WorthChecking"
  | "CheckForUpdates"
  | "Unknown";

interface DriverInfo {
  id: string;
  device_name: string;
  manufacturer: string;
  driver_version: string;
  driver_date: string | null;
  device_class: string;
  device_id: string;
  pnp_device_id: string | null;
  is_signed: boolean;
  vendor_category: string;
  vendor_url: string;
  vendor_url_label: string;
  age_days: number | null;
  recommendation: UpdateRecommendation;
  recommendation_reason: string;
}

interface DriverScanResult {
  scanned_at: string;
  total_drivers: number;
  by_vendor: [string, number][];
  by_recommendation: [string, number][];
  unsigned_count: number;
  worth_checking_count: number;
  drivers: DriverInfo[];
}

function recColor(r: UpdateRecommendation): string {
  switch (r) {
    case "CheckForUpdates":
      return "var(--danger)";
    case "WorthChecking":
      return "var(--warning)";
    case "LikelyCurrent":
      return "var(--success)";
    case "Unknown":
      return "var(--text-secondary)";
  }
}

function recLabel(r: UpdateRecommendation): string {
  switch (r) {
    case "CheckForUpdates":
      return "Check for updates";
    case "WorthChecking":
      return "Worth checking";
    case "LikelyCurrent":
      return "Likely current";
    case "Unknown":
      return "Unknown";
  }
}

type Filter = "all" | "attention" | "unsigned" | string;

function DriverFinder() {
  const [result, setResult] = useState<DriverScanResult | null>(null);
  const [loading, setLoading] = useState(false);
  const [filter, setFilter] = useState<Filter>("attention");
  const [search, setSearch] = useState("");
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [error, setError] = useState<string | null>(null);

  const runScan = async () => {
    setLoading(true);
    setError(null);
    try {
      const r = await invoke<DriverScanResult>("scan_drivers");
      setResult(r);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const openVendor = async (url: string) => {
    try {
      await shellOpen(url);
    } catch (err) {
      // Fallback: window.open if shell plugin not available
      window.open(url, "_blank", "noopener,noreferrer");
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

  // No auto-scan on mount — driver enumeration runs a WMI query which
  // spikes CPU for a second or two. User-initiated only.

  const filtered = result
    ? result.drivers.filter((d) => {
        if (search) {
          const q = search.toLowerCase();
          if (
            !d.device_name.toLowerCase().includes(q) &&
            !d.manufacturer.toLowerCase().includes(q) &&
            !d.vendor_category.toLowerCase().includes(q)
          ) {
            return false;
          }
        }
        if (filter === "all") return true;
        if (filter === "attention")
          return (
            d.recommendation === "CheckForUpdates" ||
            d.recommendation === "WorthChecking" ||
            !d.is_signed
          );
        if (filter === "unsigned") return !d.is_signed;
        return d.vendor_category === filter;
      })
    : [];

  return (
    <div className="driver-finder">
      <h2 className="page-title">Driver Finder</h2>

      {/* Intro + philosophy */}
      <div className="df-intro-block">
        <p>
          Identifies every driver installed on your system, figures out the
          real manufacturer, and gives you a direct link to the{" "}
          <strong>official vendor page</strong> so you can update
          safely.
        </p>
        <div className="df-philosophy">
          <strong>We do NOT download or install drivers ourselves.</strong>{" "}
          Third-party "driver updater" tools are the #1 way people end up
          with bricked GPUs and preinstalled malware. Instead, we point you
          at the trustworthy source (Windows Update for Microsoft drivers,
          or the real vendor like NVIDIA.com / AMD.com / Intel's Driver
          Assistant) and let you handle the update through the proper
          channel — exactly like a good tech would.
        </div>
      </div>

      {/* Stats */}
      {result && (
        <div className="df-stats">
          <div className="df-stat total">
            <span className="df-big">{result.total_drivers}</span>
            <span className="df-lbl">Drivers Installed</span>
          </div>
          <div className="df-stat attention">
            <span className="df-big">{result.worth_checking_count}</span>
            <span className="df-lbl">Worth Checking</span>
          </div>
          <div className="df-stat unsigned">
            <span className="df-big">{result.unsigned_count}</span>
            <span className="df-lbl">Unsigned</span>
          </div>
          <div className="df-stat vendors">
            <span className="df-big">{result.by_vendor.length}</span>
            <span className="df-lbl">Vendors</span>
          </div>
        </div>
      )}

      {/* Vendor breakdown */}
      {result && result.by_vendor.length > 0 && (
        <div className="df-vendor-bar">
          <span className="df-vendor-label">Vendors:</span>
          {result.by_vendor.slice(0, 8).map(([vendor, count]) => (
            <button
              key={vendor}
              className={`df-vendor-chip ${filter === vendor ? "active" : ""}`}
              onClick={() =>
                setFilter(filter === vendor ? "all" : vendor)
              }
            >
              {vendor} ({count})
            </button>
          ))}
        </div>
      )}

      {error && <div className="df-error">{error}</div>}

      {/* Toolbar */}
      <div className="df-toolbar">
        <input
          type="text"
          className="search-input"
          placeholder="Search device, manufacturer, vendor..."
          value={search}
          onChange={(e) => setSearch(e.target.value)}
        />
        <select
          className="filter-select"
          value={
            filter === "all" || filter === "attention" || filter === "unsigned"
              ? filter
              : "custom"
          }
          onChange={(e) => setFilter(e.target.value as Filter)}
        >
          <option value="attention">Needs Attention</option>
          <option value="unsigned">Unsigned Only</option>
          <option value="all">All Drivers</option>
        </select>
        <button className="btn btn-primary" onClick={runScan} disabled={loading}>
          {loading ? "Scanning..." : "Re-scan"}
        </button>
      </div>

      {loading && !result ? (
        <div className="page-loading">Enumerating drivers...</div>
      ) : filtered.length === 0 ? (
        <div className="empty-state">
          {filter === "attention" && result && result.worth_checking_count === 0
            ? "No drivers need checking. Everything is signed and relatively recent."
            : "No drivers match your filter."}
        </div>
      ) : (
        <div className="df-list">
          {filtered.map((d) => {
            const isExpanded = expanded.has(d.id);
            return (
              <div
                key={d.id}
                className={`df-card rec-${d.recommendation.toLowerCase()}`}
                style={{ borderLeftColor: recColor(d.recommendation) }}
              >
                <div className="df-card-main" onClick={() => toggleExpanded(d.id)}>
                  <div className="df-card-top">
                    <div className="df-card-title-row">
                      <span className="df-device-name">{d.device_name}</span>
                      <span className="df-vendor-badge">{d.vendor_category}</span>
                      {!d.is_signed && (
                        <span className="df-unsigned-badge">UNSIGNED</span>
                      )}
                    </div>
                    <span
                      className="df-recommendation"
                      style={{ color: recColor(d.recommendation) }}
                    >
                      {recLabel(d.recommendation)}
                    </span>
                  </div>

                  <div className="df-card-meta">
                    <span>
                      <strong>Manufacturer:</strong> {d.manufacturer}
                    </span>
                    <span>
                      <strong>Version:</strong> {d.driver_version}
                    </span>
                    {d.driver_date && (
                      <span>
                        <strong>Date:</strong> {d.driver_date}
                        {d.age_days !== null && d.age_days > 365 && (
                          <span className="df-age">
                            ({Math.floor(d.age_days / 365)}y{" "}
                            {Math.floor((d.age_days % 365) / 30)}mo old)
                          </span>
                        )}
                      </span>
                    )}
                  </div>

                  <div className="df-reason">{d.recommendation_reason}</div>

                  <div className="df-expand-hint">
                    {isExpanded ? "▲ Hide details" : "▼ Show details & vendor link"}
                  </div>
                </div>

                {isExpanded && (
                  <div className="df-card-details">
                    <div className="df-detail-row">
                      <span className="df-detail-label">Device Class:</span>
                      <span className="df-detail-value">
                        {d.device_class || "—"}
                      </span>
                    </div>
                    <div className="df-detail-row">
                      <span className="df-detail-label">Device ID:</span>
                      <span className="df-detail-value mono">{d.device_id}</span>
                    </div>
                    {d.pnp_device_id && (
                      <div className="df-detail-row">
                        <span className="df-detail-label">INF:</span>
                        <span className="df-detail-value mono">
                          {d.pnp_device_id}
                        </span>
                      </div>
                    )}

                    <div className="df-vendor-link-row">
                      <div className="df-vendor-text">
                        <strong>Update from the vendor:</strong>
                        <div>{d.vendor_url_label}</div>
                      </div>
                      <button
                        className="df-open-vendor"
                        onClick={() => openVendor(d.vendor_url)}
                      >
                        Open Vendor Page →
                      </button>
                    </div>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}

      {result && (
        <div className="df-footer">Last scan: {result.scanned_at}</div>
      )}
    </div>
  );
}

export default DriverFinder;
