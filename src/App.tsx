import { useEffect, useState } from "react";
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
import HelpDesk from "./components/HelpDesk";
import UpdateChecker from "./components/UpdateChecker";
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
  | "help-desk"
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

  // NO automatic scans on startup. Ever. Opening the app should do
  // nothing invasive — no background PowerShell processes, no
  // filesystem walks, no network queries. The user explicitly
  // triggers scans from their respective pages or from the Schedule
  // page's "Run Due Scans Now" button.

  const renderPage = () => {
    switch (activePage) {
      case "dashboard":
        return <Dashboard onNavigate={(page) => setActivePage(page as Page)} />;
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
      case "help-desk":
        return <HelpDesk onNavigate={(page) => setActivePage(page as Page)} />;
      case "about":
        return <About />;
    }
  };

  return (
    <div className="app-layout">
      <UpdateChecker />
      <Sidebar activePage={activePage} onNavigate={setActivePage} />
      <main className="main-content">{renderPage()}</main>
    </div>
  );
}

export default App;
