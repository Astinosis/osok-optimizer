# OSOK Sentinel

**Open-source Windows security, hardening, and optimization — built for people who know fuck-all about PCs and don't want to get scammed.**

Runs on Windows (primary), with read-only fallbacks for macOS and Linux.
Built with Tauri v2, React, and Rust. Zero telemetry, zero accounts,
zero cloud anything. Everything stays on your machine.

## Free forever. Free means free.

OSOK Sentinel is **free for everyone**, no strings attached. No "Pro
upgrade" nag screens. No feature gating. No data selling. No affiliate
bloatware bundling. If you're comparing it to CCleaner / Malwarebytes /
Glary Utilities and wondering where the catch is — there isn't one.

**If you already support me through any of my other paid tiers, consider
this a thank-you.** You're making it possible to build tools like this
and keep them free for everyone. The least I can do is help protect your
PC properly in return.

---

## What this is (and isn't)

**OSOK Sentinel does not replace computer technicians.**

Hardware issues — failing drives, dead RAM, overheating, bad PSUs, broken
screens, dust/thermal paste, data recovery from physically damaged media —
still need a real tech with real tools and real hands. OSOK Sentinel is a
**software-only** tool and it will never pretend otherwise.

What it *does* replace is the **nickel-and-dime software work** that shady
techs charge $200 for: running CCleaner, removing browser hijackers,
disabling startup bloatware, toggling Windows Defender settings, checking
for malware, auditing browser extensions. All of that is 15 minutes of
work any user can do themselves — *if* they have a tool that's honest,
reversible, and doesn't brick their PC. This is that tool.

If OSOK Sentinel finds something it can't fix (failing disk SMART
attributes, hardware-level issues, BIOS problems, etc.), it will **tell
you exactly that** and recommend taking it to a trusted tech — not
fake a fix.

**Driver updates are handled by linking, not bundling.** Third-party
driver updater tools are how people end up with bricked GPUs and malware.
OSOK Sentinel identifies which drivers are outdated and links you to the
real vendor:

- **Microsoft drivers** → Windows Update (built-in, already trustworthy)
- **NVIDIA** → nvidia.com/Download
- **AMD** → amd.com/support
- **Intel** → Intel Driver & Support Assistant
- **Everything else** → the actual vendor's official support page

We never download, install, or touch driver binaries ourselves.

---

## Design principles

1. **Never intrusive.** Nothing runs without the user asking for it.
   Opening the app does nothing visible except paint the UI — no
   background scans, no PowerShell queries, no filesystem walks, no
   network calls, no flashing terminals. Every scan, analysis, and
   destructive action waits for an explicit button click. The **only**
   popup that ever interrupts the user is a warning about data that
   could be lost forever (e.g. "permanently delete these files?").
   Everything else is silent or visible-but-passive in the UI itself.
2. **Safety first.** Every destructive action is previewed, reversible,
   and logged. Files you "clean" go into quarantine for 30 days, not the
   trash. Registry changes are exported to .reg files before being made.
3. **Privacy absolute.** Zero telemetry. Zero accounts. Zero cloud sync.
   The only network calls are VirusTotal (your API key, your choice)
   and Windows Defender (built into Windows). Everything else is local.
4. **Novice-friendly by default.** Plain-English summaries and tooltips.
   Technical details hidden behind "Show details" buttons for people
   who want them. Every button answers "what happens if this goes wrong?"
5. **Actually works.** No placebo features. Every scan has a measurable
   or defensible outcome. No "registry cleaner removes 5000 entries for
   zero speed gain" snake oil.
6. **Honest about scope.** We're a *force-multiplier for Windows Defender*,
   not a replacement. We're a *software optimizer*, not a hardware fix.
   We're a *DIY tool*, not a replacement for good techs.

---

## Features

### Security

- **🛡 Harden My PC** — one-click orchestrator that runs security fixes,
  disables bloatware, and triggers a Defender scan. Shows you a full
  preview of every planned change and lets you uncheck things before
  applying. Everything is reversible.
- **🛡 Security Hardening** — scores your Windows security A–F. 12 checks
  covering Defender, Firewall, UAC, SmartScreen, Controlled Folder Access,
  BitLocker, and more. One-click fixes for each.
- **🎯 Threat Hunter** — detects unsigned binaries in user-writable
  directories, suspicious registry persistence (LOLBin patterns, encoded
  PowerShell), sketchy scheduled tasks, hosts file tampering, and DNS
  anomalies. VirusTotal integration for per-file hash lookups.
- **🌐 Network Monitor** — enumerates every active TCP connection and
  cross-references the owning process's signature + install location.
  Flags unsigned binaries from user dirs with active network activity as
  suspicious/malicious.
- **🧩 Browser Extensions** — audits Chrome, Edge, Brave, and Firefox
  profiles for risky extensions. Scores each by permission set and
  install source (store vs sideloaded).
- **🔰 Defender Center** — triggers Quick/Full/Offline scans, updates
  definitions, shows threat history — all without leaving the app.

### Optimization

- **🚀 Startup Optimizer** — scans registry Run keys, Task Scheduler,
  startup folders, and services. Detects Windows 11 bloatware with
  human-readable explanations. Toggle anything on/off (reversibly).
  Before/after boot time estimates.
- **🧹 System Cleaner** — safely removes temp files, browser cache, system
  logs, crash dumps, and thumbnails. **Files go to Quarantine for 30 days
  before being permanently deleted. Restore anything at any time.**
- **📦 Quarantine** — the safety net. Every file the cleaner moves out of
  the way lives here until you explicitly purge it or 30 days pass.
  Restore individual files or entire batches.
- **⚙ Process Manager** — CPU/memory view with kill controls.
- **📁 Large File Finder** — finds big files eating your disk with a
  configurable size threshold.

### Monitoring

- **📊 Dashboard** — live system gauges (CPU, memory, disk) plus the
  "Harden My PC" one-click panel.

---

## Tech Stack

- **Frontend**: React 18 + TypeScript + Vite 5
- **Backend**: Rust + Tauri v2
- **Cross-platform**: Windows (primary), macOS & Linux (best-effort)

---

## Development

```bash
npm install
npm run tauri dev
```

## Build Installer (local)

```bash
npm run tauri build
```

Outputs `.msi` and `.exe` installers to `src-tauri/target/release/bundle/`.

## Build Installer (GitHub Actions — no local toolchain needed)

A GitHub Actions workflow at `.github/workflows/build.yml` builds the
Windows installer automatically. You don't need to install Rust, Node,
or C++ Build Tools on your own machine.

**To trigger a build:**

- **Automatic**: every push to `main` or the feature branch triggers a build
- **Manual**: go to the repo's **Actions** tab → "Build Windows Installer" →
  click **Run workflow**

**To download the built installers:**

1. Go to the **Actions** tab on GitHub
2. Click the most recent successful workflow run
3. Scroll to the bottom — you'll see two downloadable artifacts:
   - `OSOK-Sentinel-MSI` (recommended — standard Windows installer)
   - `OSOK-Sentinel-Setup-EXE` (alternative NSIS installer)
4. Download whichever you prefer and double-click to install

**To cut a versioned Release:**

```bash
git tag v1.1.0
git push origin v1.1.0
```

The workflow detects the version tag and automatically creates a
GitHub Release with the installers attached, viewable at
`https://github.com/Astinosis/osok-optimizer/releases`.

**Note**: builds are unsigned, so Windows will show a SmartScreen
warning the first time users run the installer. They'll need to click
"More info" → "Run anyway". A code-signing certificate ($75-400/year)
removes this warning — planned for a future release.

## Running

**Run as Administrator on Windows** for full functionality. Without admin
rights, HKLM registry operations, service changes, and some hardening fixes
will fail gracefully with clear "Requires admin" messages.

## VirusTotal Integration

On first use of the Threat Hunter's VirusTotal lookup, the app will prompt
you for a free API key (register at https://www.virustotal.com/gui/my-apikey).
The key is stored locally in `%APPDATA%\osok-sentinel\config.json` and is
only ever sent to VirusTotal directly.

## Quarantine Storage

Cleaned files are stored at `%APPDATA%\osok-sentinel\quarantine\<YYYY-MM-DD>\`
with a master index at `%APPDATA%\osok-sentinel\quarantine\index.json`.
Auto-purge runs against the 30-day retention window. Manual purge / restore
available at any time from the Quarantine page.

## License

MIT — use it, fork it, audit it.
