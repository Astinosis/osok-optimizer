import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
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
          className="hd-flow-card disabled-flow"
          onClick={() => setActiveFlow("obs")}
          disabled
        >
          <div className="hd-flow-icon">🎥</div>
          <div className="hd-flow-text">
            <h3>Streaming or recording isn't working</h3>
            <p>
              OBS crashes, NVENC errors, dropped frames, GPU not
              detected. <em>(Coming soon)</em>
            </p>
          </div>
        </button>

        <button
          className="hd-flow-card disabled-flow"
          onClick={() => setActiveFlow("diagnostic")}
          disabled
        >
          <div className="hd-flow-icon">🔍</div>
          <div className="hd-flow-text">
            <h3>Something feels off but I don't know what</h3>
            <p>
              Run a general diagnostic that checks the most important
              things across your PC. <em>(Coming soon)</em>
            </p>
          </div>
        </button>
      </div>

      <div className="hd-footer-note">
        This page is in active development — more flows are being
        added. For now, pick <strong>"My computer feels slow"</strong>{" "}
        to see how it works.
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

export default HelpDesk;
