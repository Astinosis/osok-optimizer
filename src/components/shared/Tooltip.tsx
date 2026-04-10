import { ReactNode, useState } from "react";
import "./Tooltip.css";

// Tooltip — a small info bubble that appears on hover. Used to explain
// technical terms in plain English without cluttering the page.
//
// Usage:
//   <Tooltip text="User Account Control. When a program tries to make
//                   big changes to your PC, Windows asks 'are you sure?'
//                   This is that setting. You want it ON.">
//     <span>UAC</span>
//   </Tooltip>

interface TooltipProps {
  text: string;
  children: ReactNode;
  position?: "top" | "bottom" | "left" | "right";
}

export function Tooltip({ text, children, position = "top" }: TooltipProps) {
  const [visible, setVisible] = useState(false);

  return (
    <span
      className="tooltip-wrapper"
      onMouseEnter={() => setVisible(true)}
      onMouseLeave={() => setVisible(false)}
    >
      {children}
      {visible && (
        <span className={`tooltip-bubble tooltip-${position}`}>{text}</span>
      )}
    </span>
  );
}

// TechTerm — convenience wrapper that renders the term with a dotted
// underline and an info tooltip. Lookups a plain-English explanation
// from the shared dictionary below.
//
// Usage:
//   <TechTerm term="UAC" />
//   <TechTerm term="registry" display="Windows Registry" />

interface TechTermProps {
  term: string;
  display?: string;
}

export function TechTerm({ term, display }: TechTermProps) {
  const explanation = TECH_TERMS[term.toLowerCase()];
  const label = display ?? term;

  if (!explanation) {
    // Not in dictionary — render plain
    return <span>{label}</span>;
  }

  return (
    <Tooltip text={explanation}>
      <span className="tech-term">{label}</span>
    </Tooltip>
  );
}

// ── Shared dictionary of technical terms → plain-English explanations
//
// Every entry is written for a non-technical reader. No jargon used
// inside the explanation itself — if you need a term to explain a
// term, the explanation is wrong.

export const TECH_TERMS: Record<string, string> = {
  uac:
    "User Account Control. When a program tries to make big changes to your PC (install software, edit system files), Windows pops up 'Are you sure?' — that prompt is UAC. Disabling it lets any program do anything without asking. You want it ON.",

  smartscreen:
    "Windows SmartScreen. Checks downloads and apps against Microsoft's database and warns you if something is known malicious or brand new / unverified. Like caller ID for programs.",

  "controlled folder access":
    "Windows' built-in ransomware protection. Blocks unauthorized programs from editing files in your Documents, Pictures, etc. If a ransomware tries to encrypt your files, it gets blocked.",

  "real-time protection":
    "Windows Defender scanning every file as it's opened, downloaded, or executed — the thing that actually catches malware. If this is OFF, Defender isn't protecting you.",

  tpm:
    "Trusted Platform Module. A chip on your motherboard that stores encryption keys securely. Required for BitLocker and Windows 11.",

  bitlocker:
    "Full disk encryption built into Windows. Scrambles all data on your drive so it's unreadable without your password. Important if your PC is ever lost or stolen.",

  firewall:
    "A gatekeeper that blocks unwanted network connections. Windows Firewall is built in and free — you don't need a third-party one.",

  defender:
    "Windows Defender. Microsoft's built-in antivirus. It's actually very good and free. OSOK Sentinel works alongside it rather than replacing it.",

  pid:
    "Process ID. A number Windows assigns to every running program so it can tell them apart. If you don't know what it means, you don't need to — ignore it.",

  registry:
    "The Windows Registry. A giant configuration database where Windows and apps store settings. Shady 'registry cleaners' make money pretending it causes slowdowns — it doesn't. OSOK Sentinel only touches real broken entries.",

  "hkcu":
    "The part of the Windows Registry that stores settings for YOUR account only. Changes here don't affect other users on the PC.",

  "hklm":
    "The part of the Windows Registry that stores settings for the WHOLE PC. Changes here need administrator rights and affect every user.",

  telemetry:
    "Usage data Windows sends to Microsoft: which apps you open, what you search for, when you crash, etc. Microsoft says it's used to 'improve Windows'. You can limit how much gets sent.",

  bloatware:
    "Pre-installed apps you didn't ask for and don't use — Candy Crush, Xbox Game Bar, Cortana, etc. They start automatically, use RAM, and slow your boot time for no benefit.",

  startup:
    "Programs Windows launches automatically when you log in. The more of them, the longer your boot takes. Most don't need to auto-start.",

  persistence:
    "A malware technique for staying on your PC across reboots. Malware adds itself to the Startup list or Scheduled Tasks so it runs every time you turn your PC on.",

  sideloaded:
    "An app installed from somewhere other than the official store. Not automatically bad — but since nobody at the store reviewed it, there's more risk it's malicious.",

  "all_urls":
    "A browser permission that lets an extension read and change ANY website you visit. That includes your passwords, banking sites, private messages, everything. Extensions with this permission should be trusted sources only.",

  quarantine:
    "A safe holding area where 'deleted' files live for 30 days before being permanently removed. If you realize you need something back, you can restore it. Protects you from mistakes.",

  signature:
    "A digital stamp proving a file came from who it claims to. Signed programs were released by a real company that paid for a certificate. Unsigned programs — you don't know who made them.",

  lolbin:
    "Short for 'Living Off the Land Binary'. A legitimate Windows program (like PowerShell or regsvr32) that malware abuses to do sneaky things without dropping a new executable. Detecting these is one of the few reliable signs of an attack.",

  hosts: "A file on your PC that can override DNS — basically a way to force certain websites to point somewhere else. Legitimate uses are rare. If something added entries to it, it might be ad-blocking software or it might be malware hijacking your updates.",

  hash:
    "A short fingerprint of a file. If two files have the same hash (SHA-256), they're guaranteed to be byte-for-byte identical. If they differ, even by one bit, the hashes are wildly different.",

  "virus total":
    "A free website owned by Google that scans files against 70+ antivirus engines at once. If you're unsure about a file, its hash can be checked there. We only upload the hash, never the file itself.",

  virustotal:
    "A free website owned by Google that scans files against 70+ antivirus engines at once. If you're unsure about a file, its hash can be checked there. We only upload the hash, never the file itself.",

  dll:
    "A chunk of program code that multiple applications can share. Replacing a DLL with a malicious one is a classic attack technique. We never delete DLLs automatically.",

  msi:
    "A Windows installer package. Double-clicking it runs the Windows installer (msiexec.exe). We never touch MSI files.",

  wmi:
    "Windows Management Instrumentation. A built-in system for querying information about your PC (drives, processes, hardware). We use it read-only to check things like SMART status and driver lists.",

  smart:
    "Self-Monitoring, Analysis and Reporting Technology. Drives track their own health internally and report it via SMART. If SMART says a drive is failing, back up NOW — the drive can die at any moment.",

  whea:
    "Windows Hardware Error Architecture. Windows logs serious hardware errors (bad memory, bad CPU, PCIe issues) as WHEA events. A few per year is normal. Hundreds means something is actually failing.",

  loopback:
    "When a program talks to itself over the network (IP 127.0.0.1). Completely normal and safe. Doesn't leave your PC.",

  lan:
    "Local Area Network. Other devices on your home or office network. Not the public internet.",

  autoruns:
    "A generic term for things that run automatically at startup — registry Run keys, Task Scheduler tasks, startup folder shortcuts, Windows services. Malware loves hiding here.",
};
