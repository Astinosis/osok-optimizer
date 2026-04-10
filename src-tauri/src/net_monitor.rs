// Network Monitor — enumerates active TCP connections and cross-references
// each with the owning process's digital signature and install location
// to flag potentially malicious network activity.
//
// Detection logic:
//   - Unsigned + user-writable dir + active connection  = Suspicious
//   - Unsigned + user-writable dir + known bad port     = Malicious
//   - Unsigned + system dir + connection                = Watch
//   - Signed + established                              = Clean
//   - Anything listening on uncommon external port      = Watch
//
// All operations are READ-ONLY. No connections are killed unless the
// user explicitly triggers a kill on the owning process.

use serde::{Deserialize, Serialize};
#[cfg(target_os = "windows")]
use std::collections::HashMap;
use std::net::IpAddr;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ConnectionThreat {
    Clean,
    Watch,
    Suspicious,
    Malicious,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConnection {
    pub id: String,
    pub protocol: String,
    pub local_address: String,
    pub local_port: u16,
    pub remote_address: String,
    pub remote_port: u16,
    pub state: String,
    pub pid: u32,
    pub process_name: String,
    pub process_path: Option<String>,
    pub is_signed: Option<bool>,
    pub in_user_writable_dir: bool,
    pub remote_is_private: bool,
    pub remote_is_loopback: bool,
    pub threat_level: ConnectionThreat,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetScanResult {
    pub scanned_at: String,
    pub total_connections: usize,
    pub established_count: usize,
    pub listening_count: usize,
    pub clean_count: usize,
    pub watch_count: usize,
    pub suspicious_count: usize,
    pub malicious_count: usize,
    pub connections: Vec<NetworkConnection>,
}

// Ports commonly abused by malware / RATs (not exhaustive, but high-signal)
const SUSPICIOUS_REMOTE_PORTS: &[u16] = &[
    4444,  // Metasploit default
    5555,  // Android Debug Bridge (can be abused remotely)
    6666,  // IRC, often C2
    6667,  // IRC
    6697,  // IRC SSL
    7777,  // Various RATs
    8080,  // Common HTTP alt, sometimes C2
    8443,  // Common HTTPS alt
    9999,  // Various RATs
    12345, // NetBus
    31337, // Back Orifice
    54321, // Back Orifice 2k
];

pub fn scan_network_connections() -> NetScanResult {
    let connections: Vec<NetworkConnection> = {
        #[cfg(target_os = "windows")]
        {
            enumerate_windows_connections()
        }
        #[cfg(not(target_os = "windows"))]
        {
            enumerate_unix_connections()
        }
    };

    let scanned_at = chrono::Local::now()
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();

    let total_connections = connections.len();
    let established_count = connections.iter().filter(|c| c.state == "Established").count();
    let listening_count = connections.iter().filter(|c| c.state == "Listen").count();
    let clean_count = connections
        .iter()
        .filter(|c| c.threat_level == ConnectionThreat::Clean)
        .count();
    let watch_count = connections
        .iter()
        .filter(|c| c.threat_level == ConnectionThreat::Watch)
        .count();
    let suspicious_count = connections
        .iter()
        .filter(|c| c.threat_level == ConnectionThreat::Suspicious)
        .count();
    let malicious_count = connections
        .iter()
        .filter(|c| c.threat_level == ConnectionThreat::Malicious)
        .count();

    NetScanResult {
        scanned_at,
        total_connections,
        established_count,
        listening_count,
        clean_count,
        watch_count,
        suspicious_count,
        malicious_count,
        connections,
    }
}

// ── Platform: Windows ─────────────────────────────────────────────

#[cfg(target_os = "windows")]
fn enumerate_windows_connections() -> Vec<NetworkConnection> {
    // Use Get-NetTCPConnection for a clean, structured TCP list. We join
    // with Get-Process to get the owning process name and path in one
    // PowerShell call so we don't shell out once per connection.
    let script = r#"
        $procs = @{}
        Get-Process | ForEach-Object {
            try {
                $procs[$_.Id] = @{
                    Name = $_.ProcessName
                    Path = $_.Path
                }
            } catch {}
        }
        Get-NetTCPConnection | ForEach-Object {
            $p = $procs[[int]$_.OwningProcess]
            [PSCustomObject]@{
                LocalAddress = $_.LocalAddress
                LocalPort = $_.LocalPort
                RemoteAddress = $_.RemoteAddress
                RemotePort = $_.RemotePort
                State = $_.State.ToString()
                PID = $_.OwningProcess
                ProcessName = if ($p) { $p.Name } else { 'Unknown' }
                ProcessPath = if ($p) { $p.Path } else { $null }
            }
        } | ConvertTo-Json -Compress -Depth 3
    "#;

    let output = crate::shell::hidden_command("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", script])
        .output();

    let Ok(output) = output else {
        return Vec::new();
    };

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if stdout.is_empty() {
        return Vec::new();
    }

    // Handle both array and single-object JSON output
    let json_str = if stdout.starts_with('[') {
        stdout
    } else {
        format!("[{}]", stdout)
    };

    let raw: Vec<serde_json::Value> = match serde_json::from_str(&json_str) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };

    // First pass: collect unique process paths so we check signatures
    // and location exactly once per binary (can be 100+ connections).
    let mut unique_paths: Vec<String> = raw
        .iter()
        .filter_map(|v| v["ProcessPath"].as_str().map(String::from))
        .collect();
    unique_paths.sort();
    unique_paths.dedup();

    let mut signature_cache: HashMap<String, Option<bool>> = HashMap::new();
    let mut writable_cache: HashMap<String, bool> = HashMap::new();

    for path in &unique_paths {
        signature_cache.insert(path.clone(), check_signature(path));
        writable_cache.insert(path.clone(), is_user_writable_location(path));
    }

    let mut connections = Vec::new();
    for (idx, item) in raw.iter().enumerate() {
        let local_address = item["LocalAddress"]
            .as_str()
            .unwrap_or("0.0.0.0")
            .to_string();
        let local_port = item["LocalPort"].as_u64().unwrap_or(0) as u16;
        let remote_address = item["RemoteAddress"]
            .as_str()
            .unwrap_or("0.0.0.0")
            .to_string();
        let remote_port = item["RemotePort"].as_u64().unwrap_or(0) as u16;
        let state = item["State"].as_str().unwrap_or("Unknown").to_string();
        let pid = item["PID"].as_u64().unwrap_or(0) as u32;
        let process_name = item["ProcessName"].as_str().unwrap_or("Unknown").to_string();
        let process_path = item["ProcessPath"].as_str().map(String::from);

        let (is_signed, in_user_writable_dir) = match &process_path {
            Some(p) => (
                signature_cache.get(p).copied().unwrap_or(None),
                writable_cache.get(p).copied().unwrap_or(false),
            ),
            None => (None, false),
        };

        let remote_is_private = is_private_ip(&remote_address);
        let remote_is_loopback = is_loopback_ip(&remote_address);

        let (threat_level, reasons) = score_connection(
            &state,
            remote_port,
            &remote_address,
            is_signed,
            in_user_writable_dir,
            remote_is_loopback,
            remote_is_private,
        );

        connections.push(NetworkConnection {
            id: format!("conn_{}", idx),
            protocol: "TCP".to_string(),
            local_address,
            local_port,
            remote_address,
            remote_port,
            state,
            pid,
            process_name,
            process_path,
            is_signed,
            in_user_writable_dir,
            remote_is_private,
            remote_is_loopback,
            threat_level,
            reasons,
        });
    }

    // Sort: malicious → suspicious → watch → clean, then by process name
    connections.sort_by(|a, b| {
        threat_order(&a.threat_level)
            .cmp(&threat_order(&b.threat_level))
            .then(a.process_name.cmp(&b.process_name))
    });

    connections
}

#[cfg(target_os = "windows")]
fn check_signature(path: &str) -> Option<bool> {
    let script = format!(
        "(Get-AuthenticodeSignature -LiteralPath '{}' -ErrorAction SilentlyContinue).Status",
        path.replace('\'', "''")
    );
    let output = crate::shell::hidden_command("powershell")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let status = String::from_utf8_lossy(&output.stdout).trim().to_string();
    match status.as_str() {
        "Valid" => Some(true),
        "NotSigned" | "HashMismatch" | "NotTrusted" | "UnknownError" => Some(false),
        "" => None,
        _ => None,
    }
}

// ── Platform: Unix fallback ───────────────────────────────────────

#[cfg(not(target_os = "windows"))]
fn enumerate_unix_connections() -> Vec<NetworkConnection> {
    // Use `ss` if available (Linux). macOS has `lsof -i -n -P` but format is
    // very different — for now we keep the main behavior on Windows and
    // return a minimal list on Unix.
    let output = std::process::Command::new("ss")
        .args(["-tnp"])
        .output();

    let Ok(output) = output else {
        return Vec::new();
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut connections = Vec::new();

    // ss -tnp output:
    //   State  Recv-Q  Send-Q  LocalAddress:Port  PeerAddress:Port  Process
    for (idx, line) in stdout.lines().skip(1).enumerate() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 5 {
            continue;
        }
        let state = fields[0].to_string();
        let local = fields[3];
        let peer = fields[4];

        let (local_address, local_port) = parse_addr_port(local);
        let (remote_address, remote_port) = parse_addr_port(peer);

        let remote_is_private = is_private_ip(&remote_address);
        let remote_is_loopback = is_loopback_ip(&remote_address);

        let (threat_level, reasons) = score_connection(
            &state,
            remote_port,
            &remote_address,
            None,
            false,
            remote_is_loopback,
            remote_is_private,
        );

        connections.push(NetworkConnection {
            id: format!("conn_{}", idx),
            protocol: "TCP".to_string(),
            local_address,
            local_port,
            remote_address,
            remote_port,
            state,
            pid: 0,
            process_name: "Unknown".to_string(),
            process_path: None,
            is_signed: None,
            in_user_writable_dir: false,
            remote_is_private,
            remote_is_loopback,
            threat_level,
            reasons,
        });
    }

    connections
}

#[cfg(not(target_os = "windows"))]
fn parse_addr_port(s: &str) -> (String, u16) {
    // Handles "1.2.3.4:443" and "[::1]:80"
    if let Some(idx) = s.rfind(':') {
        let addr = s[..idx].trim_start_matches('[').trim_end_matches(']').to_string();
        let port: u16 = s[idx + 1..].parse().unwrap_or(0);
        (addr, port)
    } else {
        (s.to_string(), 0)
    }
}

// ── Scoring logic ─────────────────────────────────────────────────

fn score_connection(
    state: &str,
    remote_port: u16,
    remote_address: &str,
    is_signed: Option<bool>,
    in_user_writable_dir: bool,
    remote_is_loopback: bool,
    remote_is_private: bool,
) -> (ConnectionThreat, Vec<String>) {
    let mut reasons: Vec<String> = Vec::new();

    // Loopback connections are almost always safe
    if remote_is_loopback {
        return (ConnectionThreat::Clean, vec!["Loopback connection".to_string()]);
    }

    // Listen sockets without active peers
    if state == "Listen" && (remote_address == "0.0.0.0" || remote_address == "::") {
        if is_signed == Some(false) && in_user_writable_dir {
            reasons.push("Unsigned binary listening on all interfaces".to_string());
            return (ConnectionThreat::Suspicious, reasons);
        }
        return (ConnectionThreat::Clean, vec!["Listening locally".to_string()]);
    }

    let is_unsigned = matches!(is_signed, Some(false));
    let is_bad_port = SUSPICIOUS_REMOTE_PORTS.contains(&remote_port);

    // Highest signal: unsigned binary from user dir on bad port
    if is_unsigned && in_user_writable_dir && is_bad_port {
        reasons.push("Unsigned binary from user-writable dir".to_string());
        reasons.push(format!("Connecting to suspicious port {}", remote_port));
        return (ConnectionThreat::Malicious, reasons);
    }

    // Unsigned + user dir + any established connection
    if is_unsigned && in_user_writable_dir && state == "Established" {
        reasons.push("Unsigned binary from user-writable directory".to_string());
        reasons.push(format!(
            "Active connection to {}:{}",
            remote_address, remote_port
        ));
        return (ConnectionThreat::Suspicious, reasons);
    }

    // Any process on a bad port
    if is_bad_port {
        reasons.push(format!("Non-standard port {} commonly abused by malware", remote_port));
        return (ConnectionThreat::Watch, reasons);
    }

    // Unsigned binary making any connection (but from a system dir or unknown)
    if is_unsigned && state == "Established" {
        reasons.push("Unsigned binary with active network connection".to_string());
        return (ConnectionThreat::Watch, reasons);
    }

    // Private LAN connection outbound
    if remote_is_private && state == "Established" {
        reasons.push(format!("LAN connection to {}", remote_address));
        return (ConnectionThreat::Clean, reasons);
    }

    // Everything else: assume clean
    if state == "Established" {
        reasons.push("Signed or system binary".to_string());
    }
    (ConnectionThreat::Clean, reasons)
}

#[cfg(target_os = "windows")]
fn threat_order(t: &ConnectionThreat) -> u8 {
    match t {
        ConnectionThreat::Malicious => 0,
        ConnectionThreat::Suspicious => 1,
        ConnectionThreat::Watch => 2,
        ConnectionThreat::Clean => 3,
    }
}

// ── Helpers: IP classification & path checks ─────────────────────

fn is_loopback_ip(ip: &str) -> bool {
    if let Ok(addr) = ip.parse::<IpAddr>() {
        return addr.is_loopback();
    }
    false
}

fn is_private_ip(ip: &str) -> bool {
    match ip.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => {
            v4.is_private()
                || v4.is_link_local()
                || v4.octets()[0] == 169 && v4.octets()[1] == 254
        }
        Ok(IpAddr::V6(v6)) => {
            // fc00::/7 (unique local) or fe80::/10 (link-local)
            let seg = v6.segments()[0];
            (seg & 0xfe00) == 0xfc00 || (seg & 0xffc0) == 0xfe80
        }
        Err(_) => false,
    }
}

#[cfg(target_os = "windows")]
fn is_user_writable_location(path: &str) -> bool {
    let lower = path.to_lowercase().replace('/', "\\");

    let writable_patterns = [
        "\\appdata\\local\\temp",
        "\\appdata\\roaming",
        "\\appdata\\local",
        "\\temp\\",
        "\\downloads\\",
        "\\users\\public\\",
        "\\programdata\\",
        "\\tmp\\",
    ];

    writable_patterns.iter().any(|p| lower.contains(p))
}
