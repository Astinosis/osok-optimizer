# OSOK Optimizer

System optimization tool built with Tauri v2, React, and Rust.

## Features

- **Dashboard** - Live system gauges for CPU, memory, and disk usage
- **Startup Optimizer** - Scan registry, Task Scheduler, and startup folders; toggle items on/off; detect Windows 11 bloatware; before/after boot time estimates
- **System Cleaner** - Scan and clean temp files, browser cache, logs, crash dumps, thumbnails
- **Process Manager** - View running processes with CPU/memory usage, kill processes, view startup items
- **Large File Finder** - Find large files on your system with configurable size filters

## Tech Stack

- **Frontend**: React 18 + TypeScript + Vite 5
- **Backend**: Rust + Tauri v2
- **Cross-platform**: Windows, macOS, Linux

## Development

```bash
npm install
npm run tauri dev
```

## Build

```bash
npm run tauri build
```
