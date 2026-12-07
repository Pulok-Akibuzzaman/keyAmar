//! Local XDG configuration, live IME telemetry state, and backend control for Linux Dynamic Island.
//! Strictly local filesystem / local AF_UNIX IPC only — zero network calls.

use keymy_core::ThemeTokens;
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::SystemTime;

const DEFAULT_LAYOUT_ID: &str = "avro-phonetic";

pub const PEEK_WIDTH: i32 = 160;
pub const PEEK_HEIGHT: i32 = 12;
pub const COMPACT_WIDTH: i32 = 318;
pub const COMPACT_HEIGHT: i32 = 38;
pub const EXPANDED_WIDTH: i32 = 560;
pub const EXPANDED_HEIGHT: i32 = 154;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslandCommand {
    ToggleBar,
    ToggleBangla,
    LayoutAvro,
    LayoutBijoy,
    LayoutUnijoy,
    LayoutProbhat,
    LayoutNational,
    TogglePreview,
    ToggleAutocorrect,
    ToggleAsciiDigits,
    ToggleDarkTheme,
    ToggleBijoyAnsi,
    ToggleAutoHide,
    ClipUniToBijoy,
    ClipBijoyToUni,
    ClipSpellcheck,
    Exit,
}

#[derive(Debug, Clone)]
pub struct IslandButton {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub cmd: IslandCommand,
    pub label: String,
    pub active: bool,
}

/// Shared configuration persisted at `$XDG_CONFIG_HOME/keymy/ibus.toml`.
/// Backwards-compatible with `keymy-linux-ibus`'s `IBusSettings`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SharedSettings {
    pub preview_enabled: bool,
    pub suggestions_enabled: bool,
    pub autocorrect_enabled: bool,
    pub suffix_enabled: bool,
    pub ascii_digits: bool,
    pub enter_commits_without_newline: bool,
    pub lookup_orientation: i32,
    pub lookup_page_size: u32,
    pub show_candidate_labels: bool,
    pub theme: ThemeTokens,
    // Dynamic Island & shared IME mode fields
    pub active_layout: String,
    pub english_passthrough: bool,
    pub bijoy_ansi_output: bool,
    pub dark_theme: bool,
    pub auto_hide: bool,
    pub show_island: bool,
}

impl Default for SharedSettings {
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
            active_layout: DEFAULT_LAYOUT_ID.to_string(),
            english_passthrough: false,
            bijoy_ansi_output: false,
            dark_theme: true,
            auto_hide: false,
            show_island: true,
        }
    }
}

/// Live stats & backend snapshot written by `keymy-ibus` / `fcitx5-keymy` at `$XDG_CONFIG_HOME/keymy/live_state.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveState {
    pub backend: String,
    pub active_layout: String,
    pub bangla_active: bool,
    pub bijoy_ansi_output: bool,
    pub words_committed: u64,
    pub bangla_chars_committed: u64,
    pub autocorrects_applied: u64,
    pub updated_ms: u64,
}

impl Default for LiveState {
    fn default() -> Self {
        Self {
            backend: "standalone".to_string(),
            active_layout: DEFAULT_LAYOUT_ID.to_string(),
            bangla_active: true,
            bijoy_ansi_output: false,
            words_committed: 0,
            bangla_chars_committed: 0,
            autocorrects_applied: 0,
            updated_ms: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImeBackend {
    Fcitx5,
    IBus,
    Standalone,
}

impl ImeBackend {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fcitx5 => "Fcitx5",
            Self::IBus => "IBus",
            Self::Standalone => "Standalone",
        }
    }
}

pub fn config_dir() -> Option<PathBuf> {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return Some(PathBuf::from(xdg).join("keymy"));
        }
    }
    let home = env::var("HOME").ok()?;
    if home.trim().is_empty() {
        return None;
    }
    Some(PathBuf::from(home).join(".config").join("keymy"))
}

pub fn config_file_path() -> Option<PathBuf> {
    Some(config_dir()?.join("ibus.toml"))
}

pub fn live_state_file_path() -> Option<PathBuf> {
    Some(config_dir()?.join("live_state.json"))
}

pub fn runtime_socket_path() -> PathBuf {
    let uid = unsafe { libc::geteuid() };
    if let Ok(dir) = env::var("XDG_RUNTIME_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir).join("keymy-island.sock");
        }
    }
    PathBuf::from(format!("/tmp/keymy-island-{uid}.sock"))
}

pub fn file_mtime(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).ok()?.modified().ok()
}

pub fn load_settings() -> SharedSettings {
    let Some(path) = config_file_path() else {
        return SharedSettings::default();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return SharedSettings::default();
    };
    toml::from_str::<SharedSettings>(&raw).unwrap_or_default()
}

pub fn save_settings(settings: &SharedSettings) {
    let Some(path) = config_file_path() else {
        return;
    };
    if let Ok(serialized) = toml::to_string_pretty(settings) {
        write_atomic(&path, serialized.as_bytes());
    }
}

pub fn load_live_state() -> LiveState {
    let Some(path) = live_state_file_path() else {
        return LiveState::default();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return LiveState::default();
    };
    serde_json::from_str::<LiveState>(&raw).unwrap_or_default()
}

pub fn write_atomic(path: &Path, bytes: &[u8]) {
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let tmp = path.with_extension("tmp");
    if fs::write(&tmp, bytes).is_ok() {
        let _ = fs::rename(&tmp, path);
    }
}

pub fn detect_backend() -> ImeBackend {
    // Check live running daemon first via fast non-blocking CLI probes.
    if Command::new("fcitx5-remote")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
    {
        return ImeBackend::Fcitx5;
    }
    if Command::new("ibus")
        .arg("address")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
    {
        return ImeBackend::IBus;
    }
    ImeBackend::Standalone
}

pub fn engine_id_for_layout(layout_id: &str) -> &'static str {
    match layout_id {
        "bijoy-classic" => "keymy-bijoy",
        "unijoy" => "keymy-unijoy",
        "probhat" => "keymy-probhat",
        "national-jatiya" => "keymy-national",
        _ => "keymy-avro",
    }
}

/// Pushes layout/active-state changes to the running Fcitx5 or IBus daemon (best-effort, non-blocking).
pub fn sync_ime_backend(backend: ImeBackend, layout_id: &str, bangla_active: bool) {
    let engine = engine_id_for_layout(layout_id).to_string();
    match backend {
        ImeBackend::Fcitx5 => {
            std::thread::spawn(move || {
                if bangla_active {
                    let _ = Command::new("fcitx5-remote")
                        .args(["-s", &engine])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                    let _ = Command::new("fcitx5-remote")
                        .arg("-o")
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                } else {
                    let _ = Command::new("fcitx5-remote")
                        .args(["-s", &engine])
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
            });
        }
        ImeBackend::IBus => {
            std::thread::spawn(move || {
                let _ = Command::new("ibus")
                    .args(["engine", &engine])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            });
        }
        ImeBackend::Standalone => {}
    }
}

/// Builds the 16 interactive button rectangles inside the `560x154` expanded Dynamic Island.
/// Coordinates mirror `crates/keymy-windows/src/portable.rs` for cross-platform consistency.
pub fn build_expanded_buttons(settings: &SharedSettings) -> Vec<IslandButton> {
    let bangla_active = !settings.english_passthrough;
    let layout = settings.active_layout.as_str();
    vec![
        // Row 1: Primary controls
        IslandButton {
            left: 204,
            top: 8,
            right: 292,
            bottom: 34,
            cmd: IslandCommand::ToggleBangla,
            label: if bangla_active {
                "Bangla ON"
            } else {
                "English"
            }
            .to_string(),
            active: bangla_active,
        },
        IslandButton {
            left: 298,
            top: 8,
            right: 408,
            bottom: 34,
            cmd: IslandCommand::ToggleAutoHide,
            label: if settings.auto_hide {
                "Auto-Hide: ON"
            } else {
                "Auto-Hide: OFF"
            }
            .to_string(),
            active: settings.auto_hide,
        },
        IslandButton {
            left: 414,
            top: 8,
            right: 500,
            bottom: 34,
            cmd: IslandCommand::ToggleDarkTheme,
            label: if settings.dark_theme {
                "Dark UI"
            } else {
                "Light UI"
            }
            .to_string(),
            active: false,
        },
        IslandButton {
            left: 506,
            top: 8,
            right: 546,
            bottom: 34,
            cmd: IslandCommand::ToggleBar,
            label: "–".to_string(),
            active: false,
        },
        // Row 2: All keyAmar Layouts + Bijoy ANSI
        IslandButton {
            left: 14,
            top: 42,
            right: 100,
            bottom: 70,
            cmd: IslandCommand::LayoutAvro,
            label: "অভ্র Avro".to_string(),
            active: layout == "avro-phonetic" && !settings.bijoy_ansi_output,
        },
        IslandButton {
            left: 106,
            top: 42,
            right: 192,
            bottom: 70,
            cmd: IslandCommand::LayoutBijoy,
            label: "বিজয় Uni".to_string(),
            active: layout == "bijoy-classic" && !settings.bijoy_ansi_output,
        },
        IslandButton {
            left: 198,
            top: 42,
            right: 292,
            bottom: 70,
            cmd: IslandCommand::ToggleBijoyAnsi,
            label: "বিজয় ANSI".to_string(),
            active: settings.bijoy_ansi_output,
        },
        IslandButton {
            left: 298,
            top: 42,
            right: 382,
            bottom: 70,
            cmd: IslandCommand::LayoutUnijoy,
            label: "ইউনিজয়".to_string(),
            active: layout == "unijoy" && !settings.bijoy_ansi_output,
        },
        IslandButton {
            left: 388,
            top: 42,
            right: 464,
            bottom: 70,
            cmd: IslandCommand::LayoutProbhat,
            label: "প্রভাত".to_string(),
            active: layout == "probhat" && !settings.bijoy_ansi_output,
        },
        IslandButton {
            left: 470,
            top: 42,
            right: 546,
            bottom: 70,
            cmd: IslandCommand::LayoutNational,
            label: "জাতীয়".to_string(),
            active: layout == "national-jatiya" && !settings.bijoy_ansi_output,
        },
        // Row 3: keyAmar Toggles & Offline Tools
        IslandButton {
            left: 14,
            top: 78,
            right: 112,
            bottom: 106,
            cmd: IslandCommand::TogglePreview,
            label: if settings.preview_enabled {
                "Preview: ON"
            } else {
                "Preview: OFF"
            }
            .to_string(),
            active: settings.preview_enabled,
        },
        IslandButton {
            left: 118,
            top: 78,
            right: 222,
            bottom: 106,
            cmd: IslandCommand::ToggleAutocorrect,
            label: if settings.autocorrect_enabled {
                "Autocorrect"
            } else {
                "Auto: OFF"
            }
            .to_string(),
            active: settings.autocorrect_enabled,
        },
        IslandButton {
            left: 228,
            top: 78,
            right: 312,
            bottom: 106,
            cmd: IslandCommand::ToggleAsciiDigits,
            label: if settings.ascii_digits {
                "Digits: 0-9"
            } else {
                "Digits: ০-৯"
            }
            .to_string(),
            active: settings.ascii_digits,
        },
        IslandButton {
            left: 318,
            top: 78,
            right: 400,
            bottom: 106,
            cmd: IslandCommand::ClipUniToBijoy,
            label: "Uni→Bijoy".to_string(),
            active: false,
        },
        IslandButton {
            left: 406,
            top: 78,
            right: 486,
            bottom: 106,
            cmd: IslandCommand::ClipBijoyToUni,
            label: "Bijoy→Uni".to_string(),
            active: false,
        },
        IslandButton {
            left: 492,
            top: 78,
            right: 546,
            bottom: 106,
            cmd: IslandCommand::ClipSpellcheck,
            label: "Spell".to_string(),
            active: false,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expanded_buttons_cover_all_layouts_and_tools() {
        let s = SharedSettings::default();
        let btns = build_expanded_buttons(&s);
        assert_eq!(btns.len(), 16);
        assert!(btns.iter().any(|b| b.cmd == IslandCommand::LayoutAvro && b.active));
        assert!(btns.iter().any(|b| b.cmd == IslandCommand::ClipUniToBijoy));
        assert!(btns.iter().any(|b| b.cmd == IslandCommand::ClipSpellcheck));
    }

    #[test]
    fn backwards_compatible_toml_deserializes() {
        let legacy = r#"
preview_enabled = false
suggestions_enabled = false
autocorrect_enabled = true
ascii_digits = true
"#;
        let parsed: SharedSettings = toml::from_str(legacy).unwrap();
        assert!(!parsed.preview_enabled);
        assert!(parsed.ascii_digits);
        assert!(parsed.dark_theme);
        assert_eq!(parsed.active_layout, "avro-phonetic");
    }
}
