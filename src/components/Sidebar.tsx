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
  | "quarantine"
  | "maintenance"
  | "processes"
  | "large-files"
  | "about";

interface SidebarProps {
  activePage: Page;
  onNavigate: (page: Page) => void;
}

const navItems: { id: Page; label: string; icon: string; group?: string }[] = [
  { id: "dashboard", label: "Dashboard", icon: "📊" },
  { id: "hardening", label: "Security Hardening", icon: "🛡", group: "SECURITY" },
  { id: "threats", label: "Threat Hunter", icon: "🎯" },
  { id: "network", label: "Network Monitor", icon: "🌐" },
  { id: "extensions", label: "Browser Extensions", icon: "🧩" },
  { id: "defender", label: "Defender Center", icon: "🔰" },
  { id: "privacy", label: "Windows Privacy", icon: "🔐" },
  { id: "maintenance", label: "Maintenance", icon: "🔧", group: "UPKEEP" },
  { id: "startup", label: "Startup Optimizer", icon: "🚀" },
  { id: "cleaner", label: "System Cleaner", icon: "🧹" },
  { id: "browser-cleaner", label: "Browser Cleaner", icon: "🍪" },
  { id: "registry-cleaner", label: "Registry Cleaner", icon: "🗂" },
  { id: "duplicates", label: "Duplicate Finder", icon: "📑" },
  { id: "disk-analyzer", label: "Disk Analyzer", icon: "💾" },
  { id: "drivers", label: "Driver Finder", icon: "🔌" },
  { id: "quarantine", label: "Quarantine", icon: "📦" },
  { id: "processes", label: "Process Manager", icon: "⚙" },
  { id: "large-files", label: "Large Files", icon: "📁" },
  { id: "about", label: "About", icon: "ℹ", group: "INFO" },
];

function Sidebar({ activePage, onNavigate }: SidebarProps) {
  return (
    <aside className="sidebar">
      <div className="sidebar-header">
        <h1 className="sidebar-title">OSOK</h1>
        <span className="sidebar-subtitle">Sentinel</span>
      </div>
      <nav className="sidebar-nav">
        {navItems.map((item) => (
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
        <span className="version">v1.1.0</span>
      </div>
    </aside>
  );
}

export default Sidebar;
