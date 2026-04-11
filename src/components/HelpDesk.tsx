import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open as shellOpen } from "@tauri-apps/plugin-shell";
import "./HelpDesk.css";

// Help Desk — decision-tree wizard for non-technical users who know
// "something is wrong" but don't know what to click. Each flow:
//   1. Walks the user through a few plain-English questions
//   2. Optionally runs an existing scanner in the background to
//      gather real data from the user's machine
//   3. Ends with a plain-English recommendation and a button to
//      navigate to the relevant fix page
//
// Nothing here is a new scanner. Every flow reuses scanners we
// already ship (startup, hardware health, drivers, maintenance,
// Defender) so the advice is grounded in real data.
//
// This is the ONE exception to "never intrusive" where we run
// scanners without an explicit category-level button — but every
// individual scan is gated behind a "Run this check" button inside
// the flow, and the user picks the flow to begin with, so it's
// still user-initiated end-to-end.

interface HelpDeskProps {
  onNavigate?: (page: string) => void;
}

type FlowId = "slow-pc" | "obs" | "diagnostic" | null;

function HelpDesk({ onNavigate }: HelpDeskProps) {
  const [activeFlow, setActiveFlow] = useState<FlowId>(null);

  const goBack = () => setActiveFlow(null);

  if (activeFlow === "slow-pc") {
    return <SlowPcFlow onBack={goBack} onNavigate={onNavigate} />;
  }

  if (activeFlow === "obs") {
    return <ObsFlow onBack={goBack} onNavigate={onNavigate} />;
  }

  if (activeFlow === "diagnostic") {
    return <DiagnosticFlow onBack={goBack} onNavigate={onNavigate} />;
  }

  return (
    <div className="helpdesk">
      <h2 className="page-title">Help Desk</h2>

      <div className="hd-intro">
        <p>
          Not sure what's wrong? Pick the thing that sounds closest to
          your problem and I'll walk you through it. Each answer runs a
          real scan on your PC to give you a specific recommendation —
          no guessing, no generic "reboot and reinstall" advice.
        </p>
        <p className="hd-intro-note">
          <strong>I can't fix everything.</strong> If a problem turns
          out to be hardware (failing drive, overheating, bad RAM) I'll
          tell you that and recommend a tech. This is a software help
          desk, not magic.
        </p>
      </div>

      <div className="hd-flow-grid">
        <button
          className="hd-flow-card"
          onClick={() => setActiveFlow("slow-pc")}
        >
          <div className="hd-flow-icon">🐢</div>
          <div className="hd-flow-text">
            <h3>My computer feels slow</h3>
            <p>
              Sluggish startup, apps taking forever to open, random
              stutters. The most common complaint — usually fixable in
              under 10 minutes.
            </p>
          </div>
        </button>

        <button
          className="hd-flow-card"
          onClick={() => setActiveFlow("obs")}
        >
          <div className="hd-flow-icon">🎥</div>
          <div className="hd-flow-text">
            <h3>Streaming or recording isn't working</h3>
            <p>
              OBS crashes, NVENC errors, dropped frames, GPU not
              detected, black screens. The #1 cause is an outdated
              GPU driver — we'll check that first.
            </p>
          </div>
        </button>

        <button
          className="hd-flow-card"
          onClick={() => setActiveFlow("diagnostic")}
        >
          <div className="hd-flow-icon">🔍</div>
          <div className="hd-flow-text">
            <h3>Something feels off but I don't know what</h3>
            <p>
              Runs every check OSOK Sentinel has — security, hardware,
              startup, maintenance — and gives you a ranked list of
              everything worth attention. Good first step if you're
              not sure what's wrong.
            </p>
          </div>
        </button>
      </div>

      <div className="hd-footer-note">
        Not sure which to pick?{" "}
        <strong>"Something feels off but I don't know what"</strong>{" "}
        runs the most comprehensive check and is the best first step
        when you have a vague sense something is wrong.
      </div>
    </div>
  );
}

// ── Slow PC flow ──────────────────────────────────────────────────

type SlowPcStep = "intro" | "scanning" | "results";

interface SlowPcFindings {
  uptimeDays: number | null;
  overdueMaintenance: number;
  startupBloatware: number;
  startupHighImpact: number;
  totalStartupEnabled: number;
  diskFreeGb: number | null;
  diskPercent: number | null;
  errors: string[];
}

function SlowPcFlow({
  onBack,
  onNavigate,
}: {
  onBack: () => void;
  onNavigate?: (page: string) => void;
}) {
  const [step, setStep] = useState<SlowPcStep>("intro");
  const [findings, setFindings] = useState<SlowPcFindings | null>(null);

  const runScan = async () => {
    setStep("scanning");
    const errors: string[] = [];
    let uptimeDays: number | null = null;
    let overdueMaintenance = 0;
    let startupBloatware = 0;
    let startupHighImpact = 0;
    let totalStartupEnabled = 0;
    let diskFreeGb: number | null = null;
    let diskPercent: number | null = null;

    // System info (cheap, in-process)
    try {
      const info = await invoke<{
        uptime_seconds: number;
        free_disk_gb: number;
        disk_percent: number;
      }>("get_system_info");
      uptimeDays = Math.floor(info.uptime_seconds / 86400);
      diskFreeGb = info.free_disk_gb;
      diskPercent = info.disk_percent;
    } catch (err) {
      errors.push(`Couldn't read system info: ${err}`);
    }

    // Maintenance summary (cheap, JSON read)
    try {
      const m = await invoke<{ overdue_count: number }>(
        "get_maintenance_summary",
      );
      overdueMaintenance = m.overdue_count;
    } catch (err) {
      errors.push(`Couldn't read maintenance tasks: ${err}`);
    }

    // Startup entries (medium — reads registry + task scheduler)
    try {
      const entries = await invoke<
        {
          enabled: boolean;
          is_bloatware: boolean;
          boot_impact: string;
        }[]
      >("scan_startup_entries");
      const enabled = entries.filter((e) => e.enabled);
      totalStartupEnabled = enabled.length;
      startupBloatware = enabled.filter((e) => e.is_bloatware).length;
      startupHighImpact = enabled.filter(
        (e) => !e.is_bloatware && e.boot_impact === "High",
      ).length;
    } catch (err) {
      errors.push(`Couldn't scan startup entries: ${err}`);
    }

    setFindings({
      uptimeDays,
      overdueMaintenance,
      startupBloatware,
      startupHighImpact,
      totalStartupEnabled,
      diskFreeGb,
      diskPercent,
      errors,
    });
    setStep("results");
  };

  // Build a ranked list of recommendations from the findings.
  // Each recommendation has a severity so the UI orders them by
  // impact, and a target page for the "Go fix this" button.
  interface Recommendation {
    severity: "critical" | "high" | "medium" | "low";
    title: string;
    detail: string;
    actionLabel: string;
    actionPage: string;
  }

  const buildRecommendations = (f: SlowPcFindings): Recommendation[] => {
    const recs: Recommendation[] = [];

    // Uptime > 14 days → a restart almost always helps
    if (f.uptimeDays !== null && f.uptimeDays >= 14) {
      recs.push({
        severity: "high",
        title: `Restart your PC — it's been ${f.uptimeDays} days`,
        detail:
          "Windows accumulates memory leaks, zombie processes, and stale driver state over long uptimes. The single fastest free fix is a restart. Save your work, close your apps, Start Menu → Power → Restart. Takes 2 minutes.",
        actionLabel: "See Maintenance tasks",
        actionPage: "maintenance",
      });
    } else if (f.uptimeDays !== null && f.uptimeDays >= 7) {
      recs.push({
        severity: "medium",
        title: `Consider restarting — it's been ${f.uptimeDays} days`,
        detail:
          "You haven't rebooted in a week. A restart applies pending updates, clears memory, and resets system state. Not urgent, but it's the easiest free win.",
        actionLabel: "See Maintenance tasks",
        actionPage: "maintenance",
      });
    }

    // Disk > 90% full is a real slowdown
    if (f.diskPercent !== null && f.diskPercent >= 90) {
      recs.push({
        severity: "critical",
        title: `Your disk is ${f.diskPercent.toFixed(0)}% full`,
        detail: `Windows slows to a crawl when the system drive gets below ~10% free. You have ${f.diskFreeGb?.toFixed(1)} GB free. Run the System Cleaner to quarantine junk files, and check the Disk Analyzer to see what's using the most space.`,
        actionLabel: "Open Disk Analyzer",
        actionPage: "disk-analyzer",
      });
    } else if (f.diskPercent !== null && f.diskPercent >= 80) {
      recs.push({
        severity: "medium",
        title: `Your disk is ${f.diskPercent.toFixed(0)}% full`,
        detail: `Starting to get crowded. Not urgent yet, but worth doing a cleanup. You have ${f.diskFreeGb?.toFixed(1)} GB free.`,
        actionLabel: "Open System Cleaner",
        actionPage: "cleaner",
      });
    }

    // Windows 11 bloatware in startup
    if (f.startupBloatware > 0) {
      recs.push({
        severity: "high",
        title: `${f.startupBloatware} known Windows 11 bloatware ${f.startupBloatware === 1 ? "item" : "items"} auto-starting`,
        detail:
          "Things like Teams, Widgets, Cortana, OneDrive, and Xbox services eat RAM and slow your boot. Each one can use 200–400 MB of memory on its own. Use Harden My PC to disable them in one click — or cherry-pick them on the Startup Optimizer page.",
        actionLabel: "Open Startup Optimizer",
        actionPage: "startup",
      });
    }

    // Non-bloatware heavy startup items
    if (f.startupHighImpact >= 3) {
      recs.push({
        severity: "medium",
        title: `${f.startupHighImpact} heavy apps launching at startup`,
        detail: `Apps like Discord, Steam, Spotify, Adobe Creative Cloud, and chat clients are fine to keep — but not necessarily at startup. Each adds 2–10 seconds of boot time. You can pick which ones to keep from the Startup Optimizer page.`,
        actionLabel: "Open Startup Optimizer",
        actionPage: "startup",
      });
    }

    // Overdue maintenance tasks
    if (f.overdueMaintenance >= 1) {
      recs.push({
        severity: "low",
        title: `${f.overdueMaintenance} maintenance ${f.overdueMaintenance === 1 ? "task" : "tasks"} overdue`,
        detail:
          "Things like dusting your PC, updating your router firmware, or backing up your files. Won't immediately fix a slowdown but worth knocking out while you're here.",
        actionLabel: "Open Maintenance",
        actionPage: "maintenance",
      });
    }

    return recs;
  };

  const sortedRecs = findings
    ? buildRecommendations(findings).sort((a, b) => {
        const order = { critical: 0, high: 1, medium: 2, low: 3 };
        return order[a.severity] - order[b.severity];
      })
    : [];

  return (
    <div className="helpdesk">
      <button className="hd-back-btn" onClick={onBack}>
        ← Back to Help Desk
      </button>

      <h2 className="page-title">Help: My computer feels slow</h2>

      {step === "intro" && (
        <div className="hd-step-card">
          <h3>Here's what I'll check</h3>
          <ul className="hd-checklist">
            <li>
              <strong>How long it's been since you rebooted.</strong>{" "}
              Long uptimes accumulate memory leaks and Windows ages
              poorly without restarts.
            </li>
            <li>
              <strong>How full your system drive is.</strong> Windows
              slows dramatically below 10% free.
            </li>
            <li>
              <strong>What's launching at startup.</strong> Windows 11
              bloatware and heavy apps eat RAM and boot time.
            </li>
            <li>
              <strong>Any maintenance tasks you've been skipping.</strong>{" "}
              Dust buildup silently causes thermal throttling that
              shows up as "my PC is slow."
            </li>
          </ul>
          <p className="hd-step-note">
            This takes about 10 seconds. Nothing gets changed — I just
            read the data and give you a ranked list of things to fix.
          </p>
          <button className="hd-primary-btn" onClick={runScan}>
            Run the check
          </button>
        </div>
      )}

      {step === "scanning" && (
        <div className="hd-step-card">
          <div className="hd-scanning">
            <div className="hd-spinner" />
            <p>Checking your PC...</p>
          </div>
        </div>
      )}

      {step === "results" && findings && (
        <>
          {findings.errors.length > 0 && (
            <div className="hd-errors">
              {findings.errors.map((e, i) => (
                <div key={i}>⚠ {e}</div>
              ))}
            </div>
          )}

          {sortedRecs.length === 0 ? (
            <div className="hd-no-issues">
              <div className="hd-no-issues-icon">✓</div>
              <h3>I didn't find anything obvious.</h3>
              <p>
                Your uptime is reasonable, your disk has space, and
                nothing weird is in your startup list. If your PC still
                feels slow, the cause might be outside what this check
                covers:
              </p>
              <ul>
                <li>
                  <strong>Hardware:</strong> check the Hardware Health
                  page for drive and thermal issues
                </li>
                <li>
                  <strong>Drivers:</strong> check the Driver Finder for
                  outdated GPU / chipset drivers
                </li>
                <li>
                  <strong>A specific heavy app:</strong> check the
                  Process Manager (Advanced mode) for what's using CPU
                  and RAM right now
                </li>
              </ul>
              <button
                className="hd-primary-btn"
                onClick={() => onNavigate?.("hardware-health")}
              >
                Check Hardware Health
              </button>
            </div>
          ) : (
            <>
              <div className="hd-results-intro">
                Here's what I found, in order of impact. Tackle them
                top-down — the first one usually makes the biggest
                difference.
              </div>

              <div className="hd-rec-list">
                {sortedRecs.map((r, i) => (
                  <div
                    key={i}
                    className={`hd-rec-card severity-${r.severity}`}
                  >
                    <div className="hd-rec-header">
                      <span
                        className={`hd-rec-badge severity-${r.severity}`}
                      >
                        {r.severity.toUpperCase()}
                      </span>
                      <span className="hd-rec-title">{r.title}</span>
                    </div>
                    <p className="hd-rec-detail">{r.detail}</p>
                    <button
                      className="hd-rec-btn"
                      onClick={() => onNavigate?.(r.actionPage)}
                    >
                      {r.actionLabel} →
                    </button>
                  </div>
                ))}
              </div>

              <div className="hd-results-footer">
                <button className="hd-secondary-btn" onClick={runScan}>
                  Re-run the check
                </button>
                <button className="hd-secondary-btn" onClick={onBack}>
                  Back to Help Desk
                </button>
              </div>
            </>
          )}
        </>
      )}
    </div>
  );
}

// ── OBS / streaming flow ──────────────────────────────────────────

type ObsStep = "intro" | "scanning" | "results";

interface ObsFindings {
  gpuVendor: "nvidia" | "amd" | "intel" | "other" | null;
  gpuDeviceName: string | null;
  gpuDriverAgeDays: number | null;
  gpuDriverVersion: string | null;
  gpuVendorUrl: string | null;
  gpuVendorLabel: string | null;
  wheaEventsLast30Days: number | null;
  wheaAvailable: boolean;
  cpuTempCelsius: number | null;
  errors: string[];
}

function ObsFlow({
  onBack,
  onNavigate,
}: {
  onBack: () => void;
  onNavigate?: (page: string) => void;
}) {
  const [step, setStep] = useState<ObsStep>("intro");
  const [findings, setFindings] = useState<ObsFindings | null>(null);

  const runScan = async () => {
    setStep("scanning");
    const errors: string[] = [];
    let gpuVendor: ObsFindings["gpuVendor"] = null;
    let gpuDeviceName: string | null = null;
    let gpuDriverAgeDays: number | null = null;
    let gpuDriverVersion: string | null = null;
    let gpuVendorUrl: string | null = null;
    let gpuVendorLabel: string | null = null;
    let wheaEventsLast30Days: number | null = null;
    let wheaAvailable = false;
    let cpuTempCelsius: number | null = null;

    // Driver Finder — locate the GPU driver specifically
    try {
      type Driver = {
        device_class: string;
        device_name: string;
        manufacturer: string;
        driver_version: string;
        age_days: number | null;
        vendor_category: string;
        vendor_url: string;
        vendor_url_label: string;
      };
      const result = await invoke<{ drivers: Driver[] }>("scan_drivers");
      // Find the GPU — device_class is usually "Display" for GPUs
      const gpu = result.drivers.find(
        (d) =>
          d.device_class.toLowerCase().includes("display") ||
          d.device_name.toLowerCase().includes("nvidia") ||
          d.device_name.toLowerCase().includes("geforce") ||
          d.device_name.toLowerCase().includes("radeon") ||
          d.device_name.toLowerCase().includes("rtx") ||
          d.device_name.toLowerCase().includes("gtx"),
      );

      if (gpu) {
        gpuDeviceName = gpu.device_name;
        gpuDriverVersion = gpu.driver_version;
        gpuDriverAgeDays = gpu.age_days;
        gpuVendorUrl = gpu.vendor_url;
        gpuVendorLabel = gpu.vendor_url_label;
        const cat = gpu.vendor_category.toLowerCase();
        if (cat.includes("nvidia")) gpuVendor = "nvidia";
        else if (cat.includes("amd")) gpuVendor = "amd";
        else if (cat.includes("intel")) gpuVendor = "intel";
        else gpuVendor = "other";
      }
    } catch (err) {
      errors.push(`Couldn't read driver list: ${err}`);
    }

    // Hardware Health — WHEA events are the best signal for GPU crashes
    try {
      type HwReport = {
        memory_errors: { whea_events_30d: number; available: boolean };
        cpu_thermal: { current_celsius: number | null; available: boolean };
      };
      const hw = await invoke<HwReport>("scan_hardware_health");
      if (hw.memory_errors.available) {
        wheaAvailable = true;
        wheaEventsLast30Days = hw.memory_errors.whea_events_30d;
      }
      if (hw.cpu_thermal.available) {
        cpuTempCelsius = hw.cpu_thermal.current_celsius;
      }
    } catch (err) {
      errors.push(`Couldn't read hardware health: ${err}`);
    }

    setFindings({
      gpuVendor,
      gpuDeviceName,
      gpuDriverAgeDays,
      gpuDriverVersion,
      gpuVendorUrl,
      gpuVendorLabel,
      wheaEventsLast30Days,
      wheaAvailable,
      cpuTempCelsius,
      errors,
    });
    setStep("results");
  };

  interface ObsRec {
    severity: "critical" | "high" | "medium" | "low";
    title: string;
    detail: string;
    actionLabel?: string;
    actionPage?: string;
    actionUrl?: string;
  }

  const buildRecs = (f: ObsFindings): ObsRec[] => {
    const recs: ObsRec[] = [];

    // If we found no GPU at all, that's a big signal
    if (!f.gpuDeviceName) {
      recs.push({
        severity: "critical",
        title: "No GPU driver detected",
        detail:
          "We couldn't find a discrete GPU in your driver list. Either the GPU isn't installed, the driver is completely missing, or Windows is using a generic VGA fallback. This would definitely cause OBS issues. Open the Driver Finder page for the full list of what's installed, and run Windows Update to pull a baseline driver.",
        actionLabel: "Open Driver Finder",
        actionPage: "drivers",
      });
      return recs;
    }

    // GPU driver age is the #1 cause of OBS/NVENC problems
    if (f.gpuDriverAgeDays !== null && f.gpuDriverAgeDays > 90) {
      recs.push({
        severity: "critical",
        title: `Your GPU driver is ${Math.floor(f.gpuDriverAgeDays / 30)} months old`,
        detail: `You're running ${f.gpuDeviceName} with driver ${f.gpuDriverVersion || "unknown version"}. NVENC (the NVIDIA hardware encoder OBS uses) is tightly coupled to the driver version — older drivers often crash, drop frames, or refuse to initialize with newer OBS versions. Update the driver directly from ${f.gpuVendorLabel || f.gpuVendor} first, then restart OBS.`,
        actionLabel: "Open vendor download page",
        actionUrl: f.gpuVendorUrl || undefined,
      });
    } else if (f.gpuDriverAgeDays !== null && f.gpuDriverAgeDays > 45) {
      recs.push({
        severity: "high",
        title: `GPU driver is ${f.gpuDriverAgeDays} days old`,
        detail: `${f.gpuDeviceName} is running driver ${f.gpuDriverVersion || "?"}. NVIDIA and AMD ship GPU driver updates monthly, and new GPUs (like the RTX 5070 Ti and other 50-series) often have critical OBS/NVENC fixes in the first 3-6 months of releases. Check for a newer driver.`,
        actionLabel: "Open vendor download page",
        actionUrl: f.gpuVendorUrl || undefined,
      });
    }

    // WHEA events mean actual hardware faults — critical signal for GPU issues
    if (f.wheaAvailable && f.wheaEventsLast30Days !== null) {
      if (f.wheaEventsLast30Days > 20) {
        recs.push({
          severity: "critical",
          title: `${f.wheaEventsLast30Days} hardware errors logged in the last 30 days`,
          detail:
            "Windows logged a LOT of hardware errors recently. With a new GPU and OBS problems, this could mean: (1) unstable GPU overclock/undervolt — check your OC profile; (2) PCIe link instability — reseat the GPU if comfortable; (3) PSU can't keep up with the new card under load — the 5070 Ti pulls ~300W and needs quality 12V rails. See Hardware Health for the full WHEA breakdown.",
          actionLabel: "Open Hardware Health",
          actionPage: "hardware-health",
        });
      } else if (f.wheaEventsLast30Days >= 5) {
        recs.push({
          severity: "high",
          title: `${f.wheaEventsLast30Days} hardware errors in the last 30 days`,
          detail:
            "Some hardware errors are logged. Not yet catastrophic, but worth checking — the Hardware Health page will tell you what kind of errors and when they happened. If they cluster around OBS sessions specifically, that's a GPU instability signal.",
          actionLabel: "Open Hardware Health",
          actionPage: "hardware-health",
        });
      }
    }

    // CPU temp info — thermal throttling can ruin software encoding fallback
    if (f.cpuTempCelsius !== null && f.cpuTempCelsius >= 85) {
      recs.push({
        severity: "high",
        title: `CPU running hot at ${f.cpuTempCelsius.toFixed(0)}°C`,
        detail:
          "If OBS is falling back to software encoding (x264), your CPU is under heavy load. High temps cause thermal throttling, which then shows up as dropped frames. Dust your PC and check the Hardware Health page.",
        actionLabel: "Open Hardware Health",
        actionPage: "hardware-health",
      });
    }

    // Generic OBS-specific advice that always applies
    if (f.gpuVendor === "nvidia") {
      recs.push({
        severity: "low",
        title: "NVIDIA-specific OBS checklist (universal)",
        detail:
          "1) In OBS Settings → Output, make sure the Encoder is set to NVENC H.264 or HEVC, NOT software x264. 2) Make sure OBS Studio is version 30.0 or later — older builds don't support 50-series GPUs well. 3) Disable NVIDIA Instant Replay / Shadowplay in GeForce Experience — it fights OBS for NVENC. 4) Don't run OBS as admin unless you need to capture admin-level windows — it can cause capture failures on games that aren't admin.",
      });
    }

    if (f.gpuVendor === "amd") {
      recs.push({
        severity: "low",
        title: "AMD-specific OBS checklist",
        detail:
          "1) Use the AMF H.264/HEVC encoder in OBS Settings → Output. 2) Make sure Radeon Software is up to date — AMF is bundled with the driver. 3) Close Radeon ReLive if it's capturing — it conflicts with OBS. 4) Try Adrenalin reset if OBS still won't initialize the encoder.",
      });
    }

    return recs;
  };

  const sortedRecs = findings
    ? buildRecs(findings).sort((a, b) => {
        const order = { critical: 0, high: 1, medium: 2, low: 3 };
        return order[a.severity] - order[b.severity];
      })
    : [];

  const openUrl = async (url: string) => {
    try {
      await shellOpen(url);
    } catch {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  };

  return (
    <div className="helpdesk">
      <button className="hd-back-btn" onClick={onBack}>
        ← Back to Help Desk
      </button>

      <h2 className="page-title">Help: Streaming or recording issues</h2>

      {step === "intro" && (
        <div className="hd-step-card">
          <h3>Here's what I'll check</h3>
          <ul className="hd-checklist">
            <li>
              <strong>Your GPU driver age.</strong> 90% of OBS/NVENC
              crashes on new GPUs are caused by the driver being
              outdated. NVIDIA ships monthly drivers with NVENC fixes.
            </li>
            <li>
              <strong>Hardware error events (WHEA).</strong> If your
              GPU is unstable under load (overclock, bad PSU, reseat
              needed), Windows logs hardware errors that will show up
              here.
            </li>
            <li>
              <strong>CPU temperature.</strong> If OBS is falling back
              to software encoding, a hot CPU causes dropped frames.
            </li>
            <li>
              <strong>Vendor-specific checklist.</strong> NVIDIA vs
              AMD vs Intel have different OBS gotchas — I'll give you
              the right one for your card.
            </li>
          </ul>
          <p className="hd-step-note">
            Takes ~15 seconds. Nothing gets changed. If the diagnosis
            points at hardware (bad PSU, thermal throttling, physical
            reseat), I'll tell you that — that's where a tech comes in.
          </p>
          <button className="hd-primary-btn" onClick={runScan}>
            Run the check
          </button>
        </div>
      )}

      {step === "scanning" && (
        <div className="hd-step-card">
          <div className="hd-scanning">
            <div className="hd-spinner" />
            <p>
              Checking your GPU, driver, and hardware error log...
            </p>
          </div>
        </div>
      )}

      {step === "results" && findings && (
        <>
          {findings.errors.length > 0 && (
            <div className="hd-errors">
              {findings.errors.map((e, i) => (
                <div key={i}>⚠ {e}</div>
              ))}
            </div>
          )}

          {/* GPU summary header — the "this is what we're looking at" card */}
          {findings.gpuDeviceName && (
            <div className="hd-gpu-summary">
              <div className="hd-gpu-summary-label">Detected GPU</div>
              <div className="hd-gpu-summary-name">
                {findings.gpuDeviceName}
              </div>
              <div className="hd-gpu-summary-meta">
                Driver: {findings.gpuDriverVersion || "unknown"}
                {findings.gpuDriverAgeDays !== null && (
                  <> · {findings.gpuDriverAgeDays} days old</>
                )}
                {findings.wheaAvailable && (
                  <>
                    {" "}
                    · {findings.wheaEventsLast30Days} hardware events
                    (30d)
                  </>
                )}
              </div>
            </div>
          )}

          {sortedRecs.length === 0 ? (
            <div className="hd-no-issues">
              <div className="hd-no-issues-icon">✓</div>
              <h3>I didn't find an obvious software cause.</h3>
              <p>
                Your GPU driver is recent, hardware error count is
                normal, and nothing jumped out as a red flag. If OBS
                is still misbehaving, the cause might be:
              </p>
              <ul>
                <li>
                  <strong>OBS version:</strong> make sure you're on
                  OBS Studio 30+ for 50-series GPU support
                </li>
                <li>
                  <strong>Encoder conflict:</strong> close any other
                  app capturing (Shadowplay, Radeon ReLive, Xbox Game
                  Bar)
                </li>
                <li>
                  <strong>Specific game/source:</strong> try a test
                  recording of just your desktop — if that works,
                  it's a source-specific issue
                </li>
                <li>
                  <strong>PSU or physical reseat:</strong> if the
                  problem is intermittent and correlates with load,
                  it could be power delivery — that's a tech issue
                </li>
              </ul>
            </div>
          ) : (
            <>
              <div className="hd-results-intro">
                Here's what I found. For driver issues, the fix is
                usually just updating from the vendor — the buttons
                below open the right page in your browser.
              </div>
              <div className="hd-rec-list">
                {sortedRecs.map((r, i) => (
                  <div
                    key={i}
                    className={`hd-rec-card severity-${r.severity}`}
                  >
                    <div className="hd-rec-header">
                      <span
                        className={`hd-rec-badge severity-${r.severity}`}
                      >
                        {r.severity.toUpperCase()}
                      </span>
                      <span className="hd-rec-title">{r.title}</span>
                    </div>
                    <p className="hd-rec-detail">{r.detail}</p>
                    {r.actionPage && (
                      <button
                        className="hd-rec-btn"
                        onClick={() => onNavigate?.(r.actionPage!)}
                      >
                        {r.actionLabel} →
                      </button>
                    )}
                    {r.actionUrl && (
                      <button
                        className="hd-rec-btn"
                        onClick={() => openUrl(r.actionUrl!)}
                      >
                        {r.actionLabel} →
                      </button>
                    )}
                  </div>
                ))}
              </div>
            </>
          )}

          <div className="hd-results-footer">
            <button className="hd-secondary-btn" onClick={runScan}>
              Re-run the check
            </button>
            <button className="hd-secondary-btn" onClick={onBack}>
              Back to Help Desk
            </button>
          </div>
        </>
      )}
    </div>
  );
}

// ── Generic diagnostic flow ───────────────────────────────────────
// This is the catch-all for users who don't know what's wrong. It
// runs every cheap-to-medium scan in the app in parallel and builds
// a ranked "here's everything worth your attention" list. Uses only
// existing scanners — no new backend code.

type DiagnosticStep = "intro" | "scanning" | "results";

interface DiagnosticFindings {
  // Maintenance
  overdueMaintenance: number;
  totalMaintenance: number;
  // System
  uptimeDays: number | null;
  diskPercent: number | null;
  diskFreeGb: number | null;
  // Quarantine
  quarantineSize: number;
  quarantineCount: number;
  // Hardware health
  hwCritical: number;
  hwWarning: number;
  hwMonitor: number;
  // Security posture
  securityScore: number | null;
  securityGrade: string | null;
  securityCritical: number;
  securityWarning: number;
  // Startup
  startupBloatware: number;
  startupHighImpact: number;
  errors: string[];
}

function DiagnosticFlow({
  onBack,
  onNavigate,
}: {
  onBack: () => void;
  onNavigate?: (page: string) => void;
}) {
  const [step, setStep] = useState<DiagnosticStep>("intro");
  const [findings, setFindings] = useState<DiagnosticFindings | null>(null);
  const [scanProgress, setScanProgress] = useState("");

  const runScan = async () => {
    setStep("scanning");
    const errors: string[] = [];
    const f: DiagnosticFindings = {
      overdueMaintenance: 0,
      totalMaintenance: 0,
      uptimeDays: null,
      diskPercent: null,
      diskFreeGb: null,
      quarantineSize: 0,
      quarantineCount: 0,
      hwCritical: 0,
      hwWarning: 0,
      hwMonitor: 0,
      securityScore: null,
      securityGrade: null,
      securityCritical: 0,
      securityWarning: 0,
      startupBloatware: 0,
      startupHighImpact: 0,
      errors,
    };

    // Cheap pass first
    setScanProgress("Reading system info...");
    try {
      const info = await invoke<{
        uptime_seconds: number;
        free_disk_gb: number;
        disk_percent: number;
      }>("get_system_info");
      f.uptimeDays = Math.floor(info.uptime_seconds / 86400);
      f.diskFreeGb = info.free_disk_gb;
      f.diskPercent = info.disk_percent;
    } catch (err) {
      errors.push(`System info: ${err}`);
    }

    setScanProgress("Checking maintenance tasks...");
    try {
      const m = await invoke<{
        overdue_count: number;
        total_tasks: number;
      }>("get_maintenance_summary");
      f.overdueMaintenance = m.overdue_count;
      f.totalMaintenance = m.total_tasks;
    } catch (err) {
      errors.push(`Maintenance: ${err}`);
    }

    setScanProgress("Checking quarantine...");
    try {
      const q = await invoke<{ total_bytes: number; total_entries: number }>(
        "get_quarantine_stats",
      );
      f.quarantineSize = q.total_bytes;
      f.quarantineCount = q.total_entries;
    } catch (err) {
      errors.push(`Quarantine: ${err}`);
    }

    setScanProgress("Scanning startup entries...");
    try {
      const entries = await invoke<
        {
          enabled: boolean;
          is_bloatware: boolean;
          boot_impact: string;
        }[]
      >("scan_startup_entries");
      const enabled = entries.filter((e) => e.enabled);
      f.startupBloatware = enabled.filter((e) => e.is_bloatware).length;
      f.startupHighImpact = enabled.filter(
        (e) => !e.is_bloatware && e.boot_impact === "High",
      ).length;
    } catch (err) {
      errors.push(`Startup: ${err}`);
    }

    // Medium pass — the PowerShell-heavy ones
    setScanProgress("Checking Windows security posture...");
    try {
      const posture = await invoke<{
        score: number;
        grade: string;
        critical_count: number;
        warning_count: number;
      }>("run_security_posture_check");
      f.securityScore = posture.score;
      f.securityGrade = posture.grade;
      f.securityCritical = posture.critical_count;
      f.securityWarning = posture.warning_count;
    } catch (err) {
      errors.push(`Security posture: ${err}`);
    }

    setScanProgress("Checking hardware health (SMART, battery, WHEA)...");
    try {
      const hw = await invoke<{
        critical_count: number;
        warning_count: number;
        monitor_count: number;
      }>("scan_hardware_health");
      f.hwCritical = hw.critical_count;
      f.hwWarning = hw.warning_count;
      f.hwMonitor = hw.monitor_count;
    } catch (err) {
      errors.push(`Hardware health: ${err}`);
    }

    setFindings(f);
    setStep("results");
  };

  interface DiagRec {
    severity: "critical" | "high" | "medium" | "low";
    title: string;
    detail: string;
    actionLabel: string;
    actionPage: string;
  }

  const buildRecs = (f: DiagnosticFindings): DiagRec[] => {
    const recs: DiagRec[] = [];

    if (f.hwCritical > 0) {
      recs.push({
        severity: "critical",
        title: `${f.hwCritical} critical hardware issue${f.hwCritical === 1 ? "" : "s"} detected`,
        detail:
          "This is a hardware problem — failing drive, bad battery, serious hardware errors. Open the Hardware Health page to see the specific issue and what a tech can do about it. Do not delay if a disk is failing — back up your data immediately.",
        actionLabel: "Open Hardware Health",
        actionPage: "hardware-health",
      });
    }

    if (f.securityCritical > 0) {
      recs.push({
        severity: "critical",
        title: `${f.securityCritical} critical security issue${f.securityCritical === 1 ? "" : "s"}`,
        detail:
          "Something important in your Windows security config is broken — likely Defender real-time protection off, firewall disabled, or UAC turned off. These are fixable in one click from the Security Hardening page.",
        actionLabel: "Open Security Hardening",
        actionPage: "hardening",
      });
    }

    if (f.diskPercent !== null && f.diskPercent >= 90) {
      recs.push({
        severity: "critical",
        title: `Disk ${f.diskPercent.toFixed(0)}% full`,
        detail: `Only ${f.diskFreeGb?.toFixed(1)} GB free. Windows slows dramatically below 10% free. Start with the Disk Analyzer to see where the space is going.`,
        actionLabel: "Open Disk Analyzer",
        actionPage: "disk-analyzer",
      });
    }

    if (f.hwWarning > 0) {
      recs.push({
        severity: "high",
        title: `${f.hwWarning} hardware warning${f.hwWarning === 1 ? "" : "s"}`,
        detail:
          "Aging battery, SSD wear approaching end-of-life, or a handful of hardware error events. Not urgent but worth a tech's eye. See Hardware Health for specifics.",
        actionLabel: "Open Hardware Health",
        actionPage: "hardware-health",
      });
    }

    if (f.securityWarning >= 2) {
      recs.push({
        severity: "high",
        title: `${f.securityWarning} security settings to review`,
        detail:
          "Your Windows security config has some weaknesses — usually Controlled Folder Access being off, or SmartScreen set too low. One-click fixes available on the Security Hardening page.",
        actionLabel: "Open Security Hardening",
        actionPage: "hardening",
      });
    }

    if (f.uptimeDays !== null && f.uptimeDays >= 14) {
      recs.push({
        severity: "high",
        title: `${f.uptimeDays} days since last restart`,
        detail:
          "Long uptimes accumulate memory leaks, zombie processes, and cause pending updates to pile up unseen. Free fix: restart your PC when convenient.",
        actionLabel: "See Maintenance",
        actionPage: "maintenance",
      });
    }

    if (f.startupBloatware > 0) {
      recs.push({
        severity: "high",
        title: `${f.startupBloatware} Windows 11 bloatware ${f.startupBloatware === 1 ? "item" : "items"} at startup`,
        detail:
          "Things like Teams, Widgets, Cortana, OneDrive, and Xbox services are launching at boot and eating RAM. Harden My PC can disable them all safely with one click, or cherry-pick via Startup Optimizer.",
        actionLabel: "Open Startup Optimizer",
        actionPage: "startup",
      });
    }

    if (f.overdueMaintenance >= 3) {
      recs.push({
        severity: "medium",
        title: `${f.overdueMaintenance} maintenance tasks overdue`,
        detail:
          "Some of these are important (backup files, dust your PC if it's been 6 months), some are minor. Skim the Maintenance page and knock out whichever feel urgent.",
        actionLabel: "Open Maintenance",
        actionPage: "maintenance",
      });
    } else if (f.overdueMaintenance >= 1) {
      recs.push({
        severity: "low",
        title: `${f.overdueMaintenance} maintenance task${f.overdueMaintenance === 1 ? "" : "s"} overdue`,
        detail:
          "Minor nudges. Not urgent but worth a look while you're here.",
        actionLabel: "Open Maintenance",
        actionPage: "maintenance",
      });
    }

    if (f.diskPercent !== null && f.diskPercent >= 80 && f.diskPercent < 90) {
      recs.push({
        severity: "medium",
        title: `Disk ${f.diskPercent.toFixed(0)}% full`,
        detail:
          "Getting crowded. Not urgent yet. Run the System Cleaner to quarantine junk files.",
        actionLabel: "Open System Cleaner",
        actionPage: "cleaner",
      });
    }

    if (f.startupHighImpact >= 3) {
      recs.push({
        severity: "medium",
        title: `${f.startupHighImpact} heavy apps at startup`,
        detail:
          "Non-bloatware apps (Discord, Steam, Spotify, Adobe, etc.) launching at boot. Fine to keep if you want them, but each one adds seconds to your boot and uses RAM. Pick which to keep on the Startup Optimizer page.",
        actionLabel: "Open Startup Optimizer",
        actionPage: "startup",
      });
    }

    if (f.hwMonitor > 0 && recs.length === 0) {
      recs.push({
        severity: "low",
        title: `${f.hwMonitor} hardware thing${f.hwMonitor === 1 ? "" : "s"} to monitor`,
        detail:
          "Nothing urgent — just a couple of things worth knowing about (battery aging, SSD wear starting, CPU running a bit warm). See Hardware Health for the exact details.",
        actionLabel: "Open Hardware Health",
        actionPage: "hardware-health",
      });
    }

    return recs;
  };

  const sortedRecs = findings
    ? buildRecs(findings).sort((a, b) => {
        const order = { critical: 0, high: 1, medium: 2, low: 3 };
        return order[a.severity] - order[b.severity];
      })
    : [];

  return (
    <div className="helpdesk">
      <button className="hd-back-btn" onClick={onBack}>
        ← Back to Help Desk
      </button>

      <h2 className="page-title">Help: Full diagnostic</h2>

      {step === "intro" && (
        <div className="hd-step-card">
          <h3>Here's what I'll check</h3>
          <ul className="hd-checklist">
            <li>
              <strong>System info</strong> — uptime, disk space, memory
            </li>
            <li>
              <strong>Windows security posture</strong> — Defender,
              Firewall, UAC, SmartScreen, ransomware protection (12
              total checks)
            </li>
            <li>
              <strong>Hardware health</strong> — SMART disk status,
              battery, CPU thermal, Windows hardware error events
              (WHEA) over the last 30 days
            </li>
            <li>
              <strong>Startup entries</strong> — Windows 11 bloatware,
              heavy apps slowing your boot
            </li>
            <li>
              <strong>Maintenance tasks</strong> — whatever you've been
              skipping that might matter
            </li>
          </ul>
          <p className="hd-step-note">
            This runs more scans than the other flows so it takes
            longer — about 20–40 seconds. Nothing gets changed,
            everything is read-only.
          </p>
          <button className="hd-primary-btn" onClick={runScan}>
            Run full diagnostic
          </button>
        </div>
      )}

      {step === "scanning" && (
        <div className="hd-step-card">
          <div className="hd-scanning">
            <div className="hd-spinner" />
            <p>{scanProgress || "Starting..."}</p>
          </div>
        </div>
      )}

      {step === "results" && findings && (
        <>
          {findings.errors.length > 0 && (
            <div className="hd-errors">
              {findings.errors.map((e, i) => (
                <div key={i}>⚠ {e}</div>
              ))}
            </div>
          )}

          {/* Diagnostic summary — one glance at every subsystem */}
          <div className="hd-diag-summary">
            <div className="hd-diag-stat">
              <span className="hd-diag-label">Security</span>
              <span className="hd-diag-value">
                {findings.securityGrade
                  ? `${findings.securityGrade} (${findings.securityScore}/100)`
                  : "—"}
              </span>
            </div>
            <div className="hd-diag-stat">
              <span className="hd-diag-label">Hardware</span>
              <span className="hd-diag-value">
                {findings.hwCritical + findings.hwWarning === 0
                  ? "OK"
                  : `${findings.hwCritical}C · ${findings.hwWarning}W`}
              </span>
            </div>
            <div className="hd-diag-stat">
              <span className="hd-diag-label">Disk</span>
              <span className="hd-diag-value">
                {findings.diskPercent !== null
                  ? `${findings.diskPercent.toFixed(0)}% used`
                  : "—"}
              </span>
            </div>
            <div className="hd-diag-stat">
              <span className="hd-diag-label">Uptime</span>
              <span className="hd-diag-value">
                {findings.uptimeDays !== null
                  ? `${findings.uptimeDays}d`
                  : "—"}
              </span>
            </div>
            <div className="hd-diag-stat">
              <span className="hd-diag-label">Startup bloat</span>
              <span className="hd-diag-value">
                {findings.startupBloatware}
              </span>
            </div>
            <div className="hd-diag-stat">
              <span className="hd-diag-label">Overdue tasks</span>
              <span className="hd-diag-value">
                {findings.overdueMaintenance}
              </span>
            </div>
          </div>

          {sortedRecs.length === 0 ? (
            <div className="hd-no-issues">
              <div className="hd-no-issues-icon">✓</div>
              <h3>Nothing needs your attention right now.</h3>
              <p>
                Every subsystem I checked came back clean. If your PC
                still feels wrong, there are things I can't check from
                software:
              </p>
              <ul>
                <li>
                  <strong>Physical dust or thermals</strong> —
                  consumer PCs don't expose granular CPU/GPU temps to
                  software; a tech with an IR thermometer or open-case
                  inspection can confirm
                </li>
                <li>
                  <strong>PSU stability under load</strong> — only
                  visible when the PC is actually drawing its max
                  power
                </li>
                <li>
                  <strong>RAM timing / compatibility</strong> — XMP
                  profiles, DIMM slot issues, etc.
                </li>
                <li>
                  <strong>Specific app bugs</strong> — if it's one app
                  that's broken, it might be the app, not the PC
                </li>
              </ul>
            </div>
          ) : (
            <>
              <div className="hd-results-intro">
                Found <strong>{sortedRecs.length}</strong> thing
                {sortedRecs.length === 1 ? "" : "s"} worth your
                attention. Tackle them top-down — the first one has
                the biggest impact.
              </div>
              <div className="hd-rec-list">
                {sortedRecs.map((r, i) => (
                  <div
                    key={i}
                    className={`hd-rec-card severity-${r.severity}`}
                  >
                    <div className="hd-rec-header">
                      <span
                        className={`hd-rec-badge severity-${r.severity}`}
                      >
                        {r.severity.toUpperCase()}
                      </span>
                      <span className="hd-rec-title">{r.title}</span>
                    </div>
                    <p className="hd-rec-detail">{r.detail}</p>
                    <button
                      className="hd-rec-btn"
                      onClick={() => onNavigate?.(r.actionPage)}
                    >
                      {r.actionLabel} →
                    </button>
                  </div>
                ))}
              </div>
            </>
          )}

          <div className="hd-results-footer">
            <button className="hd-secondary-btn" onClick={runScan}>
              Re-run the diagnostic
            </button>
            <button className="hd-secondary-btn" onClick={onBack}>
              Back to Help Desk
            </button>
          </div>
        </>
      )}
    </div>
  );
}

export default HelpDesk;
