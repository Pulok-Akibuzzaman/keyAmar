//! Local XDG configuration and adaptive selection persistence for `keymy-ibus`.
//! Strictly local filesystem I/O — zero network calls.

use keymy_core::{SessionStats, ThemeTokens};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// User preferences for the pure-Rust IBus engine (mirrors and extends `ibus-avro` GSettings).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IBusSettings {
    pub preview_enabled: bool,
    pub suggestions_enabled: bool,
    pub autocorrect_enabled: bool,
    pub suffix_enabled: bool,
    pub ascii_digits: bool,
    pub enter_commits_without_newline: bool,
    /// `0` = horizontal, `1` = vertical.
    pub lookup_orientation: i32,
    pub lookup_page_size: u32,
    pub show_candidate_labels: bool,
    pub theme: ThemeTokens,
    // Shared fields with Linux Dynamic Island (`keymy-island`)
    pub active_layout: String,
    pub english_passthrough: bool,
    pub bijoy_ansi_output: bool,
    pub dark_theme: bool,
    pub auto_hide: bool,
    pub show_island: bool,
}

impl Default for IBusSettings {
    fn default() -> Self {
        Self {
            preview_enabled: true,
            suggestions_enabled: true,
            autocorrect_enabled: true,
            suffix_enabled: true,
            ascii_digits: false,
            enter_commits_without_newline: false,
            lookup_orientation: 0,
            lookup_page_size: 8,
            show_candidate_labels: true,
            theme: ThemeTokens::default(),
            active_layout: "avro-phonetic".to_string(),
            english_passthrough: false,
            bijoy_ansi_output: false,
            dark_theme: true,
            auto_hide: false,
            show_island: true,
        }
    }
}

impl IBusSettings {
    /// Clamps numeric fields to safe IBus ranges.
    #[must_use]
    pub fn sanitized(mut self) -> Self {
        self.lookup_page_size = self.lookup_page_size.clamp(1, 15);
        if self.lookup_orientation != 0 && self.lookup_orientation != 1 {
            self.lookup_orientation = 0;
        }
        if !self.preview_enabled {
            self.suggestions_enabled = false;
            self.enter_commits_without_newline = false;
        }
        self
    }

    /// Updates a single setting from a CLI `key=value` pair.
    pub fn set_field(&mut self, key: &str, value: &str) -> Result<(), String> {
        let parse_bool = |v: &str| -> Result<bool, String> {
            match v.trim().to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" | "on" => Ok(true),
                "false" | "0" | "no" | "off" => Ok(false),
                _ => Err(format!("invalid boolean value '{v}' for '{key}' (expected true/false)")),
            }
        };

        match key.trim() {
            "preview_enabled" => self.preview_enabled = parse_bool(value)?,
            "suggestions_enabled" => {
                self.suggestions_enabled = parse_bool(value)?;
                if self.suggestions_enabled {
                    self.preview_enabled = true;
                }
            }
            "autocorrect_enabled" => self.autocorrect_enabled = parse_bool(value)?,
            "suffix_enabled" => self.suffix_enabled = parse_bool(value)?,
            "ascii_digits" => self.ascii_digits = parse_bool(value)?,
            "enter_commits_without_newline" => {
                self.enter_commits_without_newline = parse_bool(value)?;
            }
            "lookup_orientation" => {
                self.lookup_orientation = match value.trim().to_ascii_lowercase().as_str() {
                    "0" | "horizontal" => 0,
                    "1" | "vertical" => 1,
                    _ => {
                        return Err(format!(
                            "invalid lookup_orientation '{value}' (expected 0/horizontal or 1/vertical)"
                        ))
                    }
                };
            }
            "lookup_page_size" => {
                let n: u32 = value
                    .trim()
                    .parse()
                    .map_err(|_| format!("invalid lookup_page_size '{value}' (expected 1..15)"))?;
                self.lookup_page_size = n;
            }
            "show_candidate_labels" => self.show_candidate_labels = parse_bool(value)?,
            other => return Err(format!("unknown setting key '{other}'")),
        }

        *self = self.clone().sanitized();
        Ok(())
    }
}

/// Returns `$XDG_CONFIG_HOME/keymy/ibus.toml` or `~/.config/keymy/ibus.toml`.
pub fn config_file_path() -> Option<PathBuf> {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return Some(PathBuf::from(xdg).join("keymy").join("ibus.toml"));
        }
    }
    let home = env::var("HOME").ok()?;
    if home.trim().is_empty() {
        return None;
    }
    Some(PathBuf::from(home).join(".config").join("keymy").join("ibus.toml"))
}

/// Returns `$XDG_DATA_HOME/keymy/selections.json` or `~/.local/share/keymy/selections.json`.
pub fn selections_file_path() -> Option<PathBuf> {
    if let Ok(xdg) = env::var("XDG_DATA_HOME") {
        if !xdg.trim().is_empty() {
            return Some(PathBuf::from(xdg).join("keymy").join("selections.json"));
        }
    }
    let home = env::var("HOME").ok()?;
    if home.trim().is_empty() {
        return None;
    }
    Some(
        PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("keymy")
            .join("selections.json"),
    )
}

/// Returns `$XDG_CONFIG_HOME/keymy/macros.toml` or `~/.config/keymy/macros.toml`.
pub fn macros_file_path() -> Option<PathBuf> {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return Some(PathBuf::from(xdg).join("keymy").join("macros.toml"));
        }
    }
    let home = env::var("HOME").ok()?;
    if home.trim().is_empty() {
        return None;
    }
    Some(PathBuf::from(home).join(".config").join("keymy").join("macros.toml"))
}

/// Returns `$XDG_DATA_HOME/keymy/vocab.json` or `~/.local/share/keymy/vocab.json`.
pub fn vocab_file_path() -> Option<PathBuf> {
    if let Ok(xdg) = env::var("XDG_DATA_HOME") {
        if !xdg.trim().is_empty() {
            return Some(PathBuf::from(xdg).join("keymy").join("vocab.json"));
        }
    }
    let home = env::var("HOME").ok()?;
    if home.trim().is_empty() {
        return None;
    }
    Some(
        PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("keymy")
            .join("vocab.json"),
    )
}

/// Returns `$XDG_DATA_HOME/keymy/layouts` or `~/.local/share/keymy/layouts`.
pub fn custom_layouts_dir() -> Option<PathBuf> {
    if let Ok(xdg) = env::var("XDG_DATA_HOME") {
        if !xdg.trim().is_empty() {
            return Some(PathBuf::from(xdg).join("keymy").join("layouts"));
        }
    }
    let home = env::var("HOME").ok()?;
    if home.trim().is_empty() {
        return None;
    }
    Some(
        PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("keymy")
            .join("layouts"),
    )
}

/// Loads local macros TOML if present.
pub fn load_macros_toml() -> Option<String> {
    let path = macros_file_path()?;
    fs::read_to_string(path).ok()
}

/// Loads local user vocabulary JSON if present.
pub fn load_vocab_json() -> Option<String> {
    let path = vocab_file_path()?;
    fs::read_to_string(path).ok()
}

/// Persists local user vocabulary JSON to disk (best-effort).
pub fn save_vocab_json(json: &str) {
    let Some(path) = vocab_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        if fs::create_dir_all(parent).is_err() {
            return;
        }
    }
    let _ = fs::write(path, json);
}

/// Loads local IBus settings, falling back to defaults if absent or malformed.
pub fn load_settings() -> IBusSettings {
    let Some(path) = config_file_path() else {
        return IBusSettings::default();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return IBusSettings::default();
    };
    toml::from_str::<IBusSettings>(&raw)
        .unwrap_or_default()
        .sanitized()
}

/// Saves local IBus settings atomically when possible (best-effort).
pub fn save_settings(settings: &IBusSettings) {
    let Some(path) = config_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        if fs::create_dir_all(parent).is_err() {
            return;
        }
    }
    if let Ok(serialized) = toml::to_string_pretty(settings) {
        let tmp = path.with_extension("tmp");
        if fs::write(&tmp, serialized).is_ok() {
            let _ = fs::rename(&tmp, path);
        }
    }
}

/// Returns the modification time of `ibus.toml` if present.
pub fn config_mtime() -> Option<SystemTime> {
    let path = config_file_path()?;
    fs::metadata(path).ok()?.modified().ok()
}

/// Persists live IBus telemetry & mode snapshot for the Dynamic Island overlay.
pub fn write_live_state(
    layout_id: &str,
    bangla_active: bool,
    bijoy_ansi_output: bool,
    stats: &SessionStats,
) {
    let Some(cfg_path) = config_file_path() else {
        return;
    };
    let Some(parent) = cfg_path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let updated_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let payload = serde_json::json!({
        "backend": "ibus",
        "active_layout": layout_id,
        "bangla_active": bangla_active,
        "bijoy_ansi_output": bijoy_ansi_output,
        "words_committed": stats.words_committed,
        "bangla_chars_committed": stats.bangla_chars_committed,
        "autocorrects_applied": stats.autocorrects_applied,
        "updated_ms": updated_ms,
    });
    let dest = parent.join("live_state.json");
    let tmp = parent.join("live_state.tmp");
    if let Ok(raw) = serde_json::to_vec(&payload) {
        if fs::write(&tmp, raw).is_ok() {
            let _ = fs::rename(&tmp, dest);
        }
    }
}

/// Loads saved candidate selections JSON from local disk, if present.
pub fn load_selections_json() -> Option<String> {
    let path = selections_file_path()?;
    fs::read_to_string(path).ok()
}

/// Persists candidate selections JSON to local disk (best-effort).
pub fn save_selections_json(json: &str) {
    let Some(path) = selections_file_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        if fs::create_dir_all(parent).is_err() {
            return;
        }
    }
    let _ = fs::write(path, json);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_field_updates_and_sanitizes_settings() {
        let mut settings = IBusSettings::default();
        settings.set_field("lookup_orientation", "vertical").unwrap();
        assert_eq!(settings.lookup_orientation, 1);
        settings.set_field("lookup_page_size", "99").unwrap();
        assert_eq!(settings.lookup_page_size, 15);
        settings.set_field("ascii_digits", "true").unwrap();
        assert!(settings.ascii_digits);
        assert!(settings.set_field("unknown_key", "true").is_err());
    }
}
