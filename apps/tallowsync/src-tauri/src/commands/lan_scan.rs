//! Real LAN device discovery via ARP table + TCP probe.
//!
//! Instead of fake mDNS (which doesn't work without a real multicast implementation),
//! we read the OS ARP table to find devices that have recently communicated on the LAN,
//! then TCP-probe port 6881 to see if any are running Tallow.

use serde::Serialize;
use specta::Type;
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::time::Duration;


#[derive(Serialize, Clone, Type)]
pub struct LanDevice {
    pub ip: String,
    pub mac: String,
    pub hostname: String,
    pub is_tallowsync: bool,
    pub display_name: String,
    pub device_tag: String,
}

/// Discover real devices on the LAN by reading the ARP table
/// and probing for Tallow instances.
#[tauri::command]
#[specta::specta]
pub async fn lan_scan_real() -> Result<Vec<LanDevice>, String> {
    tokio::task::spawn_blocking(|| {
        let mut devices = Vec::new();

        // Step 1: Read ARP table from OS
        let arp_entries = read_arp_table()?;

        // Step 2: For each entry, check if it's a real device (not virtual)
        // and optionally probe for Tallow
        for (ip, mac) in &arp_entries {
            // Skip broadcast, multicast, and incomplete entries
            if mac == "ff-ff-ff-ff-ff-ff" || mac == "00-00-00-00-00-00" || mac.is_empty() {
                continue;
            }

            // Skip virtual adapter MACs (Hyper-V, Docker, VMware)
            if mac.starts_with("00-15-5d")    // Hyper-V
                || mac.starts_with("02-42")    // Docker
                || mac.starts_with("00-50-56") // VMware
                || mac.starts_with("08-00-27") // VirtualBox
            {
                continue;
            }

            // Only include devices that are actually reachable RIGHT NOW.
            // Quick TCP connect to common port (80ms timeout) or ICMP-like probe.
            if !is_host_alive(ip) {
                continue;
            }

            // Generate identity from IP
            let fp_raw = tallow_crypto::hash::blake3::hash(ip.as_bytes());
            let fp = fp_raw.iter().map(|b| format!("{:02x}", b)).collect::<String>();
            let fp_bytes: Vec<u8> = (0..4)
                .filter_map(|i| u8::from_str_radix(&fp[i*2..i*2+2], 16).ok())
                .collect();

            let tag_words: &[&str] = &[
                "amber","anvil","atlas","axle","badge","basil","beach","birch","blade","blaze",
                "bloom","bolt","bone","brass","brick","brisk","brook","cairn","cape","cargo",
                "cedar","chalk","chess","cliff","cloud","clove","coal","coast","cobra","comet",
                "coral","crane","creek","crown","crush","crypt","curve","dawn","delta","dew",
                "drift","dune","eagle","earth","ember","epoch","fable","fang","fern","fire",
                "fjord","flare","flint","flora","forge","frost","gale","gate","ghost","glade",
                "gleam","glint","globe","grain","grape","grass","grove","gust","halo","haven",
                "hawk","hazel","heath","helm","heron","hitch","holly","horizon","husk","ice",
                "ingot","iris","ivory","jade","jasper","jet","jewel","keel","kelp","knot",
                "lace","lake","larch","lark","latch","lava","leaf","light","lilac","lime",
            ];

            let adj: &[&str] = &[
                "crimson","silent","golden","velvet","cosmic","amber","arctic","azure",
                "bronze","copper","coral","crystal","dusty","ember","faded","frost",
            ];
            let noun: &[&str] = &[
                "falcon","cedar","river","wolf","hawk","orchid","panda","raven",
                "tiger","whale","eagle","lotus","otter","crane","maple","coral",
            ];

            let tag = fp_bytes.iter()
                .map(|b| tag_words[*b as usize % tag_words.len()])
                .collect::<Vec<_>>()
                .join("-");

            let adj_i = fp_bytes.first().copied().unwrap_or(0) as usize % adj.len();
            let noun_i = fp_bytes.get(1).copied().unwrap_or(0) as usize % noun.len();
            let display = format!("{} {}",
                capitalize(adj[adj_i]),
                capitalize(noun[noun_i]),
            );

            // Quick TCP probe on port 6881 to check for Tallow (50ms timeout)
            let is_ts = TcpStream::connect_timeout(
                &SocketAddr::new(ip.parse::<IpAddr>().unwrap_or(IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED)), 6881),
                Duration::from_millis(50),
            ).is_ok();

            // Try to resolve hostname via reverse DNS
            let hostname = resolve_hostname(ip);

            devices.push(LanDevice {
                ip: ip.clone(),
                mac: mac.clone(),
                hostname,
                is_tallowsync: is_ts,
                display_name: display,
                device_tag: tag,
            });
        }

        Ok(devices)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Run a command with no visible console window on Windows.
fn silent_command(cmd: &str, args: &[&str]) -> Result<std::process::Output, String> {
    let mut command = std::process::Command::new(cmd);
    command.args(args);
    // Hide the console window on Windows
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.output().map_err(|e| format!("{} failed: {}", cmd, e))
}

/// Read the OS ARP table. Returns (IP, MAC) pairs.
fn read_arp_table() -> Result<Vec<(String, String)>, String> {
    let output = if cfg!(target_os = "windows") {
        silent_command("arp", &["-a"])?
    } else {
        silent_command("arp", &["-n"])?
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut entries = Vec::new();

    for line in stdout.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();

        if cfg!(target_os = "windows") {
            // Windows format: "  192.168.1.1          aa-bb-cc-dd-ee-ff     dynamic"
            if parts.len() >= 3 {
                let ip = parts[0].trim();
                let mac = parts[1].trim();
                // Validate IP format
                if ip.parse::<std::net::Ipv4Addr>().is_ok() && mac.contains('-') {
                    entries.push((ip.to_string(), mac.to_lowercase()));
                }
            }
        } else {
            // Linux format: "? (192.168.1.1) at aa:bb:cc:dd:ee:ff [ether] on eth0"
            if parts.len() >= 4 && parts[2] == "at" {
                let ip = parts[1].trim_matches(|c| c == '(' || c == ')');
                let mac = parts[3];
                if ip.parse::<std::net::Ipv4Addr>().is_ok() && mac.contains(':') {
                    entries.push((ip.to_string(), mac.replace(':', "-").to_lowercase()));
                }
            }
        }
    }

    Ok(entries)
}

/// Try reverse DNS lookup for a hostname.
fn resolve_hostname(ip: &str) -> String {
    use std::net::ToSocketAddrs;
    // Try system reverse lookup via getnameinfo
    if let Ok(_addr) = format!("{}:0", ip).to_socket_addrs() {
        // This won't actually reverse-resolve on most systems without DNS
        // Fall back to NetBIOS name resolution on Windows
    }

    #[cfg(target_os = "windows")]
    {
        // Try nbtstat for NetBIOS name (hidden window)
        if let Ok(output) = silent_command("nbtstat", &["-A", ip]) {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let trimmed = line.trim();
                if trimmed.contains("<00>") && trimmed.contains("UNIQUE") {
                    if let Some(name) = trimmed.split_whitespace().next() {
                        if !name.is_empty() && name != ip {
                            return name.to_string();
                        }
                    }
                }
            }
        }
    }

    String::new()
}

/// Check if a host is alive by attempting TCP connect to common ports.
/// Tries port 445 (SMB), 80 (HTTP), 443 (HTTPS), 22 (SSH) with 80ms timeout.
/// If any port responds (connect OR refused), the host is alive.
fn is_host_alive(ip: &str) -> bool {
    let ports = [445, 80, 443, 22, 139, 8080];
    let addr: IpAddr = match ip.parse() {
        Ok(a) => a,
        Err(_) => return false,
    };
    for port in &ports {
        match TcpStream::connect_timeout(
            &SocketAddr::new(addr, *port),
            Duration::from_millis(80),
        ) {
            Ok(_) => return true,          // Port open — host alive
            Err(ref e) => {
                // "Connection refused" means host is alive but port is closed
                if e.kind() == std::io::ErrorKind::ConnectionRefused {
                    return true;
                }
                // Other errors (timeout, unreachable) — try next port
            }
        }
    }
    false
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
    }
}
