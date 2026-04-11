import { useMode } from "../contexts/ModeContext";
import "./Sidebar.css";

type Page =
  | "dashboard"
  | "hardening"
  | "threats"
  | "network"
  | "extensions"
  | "defender"
  | "startup"
  | "cleaner"
  | "browser-cleaner"
  | "registry-cleaner"
  | "duplicates"
  | "disk-analyzer"
  | "privacy"
  | "drivers"
  | "hardware-health"
  | "schedule"
  | "quarantine"
  | "maintenance"
  | "processes"
  | "large-files"
  | "help-desk"
  | "about";

interface SidebarProps {
  activePage: Page;
  onNavigate: (page: Page) => void;
}

interface NavItem {
  id: Page;
  label: string;
  icon: string;
  group?: string;
  advancedOnly?: boolean;
}

const navItems: NavItem[] = [
  { id: "dashboard", label: "Dashboard", icon: "📊" },
  { id: "help-desk", label: "Help Desk", icon: "🛟" },
  { id: "hardware-health", label: "Hardware Health", icon: "🩺" },
  { id: "schedule", label: "Scheduled Scans", icon: "⏰" },
  { id: "hardening", label: "Security Hardening", icon: "🛡", group: "SECURITY" },
  { id: "threats", label: "Threat Hunter", icon: "🎯" },
  { id: "network", label: "Network Monitor", icon: "🌐", advancedOnly: true },
  { id: "extensions", label: "Browser Extensions", icon: "🧩" },
  { id: "defender", label: "Defender Center", icon: "🔰" },
  { id: "privacy", label: "Windows Privacy", icon: "🔐" },
  { id: "maintenance", label: "Maintenance", icon: "🔧", group: "UPKEEP" },
  { id: "startup", label: "Startup Optimizer", icon: "🚀" },
  { id: "cleaner", label: "System Cleaner", icon: "🧹" },
  { id: "browser-cleaner", label: "Browser Cleaner", icon: "🍪" },
  { id: "registry-cleaner", label: "Registry Cleaner", icon: "🗂", advancedOnly: true },
  { id: "duplicates", label: "Duplicate Finder", icon: "📑" },
  { id: "disk-analyzer", label: "Disk Analyzer", icon: "💾" },
  { id: "drivers", label: "Driver Finder", icon: "🔌" },
  { id: "quarantine", label: "Quarantine", icon: "📦" },
  { id: "processes", label: "Process Manager", icon: "⚙", advancedOnly: true },
  { id: "large-files", label: "Large Files", icon: "📁" },
  { id: "about", label: "About", icon: "ℹ", group: "INFO" },
];

function Sidebar({ activePage, onNavigate }: SidebarProps) {
  const { mode, setMode, isSimple } = useMode();

  // Filter out advanced-only items in simple mode
  const visibleItems = navItems.filter((item) => !item.advancedOnly || !isSimple);

  return (
    <aside className="sidebar">
      <div className="sidebar-header">
        <h1 className="sidebar-title">OSOK</h1>
        <span className="sidebar-subtitle">Sentinel</span>
      </div>
      <nav className="sidebar-nav">
        {visibleItems.map((item) => (
          <div key={item.id}>
            {item.group && (
              <div className="nav-group-label">{item.group}</div>
            )}
            <button
              className={`nav-item ${activePage === item.id ? "active" : ""}`}
              onClick={() => onNavigate(item.id)}
            >
              <span className="nav-icon">{item.icon}</span>
              <span className="nav-label">{item.label}</span>
            </button>
          </div>
        ))}
      </nav>
      <div className="sidebar-footer">
        <div className="mode-toggle">
          <span className="mode-label">MODE</span>
          <div className="mode-toggle-buttons">
            <button
              className={`mode-btn ${mode === "simple" ? "active" : ""}`}
              onClick={() => setMode("simple")}
              title="Hide technical details, show plain English"
            >
              Simple
            </button>
            <button
              className={`mode-btn ${mode === "advanced" ? "active" : ""}`}
              onClick={() => setMode("advanced")}
              title="Show everything — PIDs, registry paths, raw IPs, full technical detail"
            >
              Advanced
            </button>
          </div>
        </div>
        <span className="version">v1.1.0</span>
      </div>
    </aside>
  );
}

export default Sidebar;
