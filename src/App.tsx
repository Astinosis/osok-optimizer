import { useState } from "react";
import Sidebar from "./components/Sidebar";
import Dashboard from "./components/Dashboard";
import SystemCleaner from "./components/SystemCleaner";
import ProcessManager from "./components/ProcessManager";
import LargeFileFinder from "./components/LargeFileFinder";
import "./App.css";

type Page = "dashboard" | "cleaner" | "processes" | "large-files";

function App() {
  const [activePage, setActivePage] = useState<Page>("dashboard");

  const renderPage = () => {
    switch (activePage) {
      case "dashboard":
        return <Dashboard />;
      case "cleaner":
        return <SystemCleaner />;
      case "processes":
        return <ProcessManager />;
      case "large-files":
        return <LargeFileFinder />;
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
