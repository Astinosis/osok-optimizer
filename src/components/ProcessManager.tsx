import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./ProcessManager.css";

interface ProcessInfo {
  pid: number;
  name: string;
  cpu_usage: number;
  memory_mb: number;
  status: string;
}

interface StartupItem {
  name: string;
  command: string;
  location: string;
  enabled: boolean;
}

function ProcessManager() {
  const [tab, setTab] = useState<"processes" | "startup">("processes");
  const [processes, setProcesses] = useState<ProcessInfo[]>([]);
  const [startupItems, setStartupItems] = useState<StartupItem[]>([]);
  const [loading, setLoading] = useState(false);
  const [search, setSearch] = useState("");

  const fetchProcesses = async () => {
    setLoading(true);
    try {
      const procs = await invoke<ProcessInfo[]>("get_running_processes");
      setProcesses(procs);
    } catch (err) {
      console.error("Failed to get processes:", err);
    } finally {
      setLoading(false);
    }
  };

  const fetchStartupItems = async () => {
    setLoading(true);
    try {
      const items = await invoke<StartupItem[]>("get_startup_items");
      setStartupItems(items);
    } catch (err) {
      console.error("Failed to get startup items:", err);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (tab === "processes") {
      fetchProcesses();
    } else {
      fetchStartupItems();
    }
  }, [tab]);

  const handleKill = async (pid: number) => {
    try {
      await invoke("kill_process", { pid });
      setProcesses((prev) => prev.filter((p) => p.pid !== pid));
    } catch (err) {
      console.error("Failed to kill process:", err);
    }
  };

  const filteredProcesses = processes.filter((p) =>
    p.name.toLowerCase().includes(search.toLowerCase()),
  );

  return (
    <div className="process-manager">
      <h2 className="page-title">Process Manager</h2>

      <div className="tab-bar">
        <button
          className={`tab ${tab === "processes" ? "active" : ""}`}
          onClick={() => setTab("processes")}
        >
          Running Processes
        </button>
        <button
          className={`tab ${tab === "startup" ? "active" : ""}`}
          onClick={() => setTab("startup")}
        >
          Startup Items
        </button>
      </div>

      {tab === "processes" && (
        <div className="processes-view">
          <div className="processes-toolbar">
            <input
              type="text"
              placeholder="Search processes..."
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="search-input"
            />
            <button
              className="btn btn-primary"
              onClick={fetchProcesses}
              disabled={loading}
            >
              Refresh
            </button>
          </div>

          <div className="table-container">
            <table className="process-table">
              <thead>
                <tr>
                  <th>PID</th>
                  <th>Name</th>
                  <th>CPU %</th>
                  <th>Memory</th>
                  <th>Status</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {filteredProcesses.slice(0, 100).map((p) => (
                  <tr key={p.pid}>
                    <td className="pid">{p.pid}</td>
                    <td className="name">{p.name}</td>
                    <td className="cpu">{p.cpu_usage.toFixed(1)}%</td>
                    <td className="memory">{p.memory_mb.toFixed(1)} MB</td>
                    <td className="status">{p.status}</td>
                    <td>
                      <button
                        className="btn-kill"
                        onClick={() => handleKill(p.pid)}
                        title="Kill process"
                      >
                        Kill
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {filteredProcesses.length > 100 && (
            <p className="truncation-note">
              Showing 100 of {filteredProcesses.length} processes
            </p>
          )}
        </div>
      )}

      {tab === "startup" && (
        <div className="startup-view">
          <button
            className="btn btn-primary"
            onClick={fetchStartupItems}
            disabled={loading}
            style={{ marginBottom: 16 }}
          >
            Refresh
          </button>

          {startupItems.length === 0 && !loading ? (
            <p className="empty-state">No startup items found.</p>
          ) : (
            <div className="startup-list">
              {startupItems.map((item, i) => (
                <div key={i} className="startup-card">
                  <div className="startup-info">
                    <span className="startup-name">{item.name}</span>
                    <span className="startup-command">{item.command}</span>
                    <span className="startup-location">{item.location}</span>
                  </div>
                  <span
                    className={`startup-status ${item.enabled ? "enabled" : "disabled"}`}
                  >
                    {item.enabled ? "Enabled" : "Disabled"}
                  </span>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

export default ProcessManager;
