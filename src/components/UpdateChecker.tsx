import { useEffect, useState } from "react";
import { check, Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import "./UpdateChecker.css";

// UpdateChecker — small non-intrusive banner that appears at the top
// of the app if a new version is available on GitHub Releases.
//
// Flow:
//   1. On app mount, call check() which fetches latest.json from
//      the configured endpoint (GitHub Releases).
//   2. If the remote version > installed version, show a banner.
//   3. User clicks "Install Now" → Tauri downloads + verifies the
//      signature + swaps the binaries + relaunches.
//   4. User clicks "Not Now" → banner dismissed for this session.
//
// This is the ONE exception to the "nothing runs without the user
// asking" rule — and even here, the only thing that happens on
// launch is a single HTTPS GET to GitHub for the version manifest.
// Downloading the update itself still requires an explicit click.

type Status = "idle" | "checking" | "none" | "available" | "downloading" | "ready" | "error";

function UpdateChecker() {
  const [status, setStatus] = useState<Status>("idle");
  const [update, setUpdate] = useState<Update | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [dismissed, setDismissed] = useState(false);
  const [progress, setProgress] = useState(0);

  useEffect(() => {
    let cancelled = false;
    const runCheck = async () => {
      setStatus("checking");
      try {
        const u = await check();
        if (cancelled) return;
        if (u) {
          setUpdate(u);
          setStatus("available");
        } else {
          setStatus("none");
        }
      } catch (err) {
        // Silent fallback — offline, GitHub down, no release yet, etc.
        // This is expected and non-fatal. Console only.
        console.warn("Update check failed:", err);
        setStatus("error");
      }
    };
    runCheck();
    return () => {
      cancelled = true;
    };
  }, []);

  const handleInstall = async () => {
    if (!update) return;
    setStatus("downloading");
    setError(null);
    let totalBytes = 0;
    let downloadedBytes = 0;
    try {
      await update.downloadAndInstall((event) => {
        switch (event.event) {
          case "Started":
            totalBytes = event.data.contentLength ?? 0;
            break;
          case "Progress":
            downloadedBytes += event.data.chunkLength;
            if (totalBytes > 0) {
              setProgress(Math.min(100, (downloadedBytes / totalBytes) * 100));
            }
            break;
          case "Finished":
            setStatus("ready");
            break;
        }
      });
      // On some platforms downloadAndInstall relaunches automatically;
      // on others we need to do it. Safe to call even if already done.
      await relaunch();
    } catch (err) {
      setError(String(err));
      setStatus("error");
    }
  };

  // Don't render anything in the common "no update" or dismissed states.
  if (status === "idle" || status === "checking" || status === "none" || dismissed) {
    return null;
  }

  // Silent failure for the common offline/GitHub-down case
  if (status === "error" && !update) {
    return null;
  }

  return (
    <div className="update-banner">
      <div className="update-banner-icon">⬇</div>
      <div className="update-banner-text">
        {status === "available" && (
          <>
            <strong>OSOK Sentinel update available</strong>
            {update && (
              <> — version {update.version} is ready to install.</>
            )}
          </>
        )}
        {status === "downloading" && (
          <>
            <strong>Downloading update...</strong>
            <div className="update-progress-track">
              <div
                className="update-progress-fill"
                style={{ width: `${progress}%` }}
              />
            </div>
          </>
        )}
        {status === "ready" && (
          <>
            <strong>Update ready.</strong> Relaunching...
          </>
        )}
        {status === "error" && (
          <>
            <strong>Update failed.</strong> {error ?? "Unknown error"}
          </>
        )}
      </div>
      {status === "available" && (
        <div className="update-banner-actions">
          <button
            className="update-banner-btn dismiss"
            onClick={() => setDismissed(true)}
          >
            Not Now
          </button>
          <button
            className="update-banner-btn install"
            onClick={handleInstall}
          >
            Install Now
          </button>
        </div>
      )}
    </div>
  );
}

export default UpdateChecker;
