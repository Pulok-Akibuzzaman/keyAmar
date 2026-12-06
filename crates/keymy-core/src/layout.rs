//! Fixed keyboard layout engine (Bijoy Classic, Probhat, National/Jatiya,
//! and custom JSON/TOML layouts).

use crate::unicode::UnicodeUtils;
use crate::CoreError;
use hashbrown::HashMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[cfg(feature = "bundled-assets")]
const BIJOY_TOML: &str = include_str!("../../../layouts/bijoy-classic.toml");
#[cfg(feature = "bundled-assets")]
const UNIJOY_TOML: &str = include_str!("../../../layouts/unijoy.toml");
#[cfg(feature = "bundled-assets")]
const PROBHAT_TOML: &str = include_str!("../../../layouts/probhat.toml");
#[cfg(feature = "bundled-assets")]
const NATIONAL_TOML: &str = include_str!("../../../layouts/national-jatiya.toml");

/// How dependent vowel signs (kars) behave in a fixed layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum KarReordering {
    /// Kars are emitted directly in logical Unicode order (Probhat, National).
    #[default]
    Logical,
    /// Pre-base kars (`ি`, `ে`, `ৈ`) typed before a consonant are buffered and
    /// placed after the next consonant (Bijoy Classic workflow).
    VisualBeforeConsonant,
}

/// Layout category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LayoutKind {
    #[default]
    Fixed,
}

/// Declarative fixed keyboard layout schema loadable from TOML or JSON.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutDefinition {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub author: String,
    pub version: String,
    #[serde(default)]
    pub kind: LayoutKind,
    #[serde(default)]
    pub kar_reordering: KarReordering,
    #[serde(default)]
    pub hasanta_key: Option<String>,
    #[serde(default)]
    pub reph_key: Option<String>,
    #[serde(default)]
    pub normal: BTreeMap<String, String>,
    #[serde(default)]
    pub shift: BTreeMap<String, String>,
    #[serde(default)]
    pub alt_gr: BTreeMap<String, String>,
    #[serde(default)]
    pub shift_alt_gr: BTreeMap<String, String>,
}

/// Input modifier state passed by platform wrappers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyModifiers {
    pub shift: bool,
    pub alt_gr: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// Result produced by [`LayoutEngine::process_key`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutOutput {
    /// Commit finalized Unicode text directly to the active text field.
    Commit(String),
    /// Hold a pending pre-base kar (`ি`, `ে`, `ৈ`) as preedit until the consonant arrives.
    Preedit(String),
    /// Key is not mapped by the active layout; forward unmodified to the OS/browser.
    PassThrough,
}

/// Stateful fixed-layout processor managing loaded layouts and Bijoy pre-base kar buffering.
#[derive(Debug, Clone)]
pub struct LayoutEngine {
    layouts: HashMap<String, LayoutDefinition>,
    active_id: String,
    pending_pre_kar: Option<char>,
}

impl LayoutEngine {
    /// Creates an engine preloaded with Bijoy Classic, Probhat, and National (Jatiya).
    #[cfg(feature = "bundled-assets")]
    pub fn bundled() -> Result<Self, CoreError> {
        let mut engine = Self {
            layouts: HashMap::new(),
            active_id: "bijoy-classic".to_string(),
            pending_pre_kar: None,
        };
        engine.register_toml(BIJOY_TOML)?;
        engine.register_toml(UNIJOY_TOML)?;
        engine.register_toml(PROBHAT_TOML)?;
        engine.register_toml(NATIONAL_TOML)?;
        Ok(engine)
    }

    /// Creates an empty engine without bundled layouts.
    #[must_use]
    pub fn empty(default_id: impl Into<String>) -> Self {
        Self {
            layouts: HashMap::new(),
            active_id: default_id.into(),
            pending_pre_kar: None,
        }
    }

    /// Parses and registers a custom layout from TOML.
    pub fn register_toml(&mut self, toml_str: &str) -> Result<String, CoreError> {
        let def: LayoutDefinition = toml::from_str(toml_str)
            .map_err(|err| CoreError::InvalidLayout(format!("TOML parse error: {err}")))?;
        let id = def.id.clone();
        self.layouts.insert(id.clone(), def);
        Ok(id)
    }

    /// Parses and registers a custom layout from JSON.
    pub fn register_json(&mut self, json_str: &str) -> Result<String, CoreError> {
        let def: LayoutDefinition = serde_json::from_str(json_str)
            .map_err(|err| CoreError::InvalidLayout(format!("JSON parse error: {err}")))?;
        let id = def.id.clone();
        self.layouts.insert(id.clone(), def);
        Ok(id)
    }

    /// Switches the active fixed layout by ID (`"bijoy-classic"`, `"probhat"`, `"national-jatiya"`).
    pub fn switch_layout(&mut self, id: &str) -> Result<(), CoreError> {
        if !self.layouts.contains_key(id) {
            return Err(CoreError::UnknownLayout(id.to_string()));
        }
        self.reset();
        self.active_id = id.to_string();
        Ok(())
    }

    /// Returns the active layout definition.
    #[must_use]
    pub fn active_layout(&self) -> Option<&LayoutDefinition> {
        self.layouts.get(&self.active_id)
    }

    /// Lists all registered layout `(id, name)` pairs sorted by ID.
    #[must_use]
    pub fn available_layouts(&self) -> Vec<(&str, &str)> {
        let mut items: Vec<(&str, &str)> = self
            .layouts
            .values()
            .map(|d| (d.id.as_str(), d.name.as_str()))
            .collect();
        items.sort_by_key(|(id, _)| *id);
        items
    }

    /// Clears any buffered pre-base kar state.
    pub fn reset(&mut self) {
        self.pending_pre_kar = None;
    }

    /// Flushes a dangling pre-base kar if the user presses space, Enter, or moves focus.
    pub fn flush_pending(&mut self) -> Option<String> {
        self.pending_pre_kar.take().map(|k| k.to_string())
    }

    /// Processes a single key event against the active fixed layout.
    pub fn process_key(&mut self, key_label: &str, mods: KeyModifiers) -> LayoutOutput {
        // Never intercept OS shortcuts (Ctrl+C, Alt+Tab, etc.).
        if mods.ctrl || (mods.alt && !mods.alt_gr) {
            return LayoutOutput::PassThrough;
        }

        let Some(layout) = self.layouts.get(&self.active_id) else {
            return LayoutOutput::PassThrough;
        };

        let mapped = match (mods.shift, mods.alt_gr) {
            (true, true) => layout.shift_alt_gr.get(key_label),
            (false, true) => layout.alt_gr.get(key_label),
            (true, false) => layout
                .shift
                .get(key_label)
                .or_else(|| layout.shift.get(&key_label.to_uppercase())),
            (false, false) => layout.normal.get(key_label),
        };

        let Some(raw_output) = mapped.cloned() else {
            return LayoutOutput::PassThrough;
        };

        if layout.kar_reordering == KarReordering::VisualBeforeConsonant {
            return self.process_visual_kar_order(&raw_output);
        }

        LayoutOutput::Commit(UnicodeUtils::normalize(&raw_output))
    }

    fn process_visual_kar_order(&mut self, mapped: &str) -> LayoutOutput {
        let mut chars = mapped.chars();
        let first = chars.next();
        let is_single_char = chars.next().is_none();

        if let (Some(ch), true) = (first, is_single_char) {
            if UnicodeUtils::is_pre_base_kar(ch) && self.pending_pre_kar.is_none() {
                self.pending_pre_kar = Some(ch);
                return LayoutOutput::Preedit(ch.to_string());
            }

            if let Some(pre_kar) = self.pending_pre_kar.take() {
                if UnicodeUtils::is_consonant(ch) {
                    let mut out = String::with_capacity(8);
                    out.push(ch);
                    out.push(pre_kar);
                    return LayoutOutput::Commit(UnicodeUtils::normalize(&out));
                }
                // Non-consonant arrived: flush pending pre-kar before the new character.
                let mut out = String::new();
                out.push(pre_kar);
                out.push(ch);
                return LayoutOutput::Commit(UnicodeUtils::normalize(&out));
            }
        }

        if let Some(pre_kar) = self.pending_pre_kar.take() {
            let mut out = mapped.to_string();
            out.push(pre_kar);
            return LayoutOutput::Commit(UnicodeUtils::normalize(&out));
        }

        LayoutOutput::Commit(UnicodeUtils::normalize(mapped))
    }
}
