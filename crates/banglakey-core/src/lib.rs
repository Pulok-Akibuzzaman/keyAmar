//! `banglakey-core`: Shared 100% offline, privacy-first Bangla input engine.
//!
//! This crate powers Windows TSF, Linux IBus, Linux Fcitx5, Android JNI, and
//! WebAssembly targets with zero runtime network dependencies and zero `unsafe`.

#![forbid(unsafe_code)]

pub mod emoji;
pub mod layout;
pub mod phonetic;
#[allow(unexpected_cfgs)]
pub mod privacy;
pub mod suggestion;
pub mod unicode;

pub use emoji::{symbols_for_category, SymbolCategory, SymbolEntry, BUILTIN_SYMBOLS};
pub use layout::{
    KarReordering, KeyModifiers, LayoutDefinition, LayoutEngine, LayoutKind, LayoutOutput,
};
pub use phonetic::{MatchScope, MatchType, PhoneticEngine, PhoneticPattern, PhoneticRule};
pub use privacy::{PrivacyAssertion, PrivacyGuard, PrivacyManifest};
pub use suggestion::{Suggestion, SuggestionEngine, SuggestionSource};
pub use unicode::UnicodeUtils;

use std::fmt;

/// Errors returned by `banglakey-core` initialization or layout loading.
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

/// Action emitted by [`BanglaKeySession`] after handling a keystroke.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyAction {
    /// Updated composition/preedit string to show inline with an underline.
    pub preedit: String,
    /// Text to commit permanently into the target application, if any.
    pub commit: Option<String>,
    /// Offline word suggestions ranked for the current composition buffer.
    pub suggestions: Vec<Suggestion>,
    /// `true` if BanglaKey consumed the keystroke; `false` if the host should handle it.
    pub consumed: bool,
}

/// High-level stateful keyboard session used uniformly by Windows, Linux, Android, and Web.
#[derive(Debug, Clone)]
pub struct BanglaKeySession {
    mode: InputMode,
    phonetic: PhoneticEngine,
    layouts: LayoutEngine,
    suggestions: SuggestionEngine,
    roman_buffer: String,
    suggestion_limit: usize,
}

impl BanglaKeySession {
    /// Initializes a session using the bundled offline layouts, Avro rules, and dictionary.
    #[cfg(feature = "bundled-assets")]
    pub fn new() -> Result<Self, CoreError> {
        let _token = PrivacyGuard::OFFLINE_TOKEN;
        Ok(Self {
            mode: InputMode::AvroPhonetic,
            phonetic: PhoneticEngine::bundled()?,
            layouts: LayoutEngine::bundled()?,
            suggestions: SuggestionEngine::bundled()?,
            roman_buffer: String::new(),
            suggestion_limit: 5,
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

    /// Returns the current Bangla preedit preview without altering state.
    #[must_use]
    pub fn current_preedit(&self) -> String {
        match &self.mode {
            InputMode::AvroPhonetic => self.phonetic.convert(&self.roman_buffer),
            InputMode::Fixed(_) => String::new(),
        }
    }

    /// Exposes the underlying [`SuggestionEngine`] for direct offline queries.
    #[must_use]
    pub fn suggestion_engine(&self) -> &SuggestionEngine {
        &self.suggestions
    }

    /// Exposes the underlying [`LayoutEngine`] to register custom TOML/JSON layouts.
    pub fn layout_engine_mut(&mut self) -> &mut LayoutEngine {
        &mut self.layouts
    }

    /// Processes a single character/key label with modifier flags.
    pub fn process_key(&mut self, key_label: &str, mods: KeyModifiers) -> KeyAction {
        if mods.ctrl || (mods.alt && !mods.alt_gr) {
            return KeyAction {
                preedit: self.current_preedit(),
                commit: None,
                suggestions: Vec::new(),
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

        // Word-composing ASCII characters stay in the phonetic preedit buffer.
        if ch.is_ascii_alphanumeric() || matches!(ch, '^' | '`' | ',' | ':' | '.') {
            if self.roman_buffer.len() < 64 {
                self.roman_buffer.push(ch);
            }
            let preedit = self.phonetic.convert(&self.roman_buffer);
            let suggestions = self.suggestions.suggest(
                &preedit,
                Some(&self.roman_buffer),
                Some(&self.phonetic),
                self.suggestion_limit,
            );
            return KeyAction {
                preedit,
                commit: None,
                suggestions,
                consumed: true,
            };
        }

        // Delimiters (space, newline, punctuation) commit current word + delimiter.
        let mut commit_text = self.phonetic.convert(&self.roman_buffer);
        self.roman_buffer.clear();
        if ch == ' ' {
            commit_text.push(' ');
            return KeyAction {
                preedit: String::new(),
                commit: Some(commit_text),
                suggestions: Vec::new(),
                consumed: true,
            };
        }

        if commit_text.is_empty() {
            return self.unconsumed();
        }

        commit_text.push(ch);
        KeyAction {
            preedit: String::new(),
            commit: Some(commit_text),
            suggestions: Vec::new(),
            consumed: true,
        }
    }

    fn process_fixed_key(&mut self, key_label: &str, mods: KeyModifiers) -> KeyAction {
        match self.layouts.process_key(key_label, mods) {
            LayoutOutput::Commit(text) => {
                let suggestions = self
                    .suggestions
                    .suggest(&text, None, None, self.suggestion_limit);
                KeyAction {
                    preedit: String::new(),
                    commit: Some(text),
                    suggestions,
                    consumed: true,
                }
            }
            LayoutOutput::Preedit(preedit) => KeyAction {
                preedit,
                commit: None,
                suggestions: Vec::new(),
                consumed: true,
            },
            LayoutOutput::PassThrough => {
                if let Some(dangling) = self.layouts.flush_pending() {
                    return KeyAction {
                        preedit: String::new(),
                        commit: Some(dangling),
                        suggestions: Vec::new(),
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
                let preedit = self.phonetic.convert(&self.roman_buffer);
                let suggestions = if preedit.is_empty() {
                    Vec::new()
                } else {
                    self.suggestions.suggest(
                        &preedit,
                        Some(&self.roman_buffer),
                        Some(&self.phonetic),
                        self.suggestion_limit,
                    )
                };
                KeyAction {
                    preedit,
                    commit: None,
                    suggestions,
                    consumed: true,
                }
            }
            InputMode::Fixed(_) => {
                if self.layouts.flush_pending().is_some() {
                    return KeyAction {
                        preedit: String::new(),
                        commit: None,
                        suggestions: Vec::new(),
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
                let text = self.phonetic.convert(&self.roman_buffer);
                self.roman_buffer.clear();
                Some(text)
            }
            InputMode::Fixed(_) => self.layouts.flush_pending(),
        }
    }

    /// Commits a user-selected dictionary suggestion and resets composition state.
    pub fn select_suggestion(&mut self, word: &str) -> String {
        self.reset();
        UnicodeUtils::normalize(word)
    }

    /// Discards any pending preedit state.
    pub fn reset(&mut self) {
        self.roman_buffer.clear();
        self.layouts.reset();
    }

    fn unconsumed(&self) -> KeyAction {
        KeyAction {
            preedit: self.current_preedit(),
            commit: None,
            suggestions: Vec::new(),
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
        let mut session = BanglaKeySession::new().expect("session init");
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
        let mut session = BanglaKeySession::new().expect("session init");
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
        let mut session = BanglaKeySession::new().expect("session");
        for key in ["a", "m", "i"] {
            let act = session.process_key(key, KeyModifiers::default());
            assert!(act.consumed);
        }
        assert_eq!(session.current_preedit(), "আমি");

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
}
