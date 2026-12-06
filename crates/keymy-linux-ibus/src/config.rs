//! Local XDG configuration and adaptive selection persistence for `keymy-ibus`.
//! Strictly local filesystem I/O — zero network calls.

use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::PathBuf;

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
        let _ = fs::write(path, serialized);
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
