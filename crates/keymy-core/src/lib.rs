//! `keymy-core`: Shared 100% offline, privacy-first Bangla input engine.
//!
//! This crate powers Windows TSF, Linux IBus, Linux Fcitx5, Android JNI, and
//! WebAssembly targets with zero runtime network dependencies and zero `unsafe`.

#![forbid(unsafe_code)]

pub mod autocorrect;
pub mod converter;
pub mod editing;
pub mod emoji;
pub mod layout;
pub mod macros;
pub mod phonetic;
#[allow(unexpected_cfgs)]
pub mod privacy;
pub mod spellcheck;
pub mod suffix;
pub mod suggestion;
pub mod unicode;

pub use autocorrect::{AutocorrectEngine, AutocorrectMatch};
pub use converter::{bijoy_to_unicode, unicode_to_bijoy};
pub use editing::{
    decompose_conjunct_step, grapheme_clusters, grapheme_count, last_grapheme_cluster,
    pop_grapheme_cluster, trailing_grapheme_byte_len, trailing_grapheme_utf16_len,
    CompositionBuffer,
};
pub use emoji::{symbols_for_category, SymbolCategory, SymbolEntry, BUILTIN_SYMBOLS};
pub use layout::{
    KarReordering, KeyModifiers, LayoutDefinition, LayoutEngine, LayoutKind, LayoutOutput,
};
pub use macros::{MacroEngine, MacroEntry};
pub use phonetic::{MatchScope, MatchType, PhoneticEngine, PhoneticPattern, PhoneticRule};
pub use privacy::{PrivacyAssertion, PrivacyGuard, PrivacyManifest};
pub use spellcheck::{SpellCheckIssue, SpellChecker};
pub use suffix::SuffixEngine;
pub use suggestion::{
    damerau_levenshtein, fuzzy_phonetic_distance, is_bangla_confusion_pair, phonetic_skeleton,
    separate_padding, BigramPredictor, GlideKeyPos, GlideTypingEngine, Suggestion,
    SuggestionEngine, SuggestionSource, UserVocabularyTracker,
};
pub use unicode::UnicodeUtils;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, OnceLock};

/// Errors returned by `keymy-core` initialization or layout loading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    InvalidGrammar(String),
    InvalidLayout(String),
    InvalidDictionary(String),
    UnknownLayout(String),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGrammar(msg) => write!(f, "invalid phonetic grammar: {msg}"),
            Self::InvalidLayout(msg) => write!(f, "invalid layout definition: {msg}"),
            Self::InvalidDictionary(msg) => write!(f, "invalid offline dictionary: {msg}"),
            Self::UnknownLayout(id) => write!(f, "unknown layout id: {id}"),
        }
    }
}

impl std::error::Error for CoreError {}

/// Active input mode across all platforms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputMode {
    AvroPhonetic,
    Fixed(String),
}

/// Configurable offline session behavior (mirroring `ibus-avro` preferences plus extras).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionConfig {
    /// Show live preview / auxiliary window while composing.
    pub preview_enabled: bool,
    /// Show dictionary, phonetic-variant, and suffix suggestions.
    pub suggestions_enabled: bool,
    /// Apply offline autocorrect and emoticon preservation.
    pub autocorrect_enabled: bool,
    /// Dynamically inflect dictionary stems with Bangla suffixes.
    pub suffix_enabled: bool,
    /// Pass ASCII digits `0-9` through unchanged instead of converting to `০-৯`.
    pub ascii_digits: bool,
    /// Temporarily pass through all keystrokes as raw English without switching IME.
    pub english_passthrough: bool,
    /// When `true`, pressing `Enter` commits the active candidate without inserting a newline.
    pub enter_commits_without_newline: bool,
    /// When `true`, committed/preedit Bangla output is encoded as Bijoy Classic ANSI (SutonnyMJ).
    #[serde(default)]
    pub bijoy_ansi_output: bool,
    /// Maximum number of suggestion candidates per lookup.
    pub suggestion_limit: usize,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            preview_enabled: true,
            suggestions_enabled: true,
            autocorrect_enabled: true,
            suffix_enabled: true,
            ascii_digits: false,
            english_passthrough: false,
            enter_commits_without_newline: false,
            bijoy_ansi_output: false,
            suggestion_limit: 5,
        }
    }
}

/// Ephemeral in-memory session statistics (strictly zero keystroke logging).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionStats {
    pub words_committed: u64,
    pub bangla_chars_committed: u64,
    pub suggestions_accepted: u64,
    pub autocorrects_applied: u64,
}

/// Action emitted by [`KeyMySession`] after handling a keystroke.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyAction {
    /// Updated composition/preedit string to show inline with an underline.
    pub preedit: String,
    /// Text to commit permanently into the target application, if any.
    pub commit: Option<String>,
    /// Offline word suggestions ranked for the current composition buffer.
    pub suggestions: Vec<Suggestion>,
    /// Index of the currently highlighted candidate in `suggestions`.
    pub selected_index: usize,
    /// Auxiliary preview text (raw Roman buffer in phonetic mode) for IBus/host preview popups.
    pub auxiliary: String,
    /// `true` if keyAmar consumed the keystroke; `false` if the host should handle it.
    pub consumed: bool,
}

/// Shared offline candidate-popup theme tokens for Windows & Linux.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeTokens {
    pub name: String,
    pub background_hex: String,
    pub header_bg_hex: String,
    pub highlight_bg_hex: String,
    pub foreground_hex: String,
    pub muted_hex: String,
    pub highlight_fg_hex: String,
    pub border_hex: String,
}

impl Default for ThemeTokens {
    fn default() -> Self {
        Self::light()
    }
}

impl ThemeTokens {
    /// Default light theme tokens.
    #[must_use]
    pub fn light() -> Self {
        Self {
            name: "light".to_string(),
            background_hex: "#FFFFFF".to_string(),
            header_bg_hex: "#F5F2EE".to_string(),
            highlight_bg_hex: "#0969DA".to_string(),
            foreground_hex: "#241E17".to_string(),
            muted_hex: "#695547".to_string(),
            highlight_fg_hex: "#FFFFFF".to_string(),
            border_hex: "#D0C7BE".to_string(),
        }
    }

    /// Dark theme tokens.
    #[must_use]
    pub fn dark() -> Self {
        Self {
            name: "dark".to_string(),
            background_hex: "#141E2B".to_string(),
            header_bg_hex: "#1B293B".to_string(),
            highlight_bg_hex: "#1E64C8".to_string(),
            foreground_hex: "#F8FAF8".to_string(),
            muted_hex: "#94A3B8".to_string(),
            highlight_fg_hex: "#FFFFFF".to_string(),
            border_hex: "#334155".to_string(),
        }
    }
}

#[cfg(feature = "bundled-assets")]
struct SharedBundledAssets {
    phonetic: Arc<PhoneticEngine>,
    suggestions: Arc<SuggestionEngine>,
    autocorrect: Arc<AutocorrectEngine>,
    bigrams: Arc<BigramPredictor>,
    suffixes: Arc<SuffixEngine>,
}

#[cfg(feature = "bundled-assets")]
static SHARED_ASSETS: OnceLock<Result<SharedBundledAssets, CoreError>> = OnceLock::new();

#[cfg(feature = "bundled-assets")]
fn shared_bundled_assets() -> Result<&'static SharedBundledAssets, CoreError> {
    SHARED_ASSETS
        .get_or_init(|| {
            Ok(SharedBundledAssets {
                phonetic: Arc::new(PhoneticEngine::bundled()?),
                suggestions: Arc::new(SuggestionEngine::bundled()?),
                autocorrect: Arc::new(AutocorrectEngine::bundled()),
                bigrams: Arc::new(BigramPredictor::new()),
                suffixes: Arc::new(SuffixEngine::new()),
            })
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// High-level stateful keyboard session used uniformly by Windows, Linux, Android, Apple, and Web.
#[derive(Debug, Clone)]
pub struct KeyMySession {
    mode: InputMode,
    phonetic: Arc<PhoneticEngine>,
    layouts: LayoutEngine,
    suggestions: Arc<SuggestionEngine>,
    autocorrect: Arc<AutocorrectEngine>,
    macros: MacroEngine,
    bigrams: Arc<BigramPredictor>,
    user_vocab: UserVocabularyTracker,
    suffixes: Arc<SuffixEngine>,
    config: SessionConfig,
    stats: SessionStats,
    roman_buffer: String,
    composition: CompositionBuffer,
    active_candidates: Vec<Suggestion>,
    selected_index: usize,
    selections: BTreeMap<String, String>,
    last_committed_word: Option<String>,
}

impl KeyMySession {
    /// Initializes a session using the shared bundled offline layouts, Avro rules, and dictionary.
    #[cfg(feature = "bundled-assets")]
    pub fn new() -> Result<Self, CoreError> {
        let _token = PrivacyGuard::OFFLINE_TOKEN;
        let assets = shared_bundled_assets()?;
        Ok(Self {
            mode: InputMode::AvroPhonetic,
            phonetic: Arc::clone(&assets.phonetic),
            layouts: LayoutEngine::bundled()?,
            suggestions: Arc::clone(&assets.suggestions),
            autocorrect: Arc::clone(&assets.autocorrect),
            macros: MacroEngine::with_defaults(),
            bigrams: Arc::clone(&assets.bigrams),
            user_vocab: UserVocabularyTracker::new(),
            suffixes: Arc::clone(&assets.suffixes),
            config: SessionConfig::default(),
            stats: SessionStats::default(),
            roman_buffer: String::new(),
            composition: CompositionBuffer::new(),
            active_candidates: Vec::new(),
            selected_index: 0,
            selections: BTreeMap::new(),
            last_committed_word: None,
        })
    }

    /// Switches between `"avro-phonetic"` and any fixed layout (`"bijoy-classic"`, `"probhat"`, `"national-jatiya"`).
    pub fn switch_layout(&mut self, layout_id: &str) -> Result<(), CoreError> {
        self.reset();
        if layout_id == "avro-phonetic" || layout_id == "avro" {
            self.mode = InputMode::AvroPhonetic;
            return Ok(());
        }
        self.layouts.switch_layout(layout_id)?;
        self.mode = InputMode::Fixed(layout_id.to_string());
        Ok(())
    }

    /// Returns the active layout identifier.
    #[must_use]
    pub fn active_layout_id(&self) -> &str {
        match &self.mode {
            InputMode::AvroPhonetic => "avro-phonetic",
            InputMode::Fixed(id) => id.as_str(),
        }
    }

    /// Returns a reference to the active [`SessionConfig`].
    #[must_use]
    pub fn config(&self) -> &SessionConfig {
        &self.config
    }

    /// Returns a mutable reference to the active [`SessionConfig`].
    pub fn config_mut(&mut self) -> &mut SessionConfig {
        &mut self.config
    }

    /// Replaces the session configuration.
    pub fn set_config(&mut self, mut config: SessionConfig) {
        if config.suggestion_limit == 0 {
            config.suggestion_limit = 1;
        }
        self.config = config;
    }

    /// Toggles temporary English passthrough mode and resets any pending preedit.
    pub fn toggle_english_passthrough(&mut self) -> bool {
        self.reset();
        self.config.english_passthrough = !self.config.english_passthrough;
        self.config.english_passthrough
    }

    /// Returns ephemeral in-memory session statistics.
    #[must_use]
    pub fn stats(&self) -> SessionStats {
        self.stats
    }

    /// Returns the current Bangla preedit preview without altering state.
    #[must_use]
    pub fn current_preedit(&self) -> String {
        match &self.mode {
            InputMode::AvroPhonetic => {
                let uni = if let Some(selected) = self.active_candidates.get(self.selected_index) {
                    selected.word.clone()
                } else {
                    self.phonetic.convert(&self.roman_buffer)
                };
                self.encode_output(uni)
            }
            InputMode::Fixed(_) => String::new(),
        }
    }

    /// Returns the raw Roman auxiliary preview text while composing in phonetic mode.
    #[must_use]
    pub fn current_auxiliary(&self) -> &str {
        match &self.mode {
            InputMode::AvroPhonetic => &self.roman_buffer,
            InputMode::Fixed(_) => "",
        }
    }

    /// Exposes the underlying [`SuggestionEngine`] for direct offline queries.
    #[must_use]
    pub fn suggestion_engine(&self) -> &SuggestionEngine {
        &self.suggestions
    }

    /// Exposes the underlying [`AutocorrectEngine`] for custom offline rules.
    pub fn autocorrect_engine_mut(&mut self) -> &mut AutocorrectEngine {
        Arc::make_mut(&mut self.autocorrect)
    }

    /// Exposes the underlying [`LayoutEngine`] immutably to inspect keymaps.
    #[must_use]
    pub fn layout_engine(&self) -> &LayoutEngine {
        &self.layouts
    }

    /// Exposes the underlying [`LayoutEngine`] to register custom TOML/JSON layouts.
    pub fn layout_engine_mut(&mut self) -> &mut LayoutEngine {
        &mut self.layouts
    }

    /// Hot-reloads a custom TOML fixed layout definition and keeps active selection if matched.
    pub fn reload_layout_toml(&mut self, toml_str: &str) -> Result<String, CoreError> {
        self.layouts.register_toml(toml_str)
    }

    /// Hot-reloads a custom JSON fixed layout definition.
    pub fn reload_layout_json(&mut self, json_str: &str) -> Result<String, CoreError> {
        self.layouts.register_json(json_str)
    }

    /// Exposes the offline [`MacroEngine`] immutably.
    #[must_use]
    pub fn macro_engine(&self) -> &MacroEngine {
        &self.macros
    }

    /// Exposes the offline [`MacroEngine`] mutably for adding/loading user snippets.
    pub fn macro_engine_mut(&mut self) -> &mut MacroEngine {
        &mut self.macros
    }

    /// Exposes the local [`UserVocabularyTracker`] immutably.
    #[must_use]
    pub fn user_vocab(&self) -> &UserVocabularyTracker {
        &self.user_vocab
    }

    /// Exposes the local [`UserVocabularyTracker`] mutably.
    pub fn user_vocab_mut(&mut self) -> &mut UserVocabularyTracker {
        &mut self.user_vocab
    }

    /// Exposes the scalar-aware [`CompositionBuffer`].
    #[must_use]
    pub fn composition_buffer(&self) -> &CompositionBuffer {
        &self.composition
    }

    /// Predicts up to `limit` next words following the most recently committed word.
    #[must_use]
    pub fn predict_next_words(&self, limit: usize) -> Vec<Suggestion> {
        let Some(prev) = self.last_committed_word.as_deref() else {
            return Vec::new();
        };
        self.bigrams
            .predict_next(prev, Some(&self.user_vocab), limit)
    }

    /// Returns the UTF-8 byte length of the trailing grapheme cluster in `text_before_cursor`.
    #[must_use]
    pub fn smart_backspace_committed(text_before_cursor: &str) -> usize {
        trailing_grapheme_byte_len(text_before_cursor)
    }

    /// Returns the UTF-16 code-unit length of the trailing grapheme cluster in `text_before_cursor`.
    #[must_use]
    pub fn smart_backspace_committed_utf16(text_before_cursor: &str) -> usize {
        trailing_grapheme_utf16_len(text_before_cursor)
    }

    /// Exports learned `(roman -> bangla)` candidate selections as JSON for local disk persistence.
    pub fn export_selections_json(&self) -> Result<String, CoreError> {
        serde_json::to_string_pretty(&self.selections)
            .map_err(|err| CoreError::InvalidDictionary(format!("selection serialize error: {err}")))
    }

    /// Imports previously saved `(roman -> bangla)` candidate selections from local JSON.
    pub fn import_selections_json(&mut self, json: &str) -> Result<(), CoreError> {
        let parsed: BTreeMap<String, String> = serde_json::from_str(json)
            .map_err(|err| CoreError::InvalidDictionary(format!("selection parse error: {err}")))?;
        self.selections.extend(parsed);
        Ok(())
    }

    /// Exports local unigram & bigram vocabulary frequencies as JSON for local persistence.
    pub fn export_user_vocab_json(&self) -> Result<String, CoreError> {
        self.user_vocab.export_json()
    }

    /// Imports previously saved local unigram & bigram vocabulary frequencies from JSON.
    pub fn import_user_vocab_json(&mut self, json: &str) -> Result<(), CoreError> {
        self.user_vocab.import_json(json)
    }

    /// Moves candidate highlight by `delta` (`+1` next, `-1` previous) with wrap-around
    /// and updates the live preedit and selection memory.
    pub fn move_selection(&mut self, delta: isize) -> KeyAction {
        if self.active_candidates.is_empty() {
            return self.unconsumed();
        }
        let len = self.active_candidates.len() as isize;
        let next = (self.selected_index as isize + delta).rem_euclid(len) as usize;
        self.selected_index = next;

        if let Some(chosen) = self.active_candidates.get(next).map(|s| s.word.clone()) {
            self.record_selection_for_current(&chosen);
        }

        KeyAction {
            preedit: self.current_preedit(),
            commit: None,
            suggestions: self.active_candidates.clone(),
            selected_index: self.selected_index,
            auxiliary: self.roman_buffer.clone(),
            consumed: true,
        }
    }

    /// Commits a candidate at `index` (e.g., lookup-table click or quick-select key).
    pub fn select_candidate_at(&mut self, index: usize) -> Option<KeyAction> {
        let word = self.active_candidates.get(index)?.word.clone();
        let committed = self.select_suggestion(&word);
        Some(KeyAction {
            preedit: String::new(),
            commit: Some(committed),
            suggestions: Vec::new(),
            selected_index: 0,
            auxiliary: String::new(),
            consumed: true,
        })
    }

    /// Processes a single character/key label with modifier flags.
    pub fn process_key(&mut self, key_label: &str, mods: KeyModifiers) -> KeyAction {
        if self.config.english_passthrough || mods.ctrl || (mods.alt && !mods.alt_gr) {
            return KeyAction {
                preedit: self.current_preedit(),
                commit: None,
                suggestions: self.active_candidates.clone(),
                selected_index: self.selected_index,
                auxiliary: self.roman_buffer.clone(),
                consumed: false,
            };
        }

        match &self.mode {
            InputMode::AvroPhonetic => self.process_phonetic_key(key_label),
            InputMode::Fixed(_) => self.process_fixed_key(key_label, mods),
        }
    }

    fn process_phonetic_key(&mut self, key_label: &str) -> KeyAction {
        let mut chars = key_label.chars();
        let Some(ch) = chars.next() else {
            return self.unconsumed();
        };
        if chars.next().is_some() {
            return self.unconsumed();
        }

        // Optional ASCII digits mode for coding, numbers, and passwords.
        if self.config.ascii_digits && ch.is_ascii_digit() {
            if let Some(pending) = self.commit() {
                let mut combined = pending;
                combined.push(ch);
                return KeyAction {
                    preedit: String::new(),
                    commit: Some(combined),
                    suggestions: Vec::new(),
                    selected_index: 0,
                    auxiliary: String::new(),
                    consumed: true,
                };
            }
            return self.unconsumed();
        }

        let in_emoticon_prefix =
            self.roman_buffer.starts_with(':') || self.roman_buffer.starts_with(';');
        let emoticon_follow_char = in_emoticon_prefix
            && matches!(
                ch,
                '-' | ')' | '(' | 'D' | 'P' | 'p' | 'O' | '|' | '/' | '*' | '\''
            );

        // Word-composing ASCII characters stay in the phonetic preedit buffer.
        if ch.is_ascii_alphanumeric()
            || matches!(ch, '^' | '`' | ',' | ':' | '.' | '$')
            || (ch == ';' && self.roman_buffer.is_empty())
            || emoticon_follow_char
        {
            if self.roman_buffer.len() < 64 {
                self.roman_buffer.push(ch);
            }
            return self.refresh_phonetic_candidates();
        }

        // Delimiters (space, newline, punctuation) commit current selected candidate + delimiter.
        let (commit_uni, was_autocorrect) = self.resolve_active_word_and_clear();
        if ch == ' ' {
            let mut commit_text = self.encode_output(commit_uni);
            commit_text.push(' ');
            self.record_commit_stats(&commit_text, was_autocorrect);
            return KeyAction {
                preedit: String::new(),
                commit: Some(commit_text),
                suggestions: Vec::new(),
                selected_index: 0,
                auxiliary: String::new(),
                consumed: true,
            };
        }

        if commit_uni.is_empty() {
            return self.unconsumed();
        }

        let mut commit_text = self.encode_output(commit_uni);
        commit_text.push(ch);
        self.record_commit_stats(&commit_text, was_autocorrect);
        KeyAction {
            preedit: String::new(),
            commit: Some(commit_text),
            suggestions: Vec::new(),
            selected_index: 0,
            auxiliary: String::new(),
            consumed: true,
        }
    }

    fn process_fixed_key(&mut self, key_label: &str, mods: KeyModifiers) -> KeyAction {
        if self.config.ascii_digits {
            if let Some(ch) = key_label.chars().next() {
                if key_label.len() == 1 && ch.is_ascii_digit() {
                    if let Some(dangling) = self.layouts.flush_pending() {
                        let mut out = self.encode_output(dangling);
                        out.push(ch);
                        return KeyAction {
                            preedit: String::new(),
                            commit: Some(out),
                            suggestions: Vec::new(),
                            selected_index: 0,
                            auxiliary: String::new(),
                            consumed: true,
                        };
                    }
                    return self.unconsumed();
                }
            }
        }

        match self.layouts.process_key(key_label, mods) {
            LayoutOutput::Commit(text) => {
                let suggestions = if self.config.suggestions_enabled {
                    self.suggestions
                        .suggest(&text, None, None, self.config.suggestion_limit)
                } else {
                    Vec::new()
                };
                self.record_commit_stats(&text, false);
                KeyAction {
                    preedit: String::new(),
                    commit: Some(self.encode_output(text)),
                    suggestions,
                    selected_index: 0,
                    auxiliary: String::new(),
                    consumed: true,
                }
            }
            LayoutOutput::Preedit(preedit) => KeyAction {
                preedit: self.encode_output(preedit),
                commit: None,
                suggestions: Vec::new(),
                selected_index: 0,
                auxiliary: String::new(),
                consumed: true,
            },
            LayoutOutput::PassThrough => {
                if let Some(dangling) = self.layouts.flush_pending() {
                    return KeyAction {
                        preedit: String::new(),
                        commit: Some(self.encode_output(dangling)),
                        suggestions: Vec::new(),
                        selected_index: 0,
                        auxiliary: String::new(),
                        consumed: false,
                    };
                }
                self.unconsumed()
            }
        }
    }

    /// Handles Backspace inside an active preedit buffer.
    /// Returns `consumed = false` when buffer is empty so the host deletes committed text.
    pub fn backspace(&mut self) -> KeyAction {
        match &self.mode {
            InputMode::AvroPhonetic => {
                if self.roman_buffer.pop().is_none() {
                    return self.unconsumed();
                }
                if self.roman_buffer.is_empty() {
                    self.active_candidates.clear();
                    self.selected_index = 0;
                    return KeyAction {
                        preedit: String::new(),
                        commit: None,
                        suggestions: Vec::new(),
                        selected_index: 0,
                        auxiliary: String::new(),
                        consumed: true,
                    };
                }
                self.refresh_phonetic_candidates()
            }
            InputMode::Fixed(_) => {
                if self.layouts.flush_pending().is_some() {
                    return KeyAction {
                        preedit: String::new(),
                        commit: None,
                        suggestions: Vec::new(),
                        selected_index: 0,
                        auxiliary: String::new(),
                        consumed: true,
                    };
                }
                self.unconsumed()
            }
        }
    }

    /// Flushes and commits any active composition buffer (e.g., on Enter or FocusOut).
    pub fn commit(&mut self) -> Option<String> {
        match &self.mode {
            InputMode::AvroPhonetic => {
                if self.roman_buffer.is_empty() {
                    return None;
                }
                let (text, was_autocorrect) = self.resolve_active_word_and_clear();
                self.record_commit_stats(&text, was_autocorrect);
                Some(self.encode_output(text))
            }
            InputMode::Fixed(_) => self.layouts.flush_pending().map(|t| self.encode_output(t)),
        }
    }

    /// Commits a user-selected dictionary suggestion, learns it for the active Roman
    /// buffer, and resets composition state.
    pub fn select_suggestion(&mut self, word: &str) -> String {
        let normalized = UnicodeUtils::normalize(word);
        self.record_selection_for_current(&normalized);
        self.stats.suggestions_accepted += 1;
        self.record_commit_stats(&normalized, false);
        self.reset();
        self.encode_output(normalized)
    }

    fn encode_output(&self, text: String) -> String {
        if self.config.bijoy_ansi_output {
            unicode_to_bijoy(&text)
        } else {
            text
        }
    }

    /// Discards any pending preedit state.
    pub fn reset(&mut self) {
        self.roman_buffer.clear();
        self.composition.clear();
        self.active_candidates.clear();
        self.selected_index = 0;
        self.layouts.reset();
    }

    fn refresh_phonetic_candidates(&mut self) -> KeyAction {
        let raw = self.roman_buffer.clone();
        let (begin_pad, middle, end_pad) = separate_padding(&raw);
        let begin_bn = self.phonetic.convert(begin_pad);
        let end_bn = self.phonetic.convert(end_pad);
        let exact_phonetic = self.phonetic.convert(&raw);

        let mut candidates: Vec<Suggestion> = Vec::new();
        let mut exact_autocorrect = false;

        // 0. Exact or prefix offline macro expansion (e.g., `;addr`, `;bd`).
        if let Some(macro_entry) = self.macros.lookup(&raw) {
            exact_autocorrect = true;
            candidates.push(Suggestion {
                word: macro_entry.expansion.clone(),
                frequency: u32::MAX,
                source: SuggestionSource::MacroExpansion,
            });
        } else if raw.starts_with(';') {
            for macro_entry in self.macros.prefix_matches(&raw, 3) {
                candidates.push(Suggestion {
                    word: macro_entry.expansion.clone(),
                    frequency: u32::MAX - 2,
                    source: SuggestionSource::MacroExpansion,
                });
            }
        }

        if !exact_autocorrect && self.config.autocorrect_enabled {
            if let Some(ac) = self.autocorrect.lookup(&raw, middle) {
                if ac.exact {
                    exact_autocorrect = true;
                    candidates.push(Suggestion {
                        word: ac.text,
                        frequency: u32::MAX,
                        source: SuggestionSource::Autocorrect,
                    });
                } else {
                    candidates.push(Suggestion {
                        word: format!("{begin_bn}{}{end_bn}", ac.text),
                        frequency: u32::MAX,
                        source: SuggestionSource::Autocorrect,
                    });
                }
            }
        }

        if self.config.suggestions_enabled && !middle.is_empty() && !exact_autocorrect {
            let middle_bn = self.phonetic.convert(middle);
            let raw_suggestions = self.suggestions.suggest_with_user_vocab(
                &middle_bn,
                Some(middle),
                Some(&self.phonetic),
                Some(&self.user_vocab),
                self.config.suggestion_limit.max(1),
            );
            for mut item in raw_suggestions {
                if !self.config.suffix_enabled && item.source == SuggestionSource::SuffixInflection
                {
                    continue;
                }
                if !begin_bn.is_empty() || !end_bn.is_empty() {
                    item.word = format!("{begin_bn}{}{end_bn}", item.word);
                }
                if !candidates.iter().any(|c| c.word == item.word) {
                    candidates.push(item);
                }
            }
        }

        if !exact_phonetic.is_empty() && !candidates.iter().any(|c| c.word == exact_phonetic) {
            candidates.push(Suggestion {
                word: exact_phonetic,
                frequency: 0,
                source: SuggestionSource::PhoneticExact,
            });
        }

        // Check learned user selection (including suffix-inherited root selections).
        let mut selected_idx = 0;
        if self.config.suggestions_enabled && !middle.is_empty() && !exact_autocorrect {
            if let Some(learned_middle) = self.lookup_learned_selection(middle) {
                let learned_full = format!("{begin_bn}{learned_middle}{end_bn}");
                if let Some(pos) = candidates.iter().position(|c| c.word == learned_full) {
                    selected_idx = pos;
                } else {
                    candidates.insert(
                        0,
                        Suggestion {
                            word: learned_full,
                            frequency: u32::MAX,
                            source: SuggestionSource::UserLearned,
                        },
                    );
                    selected_idx = 0;
                }
            }
        }

        candidates.truncate(self.config.suggestion_limit.max(1));
        if selected_idx >= candidates.len() {
            selected_idx = 0;
        }

        self.active_candidates = candidates.clone();
        self.selected_index = selected_idx;

        let preedit = self.current_preedit();
        self.composition.set_text(&preedit);
        let emitted_suggestions = if self.config.suggestions_enabled {
            candidates
        } else {
            Vec::new()
        };

        KeyAction {
            preedit,
            commit: None,
            suggestions: emitted_suggestions,
            selected_index: selected_idx,
            auxiliary: raw,
            consumed: true,
        }
    }

    fn resolve_active_word_and_clear(&mut self) -> (String, bool) {
        let was_autocorrect = self
            .active_candidates
            .get(self.selected_index)
            .is_some_and(|s| {
                s.source == SuggestionSource::Autocorrect && s.word != self.roman_buffer
            });
        let text = if !self.roman_buffer.is_empty() {
            self.active_candidates
                .get(self.selected_index)
                .map(|s| s.word.clone())
                .unwrap_or_else(|| self.phonetic.convert(&self.roman_buffer))
        } else {
            String::new()
        };
        if !self.roman_buffer.is_empty() && !text.is_empty() {
            self.record_selection_for_current(&text);
        }
        self.roman_buffer.clear();
        self.active_candidates.clear();
        self.selected_index = 0;
        (text, was_autocorrect)
    }

    fn lookup_learned_selection(&self, middle: &str) -> Option<String> {
        let lower = middle.to_ascii_lowercase();
        if let Some(saved) = self.selections.get(middle).or_else(|| self.selections.get(&lower)) {
            return Some(saved.clone());
        }
        if self.config.suffix_enabled {
            for (stem_roman, suffix_bangla) in self.suffixes.split_candidates(middle) {
                let stem_lower = stem_roman.to_ascii_lowercase();
                if let Some(base_bangla) = self
                    .selections
                    .get(stem_roman)
                    .or_else(|| self.selections.get(&stem_lower))
                {
                    return Some(self.suffixes.attach_suffix(base_bangla, suffix_bangla));
                }
            }
        }
        None
    }

    fn record_selection_for_current(&mut self, full_word: &str) {
        let (_, middle, _) = separate_padding(&self.roman_buffer);
        if middle.is_empty() {
            return;
        }
        // Only persist selections that differ from default exact phonetic or come from explicit choice.
        let exact_middle = self.phonetic.convert(middle);
        if full_word != exact_middle || self.selections.contains_key(&middle.to_ascii_lowercase()) {
            self.selections
                .insert(middle.to_ascii_lowercase(), full_word.to_string());
        }
    }

    fn record_commit_stats(&mut self, committed: &str, was_autocorrect: bool) {
        let trimmed = committed.trim();
        if trimmed.is_empty() {
            return;
        }
        let clean_word = trimmed
            .trim_matches(|ch: char| ch.is_ascii_punctuation() || matches!(ch, '।' | '॥'));
        if !clean_word.is_empty() {
            self.user_vocab.record_word(clean_word);
            if let Some(prev) = self.last_committed_word.as_deref() {
                self.user_vocab.record_bigram(prev, clean_word);
            }
            self.last_committed_word = Some(clean_word.to_string());
        }
        self.stats.words_committed += 1;
        self.stats.bangla_chars_committed += trimmed
            .chars()
            .filter(|&ch| UnicodeUtils::is_bangla_char(ch))
            .count() as u64;
        if was_autocorrect {
            self.stats.autocorrects_applied += 1;
        }
    }

    fn unconsumed(&self) -> KeyAction {
        KeyAction {
            preedit: self.current_preedit(),
            commit: None,
            suggestions: Vec::new(),
            selected_index: 0,
            auxiliary: self.roman_buffer.clone(),
            consumed: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn privacy_guard_enforces_offline() {
        let _token = PrivacyGuard::OFFLINE_TOKEN;
        let manifest = PrivacyGuard::manifest();
        assert!(manifest.offline_only);
        assert!(manifest.zero_telemetry);
        assert!(manifest.zero_keylogging);
        assert!(manifest.zero_network_deps);
    }

    #[test]
    fn avro_phonetic_conversions() {
        let engine = PhoneticEngine::bundled().expect("bundled grammar");
        assert_eq!(engine.convert("ami"), "আমি");
        assert_eq!(engine.convert("omi"), "অমি");
        assert_eq!(engine.convert("bangla"), "বাংলা");
        assert_eq!(engine.convert("ami banglay gan gai"), "আমি বাংলায় গান গাই");
        assert_eq!(engine.convert("kShoma"), "ক্ষমা");
        assert_eq!(engine.convert("kkh"), "ক্ষ");
        assert_eq!(engine.convert("amar sOnar bangla"), "আমার সোনার বাংলা");
        assert_eq!(engine.convert("biggan"), "বিজ্ঞান");
    }

    #[test]
    fn unicode_conjuncts_and_kar_normalization() {
        assert_eq!(UnicodeUtils::join_conjunct(&['ক', 'ষ']), "ক্ষ");
        assert_eq!(UnicodeUtils::join_conjunct(&['জ', 'ঞ']), "জ্ঞ");
        assert_eq!(UnicodeUtils::apply_kar("অ", 'া'), "আ");
        assert_eq!(UnicodeUtils::normalize("অা"), "আ");
        assert_eq!(UnicodeUtils::normalize("ো"), "ো");
        let clusters = UnicodeUtils::orthographic_clusters("ক্ষিপ্ত");
        assert_eq!(clusters[0], "ক্ষি");
    }

    #[test]
    fn bijoy_visual_pre_kar_reordering_and_conjunct() {
        let mut session = KeyMySession::new().expect("session init");
        session.switch_layout("bijoy-classic").expect("bijoy layout");

        // Typing 'd' (ি) before 'j' (ক) should reorder into logical Unicode "কি".
        let a1 = session.process_key("d", KeyModifiers::default());
        assert_eq!(a1.preedit, "ি");
        assert_eq!(a1.commit, None);

        let a2 = session.process_key("j", KeyModifiers::default());
        assert_eq!(a2.commit.as_deref(), Some("কি"));
        assert!(a2.preedit.is_empty());

        // Hasanta key 'g' + 'N' (Shift+'n' -> ষ) builds conjunct.
        let g = session.process_key("g", KeyModifiers::default());
        assert_eq!(g.commit.as_deref(), Some("্"));
    }

    #[test]
    fn probhat_and_national_layouts_work() {
        let mut session = KeyMySession::new().expect("session init");
        session.switch_layout("probhat").expect("probhat");
        assert_eq!(
            session.process_key("k", KeyModifiers::default()).commit.as_deref(),
            Some("ক")
        );

        session.switch_layout("national-jatiya").expect("national");
        assert_eq!(
            session.process_key("j", KeyModifiers::default()).commit.as_deref(),
            Some("ক")
        );
    }

    #[test]
    fn offline_suggestions_rank_bengali_words() {
        let phonetic = PhoneticEngine::bundled().unwrap();
        let dict = SuggestionEngine::bundled().unwrap();
        assert!(!dict.is_empty());

        let suggestions = dict.suggest("আম", Some("am"), Some(&phonetic), 5);
        assert!(suggestions.iter().any(|s| s.word == "আমি"));
        assert!(suggestions.iter().any(|s| s.word == "আমার"));

        let dhaka = dict.suggest(&phonetic.convert("dhaka"), Some("dhaka"), Some(&phonetic), 5);
        assert!(dhaka.iter().any(|s| s.word == "ঢাকা"));
    }

    #[test]
    fn interactive_session_typing_and_backspace() {
        let mut session = KeyMySession::new().expect("session");
        for key in ["a", "m", "i"] {
            let act = session.process_key(key, KeyModifiers::default());
            assert!(act.consumed);
        }
        assert_eq!(session.current_preedit(), "আমি");
        assert_eq!(session.current_auxiliary(), "ami");

        // Backspace removes 'i' from roman buffer -> preedit becomes "আম".
        let bs = session.backspace();
        assert!(bs.consumed);
        assert_eq!(bs.preedit, "আম");

        let i_again = session.process_key("i", KeyModifiers::default());
        assert_eq!(i_again.preedit, "আমি");

        let committed = session.process_key(" ", KeyModifiers::default());
        assert_eq!(committed.commit.as_deref(), Some("আমি "));
        assert!(committed.preedit.is_empty());
    }

    #[test]
    fn autocorrect_emoticons_and_loanwords_work() {
        let mut session = KeyMySession::new().expect("session");

        // Smiley :) should be preserved verbatim.
        let _ = session.process_key(":", KeyModifiers::default());
        let act = session.process_key(")", KeyModifiers::default());
        assert_eq!(act.preedit, ":)");
        assert_eq!(session.commit().as_deref(), Some(":)"));

        // English tech term -> Bangla via autocorrect.
        for ch in ["f", "a", "c", "e", "b", "o", "o", "k"] {
            let _ = session.process_key(ch, KeyModifiers::default());
        }
        assert_eq!(session.current_preedit(), "ফেসবুক");
        assert_eq!(session.commit().as_deref(), Some("ফেসবুক"));
        assert_eq!(session.stats().autocorrects_applied, 1);
    }

    #[test]
    fn adaptive_selection_and_suffix_inheritance_work() {
        let mut session = KeyMySession::new().expect("session");

        for ch in ["a", "m"] {
            let _ = session.process_key(ch, KeyModifiers::default());
        }
        let chosen = session.select_suggestion("আমার");
        assert_eq!(chosen, "আমার");

        // Next time "am" is typed, "আমার" is automatically highlighted.
        for ch in ["a", "m"] {
            let _ = session.process_key(ch, KeyModifiers::default());
        }
        assert_eq!(session.current_preedit(), "আমার");

        // Export & import preserves learned mapping.
        let json = session.export_selections_json().expect("export");
        let mut session2 = KeyMySession::new().expect("session2");
        session2.import_selections_json(&json).expect("import");
        for ch in ["a", "m"] {
            let _ = session2.process_key(ch, KeyModifiers::default());
        }
        assert_eq!(session2.current_preedit(), "আমার");

        // Suffix inheritance: "desh" -> "দেশ", then "desher" inherits "দেশের".
        session2.reset();
        for ch in ["d", "e", "s", "h"] {
            let _ = session2.process_key(ch, KeyModifiers::default());
        }
        let _ = session2.select_suggestion("দেশ");
        for ch in ["d", "e", "s", "h", "e", "r"] {
            let _ = session2.process_key(ch, KeyModifiers::default());
        }
        assert_eq!(session2.current_preedit(), "দেশের");
    }

    #[test]
    fn ascii_digits_and_english_passthrough_modes() {
        let mut session = KeyMySession::new().expect("session");

        session.config_mut().ascii_digits = true;
        let d = session.process_key("5", KeyModifiers::default());
        assert!(!d.consumed);

        assert!(session.toggle_english_passthrough());
        let p = session.process_key("a", KeyModifiers::default());
        assert!(!p.consumed);
    }

    #[test]
    fn edge_cases_punctuation_padding_navigation_and_errors() {
        let mut session = KeyMySession::new().expect("session");

        // Unknown layout returns CoreError::UnknownLayout without panicking.
        assert!(matches!(
            session.switch_layout("nonexistent-layout"),
            Err(CoreError::UnknownLayout(_))
        ));

        // Invalid selection JSON returns CoreError::InvalidDictionary.
        assert!(session.import_selections_json("{not valid json").is_err());

        // Backspace on empty buffer is unconsumed.
        assert!(!session.backspace().consumed);

        // '(' passes through unconsumed; 'ami' composes; ')' commits word + ')'.
        let open_paren = session.process_key("(", KeyModifiers::default());
        assert!(!open_paren.consumed);
        for ch in ["a", "m", "i"] {
            let _ = session.process_key(ch, KeyModifiers::default());
        }
        assert_eq!(session.current_preedit(), "আমি");
        let close_paren = session.process_key(")", KeyModifiers::default());
        assert_eq!(close_paren.commit.as_deref(), Some("আমি)"));

        // Candidate navigation wraps around cleanly.
        for ch in ["a", "m"] {
            let _ = session.process_key(ch, KeyModifiers::default());
        }
        let next = session.move_selection(1);
        assert!(next.consumed);
        let prev = session.move_selection(-1);
        assert!(prev.consumed);
        assert_eq!(prev.selected_index, 0);
        session.reset();

        // Unicode <-> Bijoy exact roundtrip on conjuncts, pre-kars, and punctuation.
        let sample = "বাংলাদেশ আমার প্রিয় জন্মভূমি।";
        let bij = unicode_to_bijoy(sample);
        assert_eq!(bijoy_to_unicode(&bij), sample);
    }

    #[test]
    fn release_speed_and_spellcheck_smoke() {
        let start = std::time::Instant::now();
        let mut session = KeyMySession::new().expect("session");
        let init_elapsed = start.elapsed();

        // Benchmark 500 full word-typing cycles (~2,500 keystrokes with suggestions + suffix + autocorrect).
        let words = ["ami", "bangla", "desher", "facebook", "amar"];
        let key_start = std::time::Instant::now();
        let mut keystrokes = 0usize;
        for _ in 0..100 {
            for w in words {
                for ch in w.chars() {
                    let mut buf = [0u8; 4];
                    let s = ch.encode_utf8(&mut buf);
                    let _ = session.process_key(s, KeyModifiers::default());
                    keystrokes += 1;
                }
                let _ = session.process_key(" ", KeyModifiers::default());
                keystrokes += 1;
            }
        }
        let key_elapsed = key_start.elapsed();
        let us_per_key = key_elapsed.as_secs_f64() * 1_000_000.0 / keystrokes as f64;

        // Benchmark Unicode <-> Bijoy converter (2,000 conversions).
        let conv_start = std::time::Instant::now();
        for _ in 0..1000 {
            let b = unicode_to_bijoy("আমার সোনার বাংলা, আমি তোমায় ভালোবাসি।");
            let u = bijoy_to_unicode(&b);
            assert!(!u.is_empty());
        }
        let conv_elapsed = conv_start.elapsed();

        // Benchmark SpellChecker (500 checks).
        let checker = SpellChecker::new(session.suggestion_engine());
        let spell_start = std::time::Instant::now();
        for _ in 0..500 {
            let issues = checker.check_text("আমি আমাার বাংলা ভালোবাসা।", 3);
            assert_eq!(issues.len(), 1);
            assert!(issues[0].suggestions.iter().any(|s| s == "আমার"));
        }
        let spell_elapsed = spell_start.elapsed();

        println!(
            "[SPEED] init={init_elapsed:?} | {keystrokes} keystrokes in {key_elapsed:?} ({us_per_key:.1} us/key) | 2000 bijoy convs in {conv_elapsed:?} | 500 spellchecks in {spell_elapsed:?}"
        );
        // Even in debug mode this should easily stay well under 10ms per keystroke.
        assert!(us_per_key < 10_000.0, "keystroke latency too slow: {us_per_key} us");
    }

    #[test]
    fn bijoy_ansi_output_mode_works() {
        let mut session = KeyMySession::new().expect("session");
        session.config_mut().bijoy_ansi_output = true;
        session.switch_layout("bijoy-classic").expect("bijoy");

        // 'd' (ি) + 'j' (ক) -> "কি" -> Bijoy ANSI "wK".
        let a1 = session.process_key("d", KeyModifiers::default());
        assert_eq!(a1.preedit, "w");
        let a2 = session.process_key("j", KeyModifiers::default());
        assert_eq!(a2.commit.as_deref(), Some("wK"));

        // Avro Phonetic with Bijoy ANSI output: "ami" -> "Avwg".
        session.switch_layout("avro-phonetic").expect("avro");
        for ch in ["a", "m", "i"] {
            let _ = session.process_key(ch, KeyModifiers::default());
        }
        assert_eq!(session.commit().as_deref(), Some("Avwg"));
    }

    #[test]
    fn unijoy_layout_works() {
        let mut session = KeyMySession::new().expect("session");
        session.switch_layout("unijoy").expect("unijoy");
        // 'j' -> ক, 'x' -> ো => "কো"
        assert_eq!(
            session.process_key("j", KeyModifiers::default()).commit.as_deref(),
            Some("ক")
        );
        assert_eq!(
            session.process_key("x", KeyModifiers::default()).commit.as_deref(),
            Some("ো")
        );
        // 'd' (ি) before 'j' (ক) reorders to "কি"
        assert_eq!(
            session.process_key("d", KeyModifiers::default()).preedit,
            "ি"
        );
        assert_eq!(
            session.process_key("j", KeyModifiers::default()).commit.as_deref(),
            Some("কি")
        );
    }

    #[test]
    fn macro_expansion_and_bigram_prediction_integrate_in_session() {
        let mut session = KeyMySession::new().expect("session");
        session
            .macro_engine_mut()
            .add_macro(";addr", "ঢাকা-১২১২, বাংলাদেশ", None)
            .expect("macro");

        for ch in ";addr".chars() {
            let mut buf = [0u8; 4];
            let s = ch.encode_utf8(&mut buf);
            let _ = session.process_key(s, KeyModifiers::default());
        }
        assert_eq!(session.current_preedit(), "ঢাকা-১২১২, বাংলাদেশ");
        let space = session.process_key(" ", KeyModifiers::default());
        assert_eq!(space.commit.as_deref(), Some("ঢাকা-১২১২, বাংলাদেশ "));

        // Next-word bigram prediction after typing "আমি"
        session.reset();
        for ch in ["a", "m", "i"] {
            let _ = session.process_key(ch, KeyModifiers::default());
        }
        let committed = session.process_key(" ", KeyModifiers::default());
        assert!(committed.commit.as_deref().is_some_and(|c| c.contains("আমি")));
        let next = session.predict_next_words(5);
        assert!(next.iter().any(|s| s.word == "ভালোবাসি"));

        // Smart grapheme deletion on committed text
        assert_eq!(
            KeyMySession::smart_backspace_committed("আমার ক্ষ্মী"),
            "ক্ষ্মী".len()
        );
    }
}
