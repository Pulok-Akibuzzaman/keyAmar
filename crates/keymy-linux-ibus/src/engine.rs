//! `org.freedesktop.IBus.Engine` implementation in pure Rust using `zbus`.
//!
//! Combines `ibus-avro` UX (auxiliary preview window, lookup table navigation,
//! orientation & Enter-newline toggles, persistent candidate selection memory,
//! numpad input, and panel properties) with `keymy-core` multi-layout support.

use crate::config::{
    config_mtime, custom_layouts_dir, load_macros_toml, load_selections_json, load_settings,
    load_vocab_json, save_selections_json, save_settings, save_vocab_json, write_live_state,
    IBusSettings,
};
use crate::ibus_types::{ibus_lookup_table, ibus_prop_list, ibus_text, IBusPropertySpec};
use keymy_core::{KeyAction, KeyMySession, KeyModifiers, MacroEngine, SessionConfig, ThemeTokens};
use std::path::Path;
use std::time::SystemTime;
use zbus::{fdo, interface, object_server::SignalEmitter, OwnedVariant};

// X11 / IBus modifier bitmasks (from <ibuskeysyms.h> / <ibustypes.h>).
const IBUS_SHIFT_MASK: u32 = 1 << 0;
const IBUS_CONTROL_MASK: u32 = 1 << 2;
const IBUS_MOD1_MASK: u32 = 1 << 3;
const IBUS_MOD5_MASK: u32 = 1 << 7; // AltGr
const IBUS_SUPER_MASK: u32 = 1 << 26;
const IBUS_HYPER_MASK: u32 = 1 << 27;
const IBUS_META_MASK: u32 = 1 << 28;
const IBUS_RELEASE_MASK: u32 = 1 << 30;

// Common X11 keysyms.
const XK_BACKSPACE: u32 = 0xFF08;
const XK_TAB: u32 = 0xFF09;
const XK_ISO_LEFT_TAB: u32 = 0xFE20;
const XK_RETURN: u32 = 0xFF0D;
const XK_ESCAPE: u32 = 0xFF1B;
const XK_HOME: u32 = 0xFF50;
const XK_LEFT: u32 = 0xFF51;
const XK_UP: u32 = 0xFF52;
const XK_RIGHT: u32 = 0xFF53;
const XK_DOWN: u32 = 0xFF54;
const XK_PAGE_UP: u32 = 0xFF55;
const XK_PAGE_DOWN: u32 = 0xFF56;
const XK_END: u32 = 0xFF57;
const XK_INSERT: u32 = 0xFF63;
const XK_DELETE: u32 = 0xFFFF;
const XK_F9: u32 = 0xFFC6;
const XK_SPACE: u32 = 0x0020;

// Keypad keysyms.
const XK_KP_SPACE: u32 = 0xFF80;
const XK_KP_ENTER: u32 = 0xFF8D;
const XK_KP_HOME: u32 = 0xFF95;
const XK_KP_LEFT: u32 = 0xFF96;
const XK_KP_UP: u32 = 0xFF97;
const XK_KP_RIGHT: u32 = 0xFF98;
const XK_KP_DOWN: u32 = 0xFF99;
const XK_KP_PAGE_UP: u32 = 0xFF9A;
const XK_KP_PAGE_DOWN: u32 = 0xFF9B;
const XK_KP_END: u32 = 0xFF9C;
const XK_KP_INSERT: u32 = 0xFF9E;
const XK_KP_DELETE: u32 = 0xFF9F;
const XK_KP_MULTIPLY: u32 = 0xFFAA;
const XK_KP_ADD: u32 = 0xFFAB;
const XK_KP_SUBTRACT: u32 = 0xFFAD;
const XK_KP_DECIMAL: u32 = 0xFFAE;
const XK_KP_DIVIDE: u32 = 0xFFAF;
const XK_KP_0: u32 = 0xFFB0;
const XK_KP_9: u32 = 0xFFB9;

/// Stateful IBus engine instance created by `KeyMyFactory`.
pub struct KeyMyIBusEngine {
    session: KeyMySession,
    settings: IBusSettings,
    layout_id: String,
    active_candidates: Vec<String>,
    selected_index: usize,
    selections_dirty: bool,
    last_cfg_mtime: Option<SystemTime>,
}

impl KeyMyIBusEngine {
    pub fn new(engine_name: &str) -> Self {
        let settings = load_settings();
        let mut session = KeyMySession::new().expect("bundled keyAmar core valid");
        let layout_id = match engine_name {
            "keymy-bijoy" => "bijoy-classic",
            "keymy-unijoy" => "unijoy",
            "keymy-probhat" => "probhat",
            "keymy-national" => "national-jatiya",
            _ => "avro-phonetic",
        };
        let _ = session.switch_layout(layout_id);
        apply_settings_to_session(&mut session, &settings);

        if let Some(json) = load_selections_json() {
            let _ = session.import_selections_json(&json);
        }
        if let Some(vocab_json) = load_vocab_json() {
            let _ = session.import_user_vocab_json(&vocab_json);
        }
        if let Some(macros_toml) = load_macros_toml() {
            if let Ok(loaded) = MacroEngine::from_toml(&macros_toml) {
                for m in loaded.list() {
                    let _ = session.macro_engine_mut().add_macro(
                        &m.trigger,
                        &m.expansion,
                        m.description.clone(),
                    );
                }
            }
        }
        hot_reload_custom_layouts(&mut session);

        let last_cfg_mtime = config_mtime();
        Self {
            session,
            settings,
            layout_id: layout_id.to_string(),
            active_candidates: Vec::new(),
            selected_index: 0,
            selections_dirty: false,
            last_cfg_mtime,
        }
    }

    fn build_properties(&self) -> Vec<IBusPropertySpec> {
        let passthrough = self.session.config().english_passthrough;
        let mode_symbol = if passthrough {
            "EN"
        } else {
            match self.layout_id.as_str() {
                "bijoy-classic" => "বি",
                "unijoy" => "ইউ",
                "probhat" => "প্র",
                "national-jatiya" => "জা",
                _ => "অভ্র",
            }
        };

        let layout_items = vec![
            IBusPropertySpec::radio(
                "layout.avro-phonetic",
                "Avro Phonetic (অভ্র)",
                "Type Bangla phonetically using Roman letters",
                !passthrough && self.layout_id == "avro-phonetic",
            ),
            IBusPropertySpec::radio(
                "layout.bijoy-classic",
                "Bijoy Classic (বিজয়)",
                "Classic Bijoy Unicode fixed layout",
                !passthrough && self.layout_id == "bijoy-classic",
            ),
            IBusPropertySpec::radio(
                "layout.unijoy",
                "Unijoy (ইউনিজয়)",
                "Classic Unijoy Unicode fixed layout",
                !passthrough && self.layout_id == "unijoy",
            ),
            IBusPropertySpec::radio(
                "layout.probhat",
                "Probhat (প্রভাত)",
                "Probhat Bangla keyboard layout",
                !passthrough && self.layout_id == "probhat",
            ),
            IBusPropertySpec::radio(
                "layout.national-jatiya",
                "National / Jatiya (জাতীয়)",
                "Bangladesh Computer Council National layout",
                !passthrough && self.layout_id == "national-jatiya",
            ),
        ];

        vec![
            IBusPropertySpec::menu(
                "menu.layout",
                "Input Layout",
                mode_symbol,
                "Switch active keyAmar keyboard layout",
                layout_items,
            ),
            IBusPropertySpec::toggle(
                "toggle.english_passthrough",
                "English Passthrough (F9)",
                "Temporarily type raw English without switching IME",
                passthrough,
            ),
            IBusPropertySpec::separator(),
            IBusPropertySpec::toggle(
                "toggle.preview",
                "Preview Window",
                "Show Roman preview & suggestion popup while typing",
                self.settings.preview_enabled,
            ),
            IBusPropertySpec::toggle(
                "toggle.suggestions",
                "Dictionary Suggestions",
                "Show dictionary, phonetic, and suffix word candidates",
                self.settings.suggestions_enabled,
            ),
            IBusPropertySpec::toggle(
                "toggle.autocorrect",
                "Autocorrect & Emoticons",
                "Apply offline autocorrect and preserve emoticons like :)",
                self.settings.autocorrect_enabled,
            ),
            IBusPropertySpec::toggle(
                "toggle.ascii_digits",
                "ASCII Digits (0-9)",
                "Keep 0-9 as English numerals instead of ০-৯",
                self.settings.ascii_digits,
            ),
            IBusPropertySpec::toggle(
                "toggle.newline",
                "Enter Commits Without Newline",
                "Commit active candidate on Enter without inserting a line break",
                self.settings.enter_commits_without_newline,
            ),
            IBusPropertySpec::toggle(
                "toggle.orientation",
                "Vertical Candidate List",
                "Display suggestion popup vertically instead of horizontally",
                self.settings.lookup_orientation == 1,
            ),
            IBusPropertySpec::toggle(
                "toggle.dark_theme",
                "Dark Theme Tokens",
                "Toggle dark/light theme tokens in local settings",
                self.settings.theme.name == "dark",
            ),
        ]
    }

    async fn clear_composition_ui(&mut self, emitter: &SignalEmitter<'_>) {
        self.active_candidates.clear();
        self.selected_index = 0;
        let _ = Self::hide_preedit_text(emitter).await;
        let _ = Self::hide_auxiliary_text(emitter).await;
        let _ = Self::hide_lookup_table(emitter).await;
    }

    async fn emit_action_ui(&mut self, emitter: &SignalEmitter<'_>, action: KeyAction) {
        if let Some(commit) = action.commit {
            self.clear_composition_ui(emitter).await;
            self.selections_dirty = true;
            self.sync_live_state();
            let _ = Self::commit_text(emitter, ibus_text(&commit)).await;
            return;
        }

        if action.preedit.is_empty() {
            self.clear_composition_ui(emitter).await;
            return;
        }

        let cursor = action.preedit.chars().count() as u32;
        let _ = Self::update_preedit_text(emitter, ibus_text(&action.preedit), cursor, true, 0)
            .await;

        if self.settings.preview_enabled && !action.auxiliary.is_empty() {
            let page_size = self.settings.lookup_page_size.max(1) as usize;
            let total_pages = action.suggestions.len().max(1).div_ceil(page_size);
            let current_page = (action.selected_index / page_size) + 1;
            let mut aux = if self.settings.ascii_digits {
                format!("{} [123]", action.auxiliary)
            } else {
                action.auxiliary
            };
            if total_pages > 1 {
                aux.push_str(&format!(" ({current_page}/{total_pages})"));
            }
            let _ = Self::update_auxiliary_text(emitter, ibus_text(&aux), true).await;
        } else {
            let _ = Self::hide_auxiliary_text(emitter).await;
        }

        self.active_candidates = action.suggestions.into_iter().map(|s| s.word).collect();
        self.selected_index = action.selected_index;

        if !self.settings.preview_enabled
            || !self.settings.suggestions_enabled
            || self.active_candidates.is_empty()
        {
            let _ = Self::hide_lookup_table(emitter).await;
        } else {
            let table = ibus_lookup_table(
                &self.active_candidates,
                self.settings.lookup_page_size,
                self.selected_index as u32,
                self.settings.lookup_orientation,
                self.settings.show_candidate_labels,
            );
            let _ = Self::update_lookup_table(emitter, table, true).await;
        }
    }

    fn sync_from_disk_if_changed(&mut self) {
        let mt = config_mtime();
        if mt != self.last_cfg_mtime {
            self.last_cfg_mtime = mt;
            let loaded = load_settings();
            self.settings = loaded;
            apply_settings_to_session(&mut self.session, &self.settings);
            self.session.config_mut().english_passthrough = self.settings.english_passthrough;
            if !self.settings.active_layout.is_empty()
                && self.settings.active_layout != self.layout_id
                && self.session.switch_layout(&self.settings.active_layout).is_ok()
            {
                self.layout_id = self.settings.active_layout.clone();
            }
        }
    }

    fn sync_live_state(&self) {
        write_live_state(
            &self.layout_id,
            !self.session.config().english_passthrough,
            self.session.config().bijoy_ansi_output,
            &self.session.stats(),
        );
    }

    fn flush_selections_to_disk(&mut self) {
        if self.selections_dirty {
            if let Ok(json) = self.session.export_selections_json() {
                save_selections_json(&json);
            }
            if let Ok(vocab_json) = self.session.export_user_vocab_json() {
                save_vocab_json(&vocab_json);
            }
            self.selections_dirty = false;
        }
    }
}

fn hot_reload_custom_layouts(session: &mut KeyMySession) {
    let mut dirs = Vec::new();
    if let Some(dir) = custom_layouts_dir() {
        dirs.push(dir);
    }
    dirs.push(Path::new("layouts").to_path_buf());
    for dir in dirs {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if let Ok(raw) = std::fs::read_to_string(&path) {
                        if ext.eq_ignore_ascii_case("toml") {
                            let _ = session.reload_layout_toml(&raw);
                        } else if ext.eq_ignore_ascii_case("json") {
                            let _ = session.reload_layout_json(&raw);
                        }
                    }
                }
            }
        }
    }
}

fn apply_settings_to_session(session: &mut KeyMySession, settings: &IBusSettings) {
    session.set_config(SessionConfig {
        preview_enabled: settings.preview_enabled,
        suggestions_enabled: settings.suggestions_enabled,
        autocorrect_enabled: settings.autocorrect_enabled,
        suffix_enabled: settings.suffix_enabled,
        ascii_digits: settings.ascii_digits,
        english_passthrough: settings.english_passthrough,
        enter_commits_without_newline: settings.enter_commits_without_newline,
        bijoy_ansi_output: settings.bijoy_ansi_output,
        suggestion_limit: settings.lookup_page_size as usize,
    });
}

fn map_printable_or_keypad_keyval(keyval: u32) -> Option<char> {
    if (0x0021..=0x007E).contains(&keyval) {
        return char::from_u32(keyval);
    }
    if (XK_KP_0..=XK_KP_9).contains(&keyval) {
        let digit = (keyval - XK_KP_0) as u8;
        return Some((b'0' + digit) as char);
    }
    match keyval {
        XK_KP_MULTIPLY => Some('*'),
        XK_KP_ADD => Some('+'),
        XK_KP_SUBTRACT => Some('-'),
        XK_KP_DECIMAL => Some('.'),
        XK_KP_DIVIDE => Some('/'),
        _ => None,
    }
}

#[interface(name = "org.freedesktop.IBus.Engine")]
impl KeyMyIBusEngine {
    async fn process_key_event(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        keyval: u32,
        _keycode: u32,
        state: u32,
    ) -> fdo::Result<bool> {
        // Ignore key-release events and desktop-environment Super/Hyper/Meta shortcuts.
        if (state & (IBUS_RELEASE_MASK | IBUS_SUPER_MASK | IBUS_HYPER_MASK | IBUS_META_MASK)) != 0
        {
            return Ok(false);
        }

        self.sync_from_disk_if_changed();

        let mods = KeyModifiers {
            shift: (state & IBUS_SHIFT_MASK) != 0,
            ctrl: (state & IBUS_CONTROL_MASK) != 0,
            alt: (state & IBUS_MOD1_MASK) != 0,
            alt_gr: (state & IBUS_MOD5_MASK) != 0,
        };

        // F9 toggles instant English passthrough mode without switching system IME.
        if keyval == XK_F9 && !mods.ctrl && !mods.alt {
            if let Some(pending) = self.session.commit() {
                self.clear_composition_ui(&emitter).await;
                let _ = Self::commit_text(&emitter, ibus_text(&pending)).await;
            }
            self.session.toggle_english_passthrough();
            self.settings.english_passthrough = self.session.config().english_passthrough;
            save_settings(&self.settings);
            self.last_cfg_mtime = config_mtime();
            self.sync_live_state();
            let props = ibus_prop_list(&self.build_properties());
            let _ = Self::register_properties(&emitter, props).await;
            return Ok(true);
        }

        if keyval == XK_ESCAPE {
            self.session.reset();
            self.clear_composition_ui(&emitter).await;
            return Ok(false);
        }

        // Alt+1..9 (without Ctrl/AltGr) quick-commits a visible candidate.
        if mods.alt && !mods.ctrl && !mods.alt_gr && (0x0031..=0x0039).contains(&keyval) {
            let idx = (keyval - 0x0031) as usize;
            if let Some(action) = self.session.select_candidate_at(idx) {
                self.emit_action_ui(&emitter, action).await;
                return Ok(true);
            }
        }

        if keyval == XK_RETURN || keyval == XK_KP_ENTER {
            if let Some(committed) = self.session.commit() {
                self.clear_composition_ui(&emitter).await;
                self.selections_dirty = true;
                let _ = Self::commit_text(&emitter, ibus_text(&committed)).await;
                if self.settings.enter_commits_without_newline && self.settings.preview_enabled {
                    return Ok(true);
                }
            }
            return Ok(false);
        }

        if keyval == XK_TAB || keyval == XK_ISO_LEFT_TAB {
            if !self.active_candidates.is_empty() {
                let delta = if keyval == XK_ISO_LEFT_TAB || mods.shift {
                    -1
                } else {
                    1
                };
                let action = self.session.move_selection(delta);
                self.emit_action_ui(&emitter, action).await;
                return Ok(true);
            }
            return Ok(false);
        }

        // Candidate navigation with arrow keys (respects horizontal vs vertical orientation).
        if matches!(keyval, XK_LEFT | XK_KP_LEFT | XK_RIGHT | XK_KP_RIGHT) {
            if self.active_candidates.len() > 1 && self.settings.lookup_orientation == 0 {
                let delta = if matches!(keyval, XK_LEFT | XK_KP_LEFT) { -1 } else { 1 };
                let action = self.session.move_selection(delta);
                self.emit_action_ui(&emitter, action).await;
                return Ok(true);
            }
            if let Some(committed) = self.session.commit() {
                self.clear_composition_ui(&emitter).await;
                self.selections_dirty = true;
                let _ = Self::commit_text(&emitter, ibus_text(&committed)).await;
            }
            return Ok(false);
        }

        if matches!(keyval, XK_UP | XK_KP_UP | XK_DOWN | XK_KP_DOWN) {
            if self.active_candidates.len() > 1 && self.settings.lookup_orientation == 1 {
                let delta = if matches!(keyval, XK_UP | XK_KP_UP) { -1 } else { 1 };
                let action = self.session.move_selection(delta);
                self.emit_action_ui(&emitter, action).await;
                return Ok(true);
            }
            if let Some(committed) = self.session.commit() {
                self.clear_composition_ui(&emitter).await;
                self.selections_dirty = true;
                let _ = Self::commit_text(&emitter, ibus_text(&committed)).await;
            }
            return Ok(false);
        }

        if matches!(
            keyval,
            XK_PAGE_UP | XK_KP_PAGE_UP | XK_PAGE_DOWN | XK_KP_PAGE_DOWN
        ) {
            if self.active_candidates.len() > 1 {
                let step = self.settings.lookup_page_size.max(1) as isize;
                let delta = if matches!(keyval, XK_PAGE_UP | XK_KP_PAGE_UP) {
                    -step
                } else {
                    step
                };
                let action = self.session.move_selection(delta);
                self.emit_action_ui(&emitter, action).await;
                return Ok(true);
            }
            return Ok(false);
        }

        if matches!(
            keyval,
            XK_HOME
                | XK_KP_HOME
                | XK_END
                | XK_KP_END
                | XK_INSERT
                | XK_KP_INSERT
                | XK_DELETE
                | XK_KP_DELETE
        ) {
            if let Some(committed) = self.session.commit() {
                self.clear_composition_ui(&emitter).await;
                self.selections_dirty = true;
                let _ = Self::commit_text(&emitter, ibus_text(&committed)).await;
            }
            return Ok(false);
        }

        if keyval == XK_BACKSPACE && (mods.ctrl || mods.alt) {
            if let Some(committed) = self.session.commit() {
                self.clear_composition_ui(&emitter).await;
                self.selections_dirty = true;
                let _ = Self::commit_text(&emitter, ibus_text(&committed)).await;
            }
            return Ok(false);
        }

        let action = if keyval == XK_BACKSPACE {
            self.session.backspace()
        } else if keyval == XK_SPACE || keyval == XK_KP_SPACE {
            self.session.process_key(" ", mods)
        } else if let Some(ch) = map_printable_or_keypad_keyval(keyval) {
            let mut label = [0u8; 4];
            let s = ch.encode_utf8(&mut label);
            self.session.process_key(s, mods)
        } else {
            return Ok(false);
        };

        if !action.consumed {
            return Ok(false);
        }

        self.emit_action_ui(&emitter, action).await;
        Ok(true)
    }

    async fn focus_in(&mut self, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) -> fdo::Result<()> {
        hot_reload_custom_layouts(&mut self.session);
        self.sync_from_disk_if_changed();
        self.sync_live_state();
        let props = ibus_prop_list(&self.build_properties());
        let _ = Self::register_properties(&emitter, props).await;
        Ok(())
    }

    async fn focus_out(&mut self, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) -> fdo::Result<()> {
        if let Some(pending) = self.session.commit() {
            self.selections_dirty = true;
            let _ = Self::commit_text(&emitter, ibus_text(&pending)).await;
        }
        self.clear_composition_ui(&emitter).await;
        self.flush_selections_to_disk();
        Ok(())
    }

    async fn reset(&mut self, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) -> fdo::Result<()> {
        self.session.reset();
        self.clear_composition_ui(&emitter).await;
        Ok(())
    }

    async fn enable(&mut self) -> fdo::Result<()> {
        Ok(())
    }

    async fn disable(&mut self) -> fdo::Result<()> {
        self.session.reset();
        self.flush_selections_to_disk();
        Ok(())
    }

    async fn cursor_up(&mut self, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) -> fdo::Result<()> {
        if self.active_candidates.len() > 1 {
            let action = self.session.move_selection(-1);
            self.emit_action_ui(&emitter, action).await;
        }
        Ok(())
    }

    async fn cursor_down(&mut self, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) -> fdo::Result<()> {
        if self.active_candidates.len() > 1 {
            let action = self.session.move_selection(1);
            self.emit_action_ui(&emitter, action).await;
        }
        Ok(())
    }

    async fn page_up(&mut self, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) -> fdo::Result<()> {
        if self.active_candidates.len() > 1 {
            let action = self.session.move_selection(-1);
            self.emit_action_ui(&emitter, action).await;
        }
        Ok(())
    }

    async fn page_down(&mut self, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) -> fdo::Result<()> {
        if self.active_candidates.len() > 1 {
            let action = self.session.move_selection(1);
            self.emit_action_ui(&emitter, action).await;
        }
        Ok(())
    }

    async fn candidate_clicked(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        index: u32,
        _button: u32,
        _state: u32,
    ) -> fdo::Result<()> {
        if let Some(action) = self.session.select_candidate_at(index as usize) {
            self.emit_action_ui(&emitter, action).await;
            self.flush_selections_to_disk();
        }
        Ok(())
    }

    async fn property_activate(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        prop_name: String,
        prop_state: u32,
    ) -> fdo::Result<()> {
        let checked = prop_state == 1;
        if let Some(layout) = prop_name.strip_prefix("layout.") {
            if self.session.switch_layout(layout).is_ok() {
                self.layout_id = layout.to_string();
                self.session.config_mut().english_passthrough = false;
                self.settings.active_layout = self.layout_id.clone();
                self.settings.english_passthrough = false;
                save_settings(&self.settings);
                self.last_cfg_mtime = config_mtime();
            }
        } else {
            match prop_name.as_str() {
                "toggle.english_passthrough" => {
                    self.session.reset();
                    self.session.config_mut().english_passthrough = checked;
                    self.settings.english_passthrough = checked;
                    save_settings(&self.settings);
                    self.last_cfg_mtime = config_mtime();
                }
                "toggle.preview" => {
                    self.settings.preview_enabled = checked;
                    if !checked {
                        self.settings.suggestions_enabled = false;
                        self.settings.enter_commits_without_newline = false;
                    }
                    apply_settings_to_session(&mut self.session, &self.settings);
                    save_settings(&self.settings);
                }
                "toggle.suggestions" => {
                    self.settings.suggestions_enabled = checked;
                    if checked {
                        self.settings.preview_enabled = true;
                    }
                    apply_settings_to_session(&mut self.session, &self.settings);
                    save_settings(&self.settings);
                }
                "toggle.autocorrect" => {
                    self.settings.autocorrect_enabled = checked;
                    apply_settings_to_session(&mut self.session, &self.settings);
                    save_settings(&self.settings);
                }
                "toggle.ascii_digits" => {
                    self.settings.ascii_digits = checked;
                    apply_settings_to_session(&mut self.session, &self.settings);
                    save_settings(&self.settings);
                }
                "toggle.newline" => {
                    self.settings.enter_commits_without_newline = checked;
                    apply_settings_to_session(&mut self.session, &self.settings);
                    save_settings(&self.settings);
                }
                "toggle.orientation" => {
                    self.settings.lookup_orientation = i32::from(checked);
                    save_settings(&self.settings);
                }
                "toggle.dark_theme" => {
                    self.settings.dark_theme = checked;
                    self.settings.theme = if checked {
                        ThemeTokens::dark()
                    } else {
                        ThemeTokens::light()
                    };
                    save_settings(&self.settings);
                    self.last_cfg_mtime = config_mtime();
                }
                _ => {}
            }
        }

        self.sync_live_state();
        let props = ibus_prop_list(&self.build_properties());
        let _ = Self::register_properties(&emitter, props).await;
        Ok(())
    }

    async fn set_capabilities(&mut self, _caps: u32) -> fdo::Result<()> {
        Ok(())
    }

    async fn destroy(&mut self) -> fdo::Result<()> {
        self.session.reset();
        self.flush_selections_to_disk();
        Ok(())
    }

    #[zbus(signal)]
    async fn commit_text(emitter: &SignalEmitter<'_>, text: OwnedVariant) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn update_preedit_text(
        emitter: &SignalEmitter<'_>,
        text: OwnedVariant,
        cursor_pos: u32,
        visible: bool,
        mode: u32,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn hide_preedit_text(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn update_auxiliary_text(
        emitter: &SignalEmitter<'_>,
        text: OwnedVariant,
        visible: bool,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn hide_auxiliary_text(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn update_lookup_table(
        emitter: &SignalEmitter<'_>,
        lookup_table: OwnedVariant,
        visible: bool,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn hide_lookup_table(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn register_properties(
        emitter: &SignalEmitter<'_>,
        props: OwnedVariant,
    ) -> zbus::Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keypad_keysyms_map_to_ascii_equivalents() {
        assert_eq!(map_printable_or_keypad_keyval(XK_KP_0), Some('0'));
        assert_eq!(map_printable_or_keypad_keyval(XK_KP_9), Some('9'));
        assert_eq!(map_printable_or_keypad_keyval(XK_KP_ADD), Some('+'));
        assert_eq!(map_printable_or_keypad_keyval(XK_KP_DECIMAL), Some('.'));
        assert_eq!(map_printable_or_keypad_keyval(0x0061), Some('a'));
    }

    #[test]
    fn properties_and_lookup_table_serialize_cleanly() {
        let engine = KeyMyIBusEngine::new("keymy-avro");
        let props = ibus_prop_list(&engine.build_properties());
        assert!(!format!("{props:?}").is_empty());

        let table = ibus_lookup_table(&["আমি".into(), "আমার".into()], 8, 0, 0, true);
        assert!(!format!("{table:?}").is_empty());
    }

    #[test]
    fn all_linux_ibus_engines_output_unicode_bangla() {
        for (engine_name, key) in [
            ("keymy-avro", "a"),
            ("keymy-bijoy", "j"),
            ("keymy-unijoy", "j"),
            ("keymy-probhat", "k"),
            ("keymy-national", "k"),
        ] {
            let mut engine = KeyMyIBusEngine::new(engine_name);
            assert!(!engine.session.config().bijoy_ansi_output);
            let action = engine.session.process_key(key, KeyModifiers::default());
            let out = action.commit.unwrap_or(action.preedit);
            assert!(
                out.chars().any(keymy_core::UnicodeUtils::is_bangla_char),
                "expected Unicode Bangla for {engine_name}, got {out:?}"
            );
        }
    }
}
