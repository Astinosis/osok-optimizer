# OSOK Sentinel

Security, hardening, and optimization suite for Windows (also runs on macOS & Linux).

Built with Tauri v2, React, and Rust. Designed to work *alongside* Windows Defender,
not replace it — hunts threats, hardens your system, and keeps it fast.

## Features

- **Dashboard** - Live system gauges for CPU, memory, and disk usage
- **Security Hardening** - One-click status check and fixes for Windows Defender, Firewall,
  UAC, SmartScreen, and Controlled Folder Access
- **Threat Hunter** - Detects unsigned binaries in user-writable locations, suspicious
  scheduled tasks, sketchy persistence entries, hosts file tampering, and scans files
  against VirusTotal
- **Defender Center** - Trigger Quick/Full/Offline scans, view threat history, update definitions
- **Startup Optimizer** - Scan registry, Task Scheduler, and startup folders; toggle items on/off;
  detect Windows 11 bloatware; before/after boot time estimates
- **System Cleaner** - Scan and clean temp files, browser cache, logs, crash dumps, thumbnails
- **Process Manager** - View running processes with CPU/memory usage, kill processes
- **Large File Finder** - Find large files on your system with configurable size filters

## Tech Stack

- **Frontend**: React 18 + TypeScript + Vite 5
- **Backend**: Rust + Tauri v2
- **Cross-platform**: Windows (primary), macOS, Linux

## Development

```bash
npm install
npm run tauri dev
```

## Build Installer

```bash
npm run tauri build
```

Outputs `.msi` and `.exe` installers to `src-tauri/target/release/bundle/`.

## Running

**Run as Administrator** on Windows for full functionality. Without admin rights,
HKLM registry operations, service changes, and some hardening fixes will fail gracefully.

## VirusTotal Integration

On first use of the Threat Hunter's VirusTotal lookup, the app will prompt you for
a free API key (register at https://www.virustotal.com/gui/my-apikey). The key is
stored locally in `%APPDATA%\osok-sentinel\config.json` and never leaves your machine.
