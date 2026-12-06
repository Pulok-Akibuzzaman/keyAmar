//! `org.freedesktop.IBus.Engine` implementation in pure Rust using `zbus`.

use crate::ibus_types::{ibus_lookup_table, ibus_text};
use banglakey_core::{BanglaKeySession, KeyModifiers};
use zbus::{fdo, interface, object_server::SignalEmitter, zvariant::OwnedValue};

// X11 / IBus modifier bitmasks (from <ibuskeysyms.h> / <ibustypes.h>).
const IBUS_SHIFT_MASK: u32 = 1 << 0;
const IBUS_CONTROL_MASK: u32 = 1 << 2;
const IBUS_MOD1_MASK: u32 = 1 << 3;
const IBUS_MOD5_MASK: u32 = 1 << 7; // AltGr
const IBUS_RELEASE_MASK: u32 = 1 << 30;

// Common X11 keysyms.
const XK_BACKSPACE: u32 = 0xFF08;
const XK_RETURN: u32 = 0xFF0D;
const XK_ESCAPE: u32 = 0xFF1B;
const XK_SPACE: u32 = 0x0020;

/// Stateful IBus engine instance created by `BanglaKeyFactory`.
pub struct BanglaKeyIBusEngine {
    session: BanglaKeySession,
    layout_id: String,
    active_candidates: Vec<String>,
}

impl BanglaKeyIBusEngine {
    pub fn new(engine_name: &str) -> Self {
        let mut session = BanglaKeySession::new().expect("bundled BanglaKey core valid");
        let layout_id = match engine_name {
            "banglakey-bijoy" => "bijoy-classic",
            "banglakey-probhat" => "probhat",
            "banglakey-national" => "national-jatiya",
            _ => "avro-phonetic",
        };
        let _ = session.switch_layout(layout_id);
        Self {
            session,
            layout_id: layout_id.to_string(),
            active_candidates: Vec::new(),
        }
    }
}

#[interface(name = "org.freedesktop.IBus.Engine")]
impl BanglaKeyIBusEngine {
    async fn process_key_event(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        keyval: u32,
        _keycode: u32,
        state: u32,
    ) -> fdo::Result<bool> {
        // Ignore key-release events.
        if (state & IBUS_RELEASE_MASK) != 0 {
            return Ok(false);
        }

        let mods = KeyModifiers {
            shift: (state & IBUS_SHIFT_MASK) != 0,
            ctrl: (state & IBUS_CONTROL_MASK) != 0,
            alt: (state & IBUS_MOD1_MASK) != 0,
            alt_gr: (state & IBUS_MOD5_MASK) != 0,
        };

        if keyval == XK_ESCAPE {
            self.session.reset();
            self.active_candidates.clear();
            let _ = Self::hide_preedit_text(&emitter).await;
            let _ = Self::hide_lookup_table(&emitter).await;
            return Ok(false);
        }

        if keyval == XK_RETURN {
            if let Some(committed) = self.session.commit() {
                self.active_candidates.clear();
                let _ = Self::hide_preedit_text(&emitter).await;
                let _ = Self::hide_lookup_table(&emitter).await;
                let _ = Self::commit_text(&emitter, ibus_text(&committed)).await;
            }
            return Ok(false);
        }

        let action = if keyval == XK_BACKSPACE {
            self.session.backspace()
        } else if keyval == XK_SPACE {
            self.session.process_key(" ", mods)
        } else if (0x0021..=0x007E).contains(&keyval) {
            let ch = char::from_u32(keyval).unwrap_or_default();
            let mut label = [0u8; 4];
            let s = ch.encode_utf8(&mut label);
            self.session.process_key(s, mods)
        } else {
            return Ok(false);
        };

        if !action.consumed {
            return Ok(false);
        }

        if let Some(commit) = action.commit {
            let _ = Self::hide_preedit_text(&emitter).await;
            let _ = Self::hide_lookup_table(&emitter).await;
            self.active_candidates.clear();
            let _ = Self::commit_text(&emitter, ibus_text(&commit)).await;
        } else if action.preedit.is_empty() {
            let _ = Self::hide_preedit_text(&emitter).await;
            let _ = Self::hide_lookup_table(&emitter).await;
            self.active_candidates.clear();
        } else {
            let cursor = action.preedit.chars().count() as u32;
            let _ = Self::update_preedit_text(&emitter, ibus_text(&action.preedit), cursor, true, 0)
                .await;

            self.active_candidates = action
                .suggestions
                .iter()
                .map(|s| s.word.clone())
                .collect();
            if self.active_candidates.is_empty() {
                let _ = Self::hide_lookup_table(&emitter).await;
            } else {
                let table = ibus_lookup_table(&self.active_candidates, 5, 0);
                let _ = Self::update_lookup_table(&emitter, table, true).await;
            }
        }

        Ok(true)
    }

    async fn focus_in(&mut self) -> fdo::Result<()> {
        let _ = &self.layout_id;
        Ok(())
    }

    async fn focus_out(&mut self, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) -> fdo::Result<()> {
        if let Some(pending) = self.session.commit() {
            let _ = Self::commit_text(&emitter, ibus_text(&pending)).await;
        }
        self.active_candidates.clear();
        let _ = Self::hide_preedit_text(&emitter).await;
        let _ = Self::hide_lookup_table(&emitter).await;
        Ok(())
    }

    async fn reset(&mut self, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) -> fdo::Result<()> {
        self.session.reset();
        self.active_candidates.clear();
        let _ = Self::hide_preedit_text(&emitter).await;
        let _ = Self::hide_lookup_table(&emitter).await;
        Ok(())
    }

    async fn enable(&mut self) -> fdo::Result<()> {
        Ok(())
    }

    async fn disable(&mut self) -> fdo::Result<()> {
        self.session.reset();
        Ok(())
    }

    async fn candidate_clicked(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        index: u32,
        _button: u32,
        _state: u32,
    ) -> fdo::Result<()> {
        if let Some(word) = self.active_candidates.get(index as usize).cloned() {
            let committed = self.session.select_suggestion(&word);
            self.active_candidates.clear();
            let _ = Self::hide_preedit_text(&emitter).await;
            let _ = Self::hide_lookup_table(&emitter).await;
            let _ = Self::commit_text(&emitter, ibus_text(&committed)).await;
        }
        Ok(())
    }

    async fn property_activate(&mut self, prop_name: String, _prop_state: u32) -> fdo::Result<()> {
        if let Some(layout) = prop_name.strip_prefix("layout.") {
            let _ = self.session.switch_layout(layout);
            self.layout_id = layout.to_string();
        }
        Ok(())
    }

    async fn set_capabilities(&mut self, _caps: u32) -> fdo::Result<()> {
        Ok(())
    }

    async fn destroy(&mut self) -> fdo::Result<()> {
        self.session.reset();
        Ok(())
    }

    #[zbus(signal, name = "CommitText")]
    async fn commit_text(emitter: &SignalEmitter<'_>, text: OwnedValue) -> zbus::Result<()>;

    #[zbus(signal, name = "UpdatePreeditText")]
    async fn update_preedit_text(
        emitter: &SignalEmitter<'_>,
        text: OwnedValue,
        cursor_pos: u32,
        visible: bool,
        mode: u32,
    ) -> zbus::Result<()>;

    #[zbus(signal, name = "HidePreeditText")]
    async fn hide_preedit_text(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal, name = "UpdateLookupTable")]
    async fn update_lookup_table(
        emitter: &SignalEmitter<'_>,
        lookup_table: OwnedValue,
        visible: bool,
    ) -> zbus::Result<()>;

    #[zbus(signal, name = "HideLookupTable")]
    async fn hide_lookup_table(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}
