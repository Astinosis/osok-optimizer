import "./About.css";

function About() {
  return (
    <div className="about">
      <h2 className="page-title">About OSOK Sentinel</h2>

      {/* Hero banner */}
      <div className="about-hero">
        <div className="about-hero-icon">🛡</div>
        <div className="about-hero-text">
          <h1>OSOK Sentinel</h1>
          <p className="about-tagline">
            Security, hardening, and optimization for people who know
            fuck-all about PCs and don't want to get scammed.
          </p>
        </div>
      </div>

      {/* Free forever card */}
      <div className="about-card highlight">
        <h3>🔓 Free Forever. Free Means Free.</h3>
        <p>
          OSOK Sentinel is <strong>free for everyone</strong>, no strings
          attached. There are no "Pro upgrade" nag screens, no feature
          gating, no data selling, no affiliate bloatware bundling. If
          you're comparing this to CCleaner, Malwarebytes, or Glary
          Utilities and wondering where the catch is — there isn't one.
        </p>
        <p className="highlight-text">
          <strong>If you already support me through any of my paid tiers,
          consider this a thank-you.</strong> You're making it possible to
          build tools like this and keep them free for everyone. The least
          I can do is help protect your PC properly in return.
        </p>
      </div>

      {/* What this is */}
      <div className="about-card">
        <h3>🎯 What This Is (And Isn't)</h3>
        <p>
          <strong>OSOK Sentinel does not replace computer technicians.</strong>{" "}
          Hardware issues — failing drives, dead RAM, overheating, bad
          PSUs, broken screens, dust, thermal paste, data recovery from
          physically damaged drives — still need a real tech with real
          tools and real hands. This is a <strong>software-only</strong>{" "}
          tool and it will never pretend otherwise.
        </p>
        <p>
          What it <em>does</em> replace is the{" "}
          <strong>nickel-and-dime software work</strong> that shady techs
          charge $200 for: running CCleaner, removing browser hijackers,
          disabling startup bloatware, toggling Windows Defender settings,
          checking for malware, auditing browser extensions, finding
          duplicates, clearing dead registry entries. All of that is 15
          minutes of work any user can do themselves — <em>if</em> they
          have a tool that's honest, reversible, and doesn't brick their
          PC. This is that tool.
        </p>
        <p>
          If OSOK Sentinel finds something it can't fix (failing disk
          SMART attributes, hardware-level issues, BIOS problems), it will
          tell you exactly that and recommend taking it to a trusted tech
          — not fake a fix.
        </p>
      </div>

      {/* Privacy */}
      <div className="about-card">
        <h3>🔒 Privacy Absolute</h3>
        <ul>
          <li>
            <strong>Zero telemetry.</strong> Not "anonymous analytics."
            None. The app does not phone home. Ever.
          </li>
          <li>
            <strong>Zero accounts.</strong> No login, no registration, no
            cloud sync, no subscription checks.
          </li>
          <li>
            <strong>Zero network calls</strong> except:
            (1) VirusTotal — only when you explicitly scan a file, using
            your own API key; (2) Windows Defender — uses Microsoft's
            built-in update channel which was already running before this
            tool installed.
          </li>
          <li>
            <strong>Everything stays local.</strong> Your data lives at{" "}
            <code>%APPDATA%\osok-sentinel\</code> on your machine and
            nowhere else.
          </li>
          <li>
            <strong>Open source.</strong> Every line of code is auditable.
            If we're lying about any of the above, anyone can catch it.
          </li>
        </ul>
      </div>

      {/* Design principles */}
      <div className="about-card">
        <h3>⚙ Design Principles</h3>
        <ol>
          <li>
            <strong>Safety first.</strong> Every destructive action is
            previewed, reversible, and logged. Files you "clean" go to
            Quarantine for 30 days, not the trash. Registry changes are
            exported to <code>.reg</code> files before being made.
          </li>
          <li>
            <strong>Novice-friendly by default.</strong> Plain-English
            summaries. Every button answers "what happens if this goes
            wrong?"
          </li>
          <li>
            <strong>Actually works.</strong> No placebo features, no
            snake-oil registry cleaning, no "speed boost" that rearranges
            the taskbar. Every scan has a measurable outcome.
          </li>
          <li>
            <strong>Honest about scope.</strong> A force-multiplier for
            Windows Defender, not a replacement. A software optimizer,
            not a hardware fix. A DIY tool, not a replacement for good
            techs.
          </li>
          <li>
            <strong>Driver updates by linking, not bundling.</strong>{" "}
            Identifies outdated drivers, then deep-links to the real
            vendor (Microsoft Update, NVIDIA.com, AMD.com, Intel, etc.).
            We never download or install driver binaries ourselves.
            Third-party driver updaters are how people end up with
            bricked GPUs.
          </li>
        </ol>
      </div>

      {/* What's inside */}
      <div className="about-card">
        <h3>📦 What's Inside</h3>
        <div className="feature-grid">
          <div className="feature-group">
            <h4>Security</h4>
            <ul>
              <li>🛡 Harden My PC (one-click orchestrator)</li>
              <li>🛡 Security Hardening (12 checks, one-click fixes)</li>
              <li>🎯 Threat Hunter (persistence + unsigned binary detection)</li>
              <li>🌐 Network Monitor (connection × signature cross-ref)</li>
              <li>🧩 Browser Extension Audit</li>
              <li>🔰 Defender Center</li>
            </ul>
          </div>
          <div className="feature-group">
            <h4>Upkeep</h4>
            <ul>
              <li>🔧 Maintenance reminders (physical + digital)</li>
              <li>🚀 Startup Optimizer</li>
              <li>🧹 System Cleaner (with quarantine)</li>
              <li>🍪 Browser Data Cleaner</li>
              <li>🗂 Registry Cleaner (dead uninstalls only)</li>
              <li>📑 Duplicate Finder</li>
              <li>💾 Disk Space Analyzer</li>
              <li>📦 Quarantine (30-day undo for everything)</li>
            </ul>
          </div>
        </div>
      </div>

      {/* Version + credits */}
      <div className="about-card muted">
        <p>
          <strong>OSOK Sentinel</strong> · Built with Tauri v2, React,
          and Rust · <a href="https://github.com/Astinosis/osok-optimizer" target="_blank" rel="noopener noreferrer">GitHub</a>
        </p>
        <p className="license">
          MIT License — use it, fork it, audit it, share it.
        </p>
      </div>
    </div>
  );
}

export default About;
