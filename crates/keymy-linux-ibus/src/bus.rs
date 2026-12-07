//! IBus D-Bus socket discovery via local environment and XDG IBus bus metadata.
//! Strictly local AF_UNIX IPC — zero network sockets.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq, Eq)]
struct BusEntry {
    address: String,
    daemon_pid: Option<u32>,
    file_name: String,
    modified: SystemTime,
}

fn is_local_unix_address(addr: &str) -> bool {
    addr.trim().starts_with("unix:")
}

fn ibus_bus_dir() -> Option<PathBuf> {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        let trimmed = xdg.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed).join("ibus/bus"));
        }
    }
    let home = env::var("HOME").ok()?;
    let trimmed = home.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(PathBuf::from(trimmed).join(".config/ibus/bus"))
}

fn parse_bus_file(contents: &str) -> Option<(String, Option<u32>)> {
    let mut address = None;
    let mut pid = None;
    for line in contents.lines() {
        let trimmed = line.trim();
        if let Some(addr) = trimmed.strip_prefix("IBUS_ADDRESS=") {
            let cleaned = addr.trim().trim_matches('\'').trim_matches('"');
            if is_local_unix_address(cleaned) {
                address = Some(cleaned.to_string());
            }
        } else if let Some(raw_pid) = trimmed.strip_prefix("IBUS_DAEMON_PID=") {
            let cleaned = raw_pid.trim().trim_matches('\'').trim_matches('"');
            pid = cleaned.parse::<u32>().ok();
        }
    }
    address.map(|addr| (addr, pid))
}

fn is_pid_alive(pid: u32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

fn display_match_score(
    file_name: &str,
    wayland_display: Option<&str>,
    x11_display: Option<&str>,
) -> u8 {
    if let Some(wd) = wayland_display {
        let wd = wd.trim();
        if !wd.is_empty() && (file_name.contains(wd) || file_name.contains("unix-wayland")) {
            return 3;
        }
    }
    if let Some(disp) = x11_display {
        // e.g. ":0" or ":1.0" -> match "-0" or "unix-0"
        if let Some(num) = disp
            .trim()
            .rsplit(':')
            .next()
            .and_then(|s| s.split('.').next())
        {
            if !num.is_empty()
                && (file_name.ends_with(&format!("-{num}"))
                    || file_name.contains(&format!("unix-{num}")))
            {
                return 2;
            }
        }
    }
    1
}

fn select_best_bus_address(
    entries: Vec<BusEntry>,
    wayland_display: Option<&str>,
    x11_display: Option<&str>,
    pid_check: impl Fn(u32) -> bool,
) -> Option<String> {
    let mut live: Vec<BusEntry> = entries
        .into_iter()
        .filter(|e| e.daemon_pid.map(&pid_check).unwrap_or(true))
        .collect();

    live.sort_by(|a, b| {
        let sa = display_match_score(&a.file_name, wayland_display, x11_display);
        let sb = display_match_score(&b.file_name, wayland_display, x11_display);
        sb.cmp(&sa).then_with(|| b.modified.cmp(&a.modified))
    });

    live.into_iter().next().map(|e| e.address)
}

/// Discovers the running `ibus-daemon` private D-Bus socket address.
pub fn discover_ibus_address() -> Result<String, String> {
    if let Ok(addr) = env::var("IBUS_ADDRESS") {
        let cleaned = addr.trim();
        if is_local_unix_address(cleaned) {
            return Ok(cleaned.to_string());
        }
    }

    // Standard IBus CLI prints the local unix:abstract=... or unix:path=... socket path.
    if let Ok(output) = Command::new("ibus").arg("address").output() {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if is_local_unix_address(&stdout) {
                return Ok(stdout);
            }
        }
    }

    // Fallback: inspect $XDG_CONFIG_HOME/ibus/bus/* or ~/.config/ibus/bus/* matching active session.
    let bus_dir = ibus_bus_dir().ok_or_else(|| {
        "Neither XDG_CONFIG_HOME nor HOME is set; cannot locate IBus socket".to_string()
    })?;

    let mut candidates = Vec::new();
    if let Ok(entries) = fs::read_dir(&bus_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Ok(contents) = fs::read_to_string(&path) else {
                continue;
            };
            if let Some((address, daemon_pid)) = parse_bus_file(&contents) {
                let modified = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                let file_name = entry.file_name().to_string_lossy().into_owned();
                candidates.push(BusEntry {
                    address,
                    daemon_pid,
                    file_name,
                    modified,
                });
            }
        }
    }

    let wayland_display = env::var("WAYLAND_DISPLAY").ok();
    let x11_display = env::var("DISPLAY").ok();
    if let Some(addr) = select_best_bus_address(
        candidates,
        wayland_display.as_deref(),
        x11_display.as_deref(),
        is_pid_alive,
    ) {
        return Ok(addr);
    }

    Err("Could not locate IBus daemon AF_UNIX D-Bus address (is `ibus-daemon` running?)".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn parses_ibus_bus_file_and_ignores_non_unix_addresses() {
        let valid = "\
# This file is created by ibus-daemon
IBUS_ADDRESS=unix:abstract=/home/user/.cache/ibus/dbus-abc123,guid=1234
IBUS_DAEMON_PID=4242
";
        assert_eq!(
            parse_bus_file(valid),
            Some((
                "unix:abstract=/home/user/.cache/ibus/dbus-abc123,guid=1234".to_string(),
                Some(4242)
            ))
        );

        let quoted = "IBUS_ADDRESS='unix:path=/run/user/1000/ibus/dbus-xyz'\nIBUS_DAEMON_PID=99\n";
        assert_eq!(
            parse_bus_file(quoted),
            Some((
                "unix:path=/run/user/1000/ibus/dbus-xyz".to_string(),
                Some(99)
            ))
        );

        let tcp_rejected = "IBUS_ADDRESS=tcp:host=127.0.0.1,port=1234\nIBUS_DAEMON_PID=1\n";
        assert_eq!(parse_bus_file(tcp_rejected), None);
    }

    #[test]
    fn prefers_live_pid_and_matching_session_bus_entry() {
        let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(100);
        let t1 = SystemTime::UNIX_EPOCH + Duration::from_secs(200);
        let entries = vec![
            BusEntry {
                address: "unix:path=/tmp/stale".to_string(),
                daemon_pid: Some(111),
                file_name: "machine-unix-wayland-0".to_string(),
                modified: t1,
            },
            BusEntry {
                address: "unix:path=/tmp/x11".to_string(),
                daemon_pid: Some(222),
                file_name: "machine-unix-0".to_string(),
                modified: t1,
            },
            BusEntry {
                address: "unix:path=/tmp/wayland".to_string(),
                daemon_pid: Some(333),
                file_name: "machine-unix-wayland-0".to_string(),
                modified: t0,
            },
        ];

        let chosen = select_best_bus_address(
            entries,
            Some("wayland-0"),
            Some(":0"),
            |pid| pid != 111,
        );
        assert_eq!(chosen.as_deref(), Some("unix:path=/tmp/wayland"));
    }
}
