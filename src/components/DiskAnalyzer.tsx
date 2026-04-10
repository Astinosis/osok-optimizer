import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./DiskAnalyzer.css";

interface DirectoryEntry {
  name: string;
  path: string;
  size_bytes: number;
  is_directory: boolean;
  file_count: number;
  subdir_count: number;
  percent_of_parent: number;
  is_system: boolean;
}

interface Breadcrumb {
  name: string;
  path: string;
}

interface DiskAnalysis {
  path: string;
  display_name: string;
  parent_path: string | null;
  total_size: number;
  total_files: number;
  total_subdirs: number;
  children: DirectoryEntry[];
  scan_time_ms: number;
  truncated: boolean;
  breadcrumbs: Breadcrumb[];
}

interface DriveInfo {
  mount_point: string;
  name: string;
  total_bytes: number;
  available_bytes: number;
  used_bytes: number;
  percent_used: number;
  file_system: string;
  is_removable: boolean;
}

function formatBytes(bytes: number): string {
  if (bytes >= 1099511627776) return (bytes / 1099511627776).toFixed(2) + " TB";
  if (bytes >= 1073741824) return (bytes / 1073741824).toFixed(2) + " GB";
  if (bytes >= 1048576) return (bytes / 1048576).toFixed(1) + " MB";
  if (bytes >= 1024) return (bytes / 1024).toFixed(0) + " KB";
  return bytes + " B";
}

function percentColor(percent: number): string {
  if (percent >= 75) return "var(--danger)";
  if (percent >= 50) return "#e67e22";
  if (percent >= 25) return "var(--warning)";
  if (percent >= 10) return "var(--accent)";
  return "var(--success)";
}

function DiskAnalyzer() {
  const [drives, setDrives] = useState<DriveInfo[]>([]);
  const [analysis, setAnalysis] = useState<DiskAnalysis | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadDrives = async () => {
    try {
      const d = await invoke<DriveInfo[]>("list_drives");
      setDrives(d);
    } catch (err) {
      console.error("list drives:", err);
    }
  };

  const analyzePath = async (path: string) => {
    setLoading(true);
    setError(null);
    try {
      const a = await invoke<DiskAnalysis>("analyze_directory", { path });
      setAnalysis(a);
    } catch (err) {
      setError(String(err));
    } finally {
      setLoading(false);
    }
  };

  const handleDriveSelect = (drive: DriveInfo) => {
    analyzePath(drive.mount_point);
  };

  const handleChildClick = (child: DirectoryEntry) => {
    if (child.is_directory) {
      analyzePath(child.path);
    }
  };

  const handleBreadcrumbClick = (path: string) => {
    analyzePath(path);
  };

  const handleUp = () => {
    if (analysis?.parent_path) {
      analyzePath(analysis.parent_path);
    }
  };

  useEffect(() => {
    loadDrives();
  }, []);

  return (
    <div className="disk-analyzer">
      <h2 className="page-title">Disk Space Analyzer</h2>

      <div className="da-intro">
        <p>
          Shows where your disk space is <em>actually</em> going. Click a
          folder to drill into it. This is the real answer to "why is my
          C: drive full?" — follow the biggest folder chain and you'll
          find the culprit in about 30 seconds.
        </p>
      </div>

      {/* Drive selector — shown when no analysis yet */}
      {!analysis && (
        <div className="da-drives">
          <h3>Pick a Drive or Folder</h3>
          {drives.length === 0 ? (
            <div className="page-loading">Loading drives...</div>
          ) : (
            <div className="drive-grid">
              {drives.map((drive) => (
                <button
                  key={drive.mount_point}
                  className="drive-card"
                  onClick={() => handleDriveSelect(drive)}
                >
                  <div className="drive-header">
                    <span className="drive-name">
                      {drive.mount_point}
                      {drive.is_removable && (
                        <span className="drive-removable">REMOVABLE</span>
                      )}
                    </span>
                    <span className="drive-fs">{drive.file_system}</span>
                  </div>
                  <div className="drive-bar">
                    <div
                      className="drive-bar-fill"
                      style={{
                        width: `${drive.percent_used}%`,
                        background: percentColor(drive.percent_used),
                      }}
                    />
                  </div>
                  <div className="drive-stats">
                    <span>
                      {formatBytes(drive.used_bytes)} of{" "}
                      {formatBytes(drive.total_bytes)}
                    </span>
                    <span className="drive-free">
                      {formatBytes(drive.available_bytes)} free
                    </span>
                  </div>
                </button>
              ))}
            </div>
          )}
        </div>
      )}

      {error && (
        <div className="da-error">
          {error}{" "}
          <button onClick={() => setError(null)}>dismiss</button>
        </div>
      )}

      {loading && !analysis && (
        <div className="page-loading">Analyzing directory...</div>
      )}

      {/* Analysis view */}
      {analysis && (
        <>
          {/* Breadcrumbs */}
          <div className="da-breadcrumbs">
            {analysis.breadcrumbs.map((crumb, i) => (
              <span key={i} className="da-crumb-group">
                {i > 0 && <span className="da-crumb-sep">›</span>}
                <button
                  className="da-crumb"
                  onClick={() => handleBreadcrumbClick(crumb.path)}
                >
                  {crumb.name || crumb.path}
                </button>
              </span>
            ))}
          </div>

          {/* Header stats + actions */}
          <div className="da-header">
            <div className="da-header-info">
              <div className="da-header-title">{analysis.display_name}</div>
              <div className="da-header-stats">
                <strong>{formatBytes(analysis.total_size)}</strong> ·{" "}
                {analysis.total_files.toLocaleString()} files ·{" "}
                {analysis.total_subdirs.toLocaleString()} folders ·{" "}
                {analysis.children.length} items
              </div>
            </div>
            <div className="da-header-actions">
              {analysis.parent_path && (
                <button className="quick-btn" onClick={handleUp}>
                  ↑ Go Up
                </button>
              )}
              <button
                className="quick-btn"
                onClick={() => {
                  setAnalysis(null);
                  loadDrives();
                }}
              >
                Pick Drive
              </button>
              <button
                className="quick-btn"
                onClick={() => analyzePath(analysis.path)}
                disabled={loading}
              >
                {loading ? "..." : "Refresh"}
              </button>
            </div>
          </div>

          {analysis.truncated && (
            <div className="da-truncated">
              Some subdirectories exceeded the recursion depth cap and were
              not fully measured. Sizes shown are a lower bound.
            </div>
          )}

          {/* Child list */}
          {analysis.children.length === 0 ? (
            <div className="empty-state">
              This directory is empty or all items were inaccessible.
            </div>
          ) : (
            <div className="da-children">
              {analysis.children.map((child) => (
                <div
                  key={child.path}
                  className={`da-child ${child.is_directory ? "clickable" : ""} ${child.is_system ? "system" : ""}`}
                  onClick={() => handleChildClick(child)}
                >
                  <div className="da-child-row">
                    <span className="da-child-icon">
                      {child.is_directory ? "📁" : "📄"}
                    </span>
                    <span className="da-child-name">
                      {child.name}
                      {child.is_system && (
                        <span className="system-badge">SYSTEM</span>
                      )}
                    </span>
                    <span className="da-child-size">
                      {formatBytes(child.size_bytes)}
                    </span>
                    <span className="da-child-percent">
                      {child.percent_of_parent.toFixed(1)}%
                    </span>
                  </div>
                  <div className="da-bar-track">
                    <div
                      className="da-bar-fill"
                      style={{
                        width: `${Math.min(child.percent_of_parent, 100)}%`,
                        background: percentColor(child.percent_of_parent),
                      }}
                    />
                  </div>
                  {child.is_directory && (
                    <div className="da-child-meta">
                      {child.file_count.toLocaleString()} files ·{" "}
                      {child.subdir_count.toLocaleString()} subfolders
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}

          <div className="da-footer">
            Scanned in {analysis.scan_time_ms}ms ·{" "}
            <code>{analysis.path}</code>
          </div>
        </>
      )}
    </div>
  );
}

export default DiskAnalyzer;
