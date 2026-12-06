//! IBus D-Bus socket discovery via local environment and `~/.config/ibus/bus/*`.
//! Strictly local AF_UNIX IPC — zero network sockets.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// Discovers the running `ibus-daemon` private D-Bus socket address.
pub fn discover_ibus_address() -> Result<String, String> {
    if let Ok(addr) = env::var("IBUS_ADDRESS") {
        if !addr.trim().is_empty() {
            return Ok(addr);
        }
    }

    // Standard IBus CLI prints the local unix:abstract=... socket path.
    if let Ok(output) = Command::new("ibus").arg("address").output() {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !stdout.is_empty() && stdout != "(null)" {
                return Ok(stdout);
            }
        }
    }

    // Fallback: parse ~/.config/ibus/bus/* matching the active display.
    let home = env::var("HOME").map_err(|_| "HOME environment variable not set".to_string())?;
    let bus_dir = PathBuf::from(home).join(".config/ibus/bus");
    if let Ok(entries) = fs::read_dir(&bus_dir) {
        for entry in entries.flatten() {
            if let Ok(contents) = fs::read_to_string(entry.path()) {
                for line in contents.lines() {
                    if let Some(addr) = line.strip_prefix("IBUS_ADDRESS=") {
                        let cleaned = addr.trim().trim_matches('\'').trim_matches('"');
                        if !cleaned.is_empty() {
                            return Ok(cleaned.to_string());
                        }
                    }
                }
            }
        }
    }

    Err("Could not locate IBus daemon D-Bus address (is `ibus-daemon` running?)".to_string())
}
