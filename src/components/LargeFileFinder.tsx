import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./LargeFileFinder.css";

interface LargeFile {
  path: string;
  size_bytes: number;
  size_display: string;
  modified: string;
}

function LargeFileFinder() {
  const [files, setFiles] = useState<LargeFile[]>([]);
  const [scanning, setScanning] = useState(false);
  const [minSize, setMinSize] = useState(100);
  const [scanPath, setScanPath] = useState("");

  const handleScan = async () => {
    setScanning(true);
    try {
      const root = scanPath || getDefaultRoot();
      const result = await invoke<LargeFile[]>("find_large_files", {
        root,
        minSizeMb: minSize,
      });
      setFiles(result);
    } catch (err) {
      console.error("Scan failed:", err);
    } finally {
      setScanning(false);
    }
  };

  function getDefaultRoot(): string {
    // Use home directory or root as default
    return navigator.userAgent.includes("Windows") ? "C:\\" : "/home";
  }

  return (
    <div className="large-files">
      <h2 className="page-title">Large File Finder</h2>

      <div className="scan-options">
        <div className="option-group">
          <label>Scan Directory</label>
          <input
            type="text"
            placeholder={getDefaultRoot()}
            value={scanPath}
            onChange={(e) => setScanPath(e.target.value)}
            className="search-input"
          />
        </div>
        <div className="option-group size-group">
          <label>Min Size (MB)</label>
          <select
            value={minSize}
            onChange={(e) => setMinSize(Number(e.target.value))}
            className="size-select"
          >
            <option value={10}>10 MB</option>
            <option value={50}>50 MB</option>
            <option value={100}>100 MB</option>
            <option value={250}>250 MB</option>
            <option value={500}>500 MB</option>
            <option value={1024}>1 GB</option>
          </select>
        </div>
        <button
          className="btn btn-primary"
          onClick={handleScan}
          disabled={scanning}
        >
          {scanning ? "Scanning..." : "Find Large Files"}
        </button>
      </div>

      {files.length > 0 && (
        <div className="results">
          <p className="result-count">{files.length} files found</p>
          <div className="table-container">
            <table className="files-table">
              <thead>
                <tr>
                  <th>File Path</th>
                  <th>Size</th>
                  <th>Modified</th>
                </tr>
              </thead>
              <tbody>
                {files.map((f, i) => (
                  <tr key={i}>
                    <td className="file-path" title={f.path}>
                      {f.path}
                    </td>
                    <td className="file-size">{f.size_display}</td>
                    <td className="file-modified">{f.modified}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {files.length === 0 && !scanning && (
        <div className="empty-state">
          <p>Click "Find Large Files" to scan for large files on your system.</p>
        </div>
      )}
    </div>
  );
}

export default LargeFileFinder;
