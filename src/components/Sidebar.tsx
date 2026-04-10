import "./Sidebar.css";

type Page = "dashboard" | "cleaner" | "processes" | "large-files" | "startup";

interface SidebarProps {
  activePage: Page;
  onNavigate: (page: Page) => void;
}

const navItems: { id: Page; label: string; icon: string }[] = [
  { id: "dashboard", label: "Dashboard", icon: "📊" },
  { id: "startup", label: "Startup Optimizer", icon: "🚀" },
  { id: "cleaner", label: "System Cleaner", icon: "🧹" },
  { id: "processes", label: "Process Manager", icon: "⚙️" },
  { id: "large-files", label: "Large Files", icon: "📁" },
];

function Sidebar({ activePage, onNavigate }: SidebarProps) {
  return (
    <aside className="sidebar">
      <div className="sidebar-header">
        <h1 className="sidebar-title">OSOK</h1>
        <span className="sidebar-subtitle">Optimizer</span>
      </div>
      <nav className="sidebar-nav">
        {navItems.map((item) => (
          <button
            key={item.id}
            className={`nav-item ${activePage === item.id ? "active" : ""}`}
            onClick={() => onNavigate(item.id)}
          >
            <span className="nav-icon">{item.icon}</span>
            <span className="nav-label">{item.label}</span>
          </button>
        ))}
      </nav>
      <div className="sidebar-footer">
        <span className="version">v1.0.0</span>
      </div>
    </aside>
  );
}

export default Sidebar;
