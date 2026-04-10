import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useMode } from "./contexts/ModeContext";
import Sidebar from "./components/Sidebar";
import Dashboard from "./components/Dashboard";
import SecurityHardening from "./components/SecurityHardening";
import ThreatHunter from "./components/ThreatHunter";
import NetworkMonitor from "./components/NetworkMonitor";
import BrowserExtensions from "./components/BrowserExtensions";
import DefenderCenter from "./components/DefenderCenter";
import StartupOptimizer from "./components/StartupOptimizer";
import SystemCleaner from "./components/SystemCleaner";
import BrowserCleaner from "./components/BrowserCleaner";
import RegistryCleaner from "./components/RegistryCleaner";
import DuplicateFinder from "./components/DuplicateFinder";
import DiskAnalyzer from "./components/DiskAnalyzer";
import PrivacyCleaner from "./components/PrivacyCleaner";
import DriverFinder from "./components/DriverFinder";
import HardwareHealth from "./components/HardwareHealth";
import Schedule from "./components/Schedule";
import Quarantine from "./components/Quarantine";
import Maintenance from "./components/Maintenance";
import ProcessManager from "./components/ProcessManager";
import LargeFileFinder from "./components/LargeFileFinder";
import About from "./components/About";
import "./App.css";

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
  | "about";

// Pages that are hidden in Simple mode. If the user is sitting on one
// of these when they flip to Simple, we auto-redirect them to the
// Dashboard so they don't end up on a blank screen.
const ADVANCED_ONLY_PAGES: Page[] = ["network", "registry-cleaner", "processes"];

function App() {
  const [activePage, setActivePage] = useState<Page>("dashboard");
  const { isSimple } = useMode();

  useEffect(() => {
    if (isSimple && ADVANCED_ONLY_PAGES.includes(activePage)) {
      setActivePage("dashboard");
    }
  }, [isSimple, activePage]);

  // Run any overdue scheduled scans in the background on startup.
  // Non-blocking — failures are silent and users can always manually
  // trigger scans from the Schedule page.
  useEffect(() => {
    invoke("run_due_scans").catch((err) => {
      // Log to console only — don't interrupt the user
      console.warn("Auto-scan on startup failed:", err);
    });
  }, []);

  const renderPage = () => {
    switch (activePage) {
      case "dashboard":
        return <Dashboard />;
      case "hardening":
        return <SecurityHardening />;
      case "threats":
        return <ThreatHunter />;
      case "network":
        return <NetworkMonitor />;
      case "extensions":
        return <BrowserExtensions />;
      case "defender":
        return <DefenderCenter />;
      case "startup":
        return <StartupOptimizer />;
      case "cleaner":
        return <SystemCleaner />;
      case "browser-cleaner":
        return <BrowserCleaner />;
      case "registry-cleaner":
        return <RegistryCleaner />;
      case "duplicates":
        return <DuplicateFinder />;
      case "disk-analyzer":
        return <DiskAnalyzer />;
      case "privacy":
        return <PrivacyCleaner />;
      case "drivers":
        return <DriverFinder />;
      case "hardware-health":
        return <HardwareHealth />;
      case "schedule":
        return <Schedule />;
      case "quarantine":
        return <Quarantine />;
      case "maintenance":
        return <Maintenance />;
      case "processes":
        return <ProcessManager />;
      case "large-files":
        return <LargeFileFinder />;
      case "about":
        return <About />;
    }
  };

  return (
    <div className="app-layout">
      <Sidebar activePage={activePage} onNavigate={setActivePage} />
      <main className="main-content">{renderPage()}</main>
    </div>
  );
}

export default App;
