//! WebAssembly (`wasm-pack`) wrapper over `keymy-core`.
//!
//! Executes 100% locally in the browser. Zero `fetch`, zero `XHR`, zero `WebSocket`.

use keymy_core::{
    bijoy_to_unicode, unicode_to_bijoy, KeyMySession, KeyModifiers, MacroEngine, PrivacyGuard,
    SpellChecker,
};
use serde::Serialize;
use wasm_bindgen::prelude::*;

const _PRIVACY_TOKEN: keymy_core::PrivacyAssertion = PrivacyGuard::assert_offline_build();

#[derive(Serialize)]
struct JsKeyAction {
    consumed: bool,
    preedit: String,
    commit: String,
    suggestions: Vec<String>,
    selected_index: usize,
}

#[derive(Serialize)]
struct JsMacroEntry {
    trigger: String,
    expansion: String,
    description: Option<String>,
}

#[derive(Serialize)]
struct JsPrivacyManifest {
    offline_only: bool,
    zero_telemetry: bool,
    zero_keylogging: bool,
    zero_network_deps: bool,
}

#[derive(Serialize)]
struct JsSpellIssue {
    word: String,
    char_offset: usize,
    suggestions: Vec<String>,
}

#[derive(Serialize)]
struct JsLayoutMap {
    id: String,
    name: String,
    normal: std::collections::BTreeMap<String, String>,
    shift: std::collections::BTreeMap<String, String>,
}

/// Stateful WASM engine instance exposed to JavaScript (`KeyMy.init()`).
#[wasm_bindgen]
pub struct KeyMyWasm {
    session: KeyMySession,
}

#[wasm_bindgen]
impl KeyMyWasm {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<KeyMyWasm, JsValue> {
        let session = KeyMySession::new()
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        Ok(Self { session })
    }

    #[wasm_bindgen(js_name = switchLayout)]
    pub fn switch_layout(&mut self, layout_id: &str) -> Result<(), JsValue> {
        self.session
            .switch_layout(layout_id)
            .map_err(|err| JsValue::from_str(&err.to_string()))
    }

    #[wasm_bindgen(js_name = activeLayout)]
    pub fn active_layout(&self) -> String {
        self.session.active_layout_id().to_string()
    }

    #[wasm_bindgen(js_name = processKey)]
    pub fn process_key(&mut self, key: &str, shift: bool, ctrl: bool, alt: bool) -> JsValue {
        let mods = KeyModifiers {
            shift,
            ctrl,
            alt,
            alt_gr: false,
        };
        let action = self.session.process_key(key, mods);
        Self::serialize_action(action)
    }

    #[wasm_bindgen]
    pub fn backspace(&mut self) -> JsValue {
        let action = self.session.backspace();
        Self::serialize_action(action)
    }

    #[wasm_bindgen]
    pub fn commit(&mut self) -> String {
        self.session.commit().unwrap_or_default()
    }

    #[wasm_bindgen]
    pub fn reset(&mut self) {
        self.session.reset();
    }

    #[wasm_bindgen(js_name = currentPreedit)]
    pub fn current_preedit(&self) -> String {
        self.session.current_preedit()
    }

    #[wasm_bindgen(js_name = getSuggestions)]
    pub fn get_suggestions(&self, partial: &str) -> Vec<String> {
        let preedit = self.session.current_preedit();
        let query = if partial.is_empty() {
            preedit.as_str()
        } else {
            partial
        };
        self.session
            .suggestion_engine()
            .suggest(query, None, None, 5)
            .into_iter()
            .map(|s| s.word)
            .collect()
    }

    #[wasm_bindgen(js_name = selectSuggestion)]
    pub fn select_suggestion(&mut self, word: &str) -> String {
        self.session.select_suggestion(word)
    }

    #[wasm_bindgen(js_name = moveSelection)]
    pub fn move_selection(&mut self, delta: isize) -> JsValue {
        let action = self.session.move_selection(delta);
        Self::serialize_action(action)
    }

    #[wasm_bindgen(js_name = selectCandidateAt)]
    pub fn select_candidate_at(&mut self, index: usize) -> JsValue {
        match self.session.select_candidate_at(index) {
            Some(action) => Self::serialize_action(action),
            None => JsValue::NULL,
        }
    }

    #[wasm_bindgen(js_name = smartBackspaceCommitted)]
    pub fn smart_backspace_committed(text_before_cursor: &str) -> usize {
        KeyMySession::smart_backspace_committed_utf16(text_before_cursor)
    }

    #[wasm_bindgen(js_name = predictNextWords)]
    pub fn predict_next_words(&self, limit: usize) -> Vec<String> {
        self.session
            .predict_next_words(limit)
            .into_iter()
            .map(|s| s.word)
            .collect()
    }

    #[wasm_bindgen(js_name = addMacro)]
    pub fn add_macro(&mut self, trigger: &str, expansion: &str) -> Result<(), JsValue> {
        self.session
            .macro_engine_mut()
            .add_macro(trigger, expansion, None)
            .map_err(|err| JsValue::from_str(&err.to_string()))
    }

    #[wasm_bindgen(js_name = removeMacro)]
    pub fn remove_macro(&mut self, trigger: &str) -> bool {
        self.session.macro_engine_mut().remove_macro(trigger)
    }

    #[wasm_bindgen(js_name = loadMacrosJson)]
    pub fn load_macros_json(&mut self, json: &str) -> Result<(), JsValue> {
        let loaded = MacroEngine::from_json(json)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        for m in loaded.list() {
            self.session
                .macro_engine_mut()
                .add_macro(&m.trigger, &m.expansion, m.description.clone())
                .map_err(|err| JsValue::from_str(&err.to_string()))?;
        }
        Ok(())
    }

    #[wasm_bindgen(js_name = loadMacrosToml)]
    pub fn load_macros_toml(&mut self, toml_str: &str) -> Result<(), JsValue> {
        let loaded = MacroEngine::from_toml(toml_str)
            .map_err(|err| JsValue::from_str(&err.to_string()))?;
        for m in loaded.list() {
            self.session
                .macro_engine_mut()
                .add_macro(&m.trigger, &m.expansion, m.description.clone())
                .map_err(|err| JsValue::from_str(&err.to_string()))?;
        }
        Ok(())
    }

    #[wasm_bindgen(js_name = listMacros)]
    pub fn list_macros(&self) -> JsValue {
        let list: Vec<JsMacroEntry> = self
            .session
            .macro_engine()
            .list()
            .into_iter()
            .map(|m| JsMacroEntry {
                trigger: m.trigger.clone(),
                expansion: m.expansion.clone(),
                description: m.description.clone(),
            })
            .collect();
        serde_wasm_bindgen::to_value(&list).unwrap_or(JsValue::NULL)
    }

    #[wasm_bindgen(js_name = exportVocabJson)]
    pub fn export_vocab_json(&self) -> Result<String, JsValue> {
        self.session
            .export_user_vocab_json()
            .map_err(|err| JsValue::from_str(&err.to_string()))
    }

    #[wasm_bindgen(js_name = importVocabJson)]
    pub fn import_vocab_json(&mut self, json: &str) -> Result<(), JsValue> {
        self.session
            .import_user_vocab_json(json)
            .map_err(|err| JsValue::from_str(&err.to_string()))
    }

    #[wasm_bindgen(js_name = reloadLayoutToml)]
    pub fn reload_layout_toml(&mut self, toml_str: &str) -> Result<String, JsValue> {
        self.session
            .reload_layout_toml(toml_str)
            .map_err(|err| JsValue::from_str(&err.to_string()))
    }

    #[wasm_bindgen(js_name = reloadLayoutJson)]
    pub fn reload_layout_json(&mut self, json_str: &str) -> Result<String, JsValue> {
        self.session
            .reload_layout_json(json_str)
            .map_err(|err| JsValue::from_str(&err.to_string()))
    }

    #[wasm_bindgen(js_name = setBijoyAnsiMode)]
    pub fn set_bijoy_ansi_mode(&mut self, enabled: bool) {
        self.session.config_mut().bijoy_ansi_output = enabled;
        self.session.reset();
    }

    #[wasm_bindgen(js_name = setAsciiDigits)]
    pub fn set_ascii_digits(&mut self, enabled: bool) {
        self.session.config_mut().ascii_digits = enabled;
    }

    #[wasm_bindgen(js_name = setEnglishPassthrough)]
    pub fn set_english_passthrough(&mut self, enabled: bool) {
        self.session.config_mut().english_passthrough = enabled;
        self.session.reset();
    }

    #[wasm_bindgen(js_name = setAutocorrectEnabled)]
    pub fn set_autocorrect_enabled(&mut self, enabled: bool) {
        self.session.config_mut().autocorrect_enabled = enabled;
    }

    #[wasm_bindgen(js_name = unicodeToBijoy)]
    pub fn unicode_to_bijoy_fn(text: &str) -> String {
        unicode_to_bijoy(text)
    }

    #[wasm_bindgen(js_name = bijoyToUnicode)]
    pub fn bijoy_to_unicode_fn(text: &str) -> String {
        bijoy_to_unicode(text)
    }

    #[wasm_bindgen(js_name = spellCheck)]
    pub fn spell_check(&self, text: &str, max_suggestions: usize) -> JsValue {
        let checker = SpellChecker::new(self.session.suggestion_engine());
        let issues: Vec<JsSpellIssue> = checker
            .check_text(text, max_suggestions.max(1))
            .into_iter()
            .map(|i| JsSpellIssue {
                word: i.word,
                char_offset: i.char_offset,
                suggestions: i.suggestions,
            })
            .collect();
        serde_wasm_bindgen::to_value(&issues).unwrap_or(JsValue::NULL)
    }

    #[wasm_bindgen(js_name = getStats)]
    pub fn get_stats(&self) -> JsValue {
        serde_wasm_bindgen::to_value(&self.session.stats()).unwrap_or(JsValue::NULL)
    }

    #[wasm_bindgen(js_name = getActiveLayoutMap)]
    pub fn get_active_layout_map(&self) -> JsValue {
        if self.session.active_layout_id() == "avro-phonetic" {
            return JsValue::NULL;
        }
        let Some(def) = self.session.layout_engine().active_layout() else {
            return JsValue::NULL;
        };
        let payload = JsLayoutMap {
            id: def.id.clone(),
            name: def.name.clone(),
            normal: def.normal.clone(),
            shift: def.shift.clone(),
        };
        serde_wasm_bindgen::to_value(&payload).unwrap_or(JsValue::NULL)
    }

    #[wasm_bindgen(js_name = privacyManifest)]
    pub fn privacy_manifest() -> JsValue {
        let m = PrivacyGuard::manifest();
        serde_wasm_bindgen::to_value(&JsPrivacyManifest {
            offline_only: m.offline_only,
            zero_telemetry: m.zero_telemetry,
            zero_keylogging: m.zero_keylogging,
            zero_network_deps: m.zero_network_deps,
        })
        .unwrap_or(JsValue::NULL)
    }

    fn serialize_action(action: keymy_core::KeyAction) -> JsValue {
        let payload = JsKeyAction {
            consumed: action.consumed,
            preedit: action.preedit,
            commit: action.commit.unwrap_or_default(),
            suggestions: action.suggestions.into_iter().map(|s| s.word).collect(),
            selected_index: action.selected_index,
        };
        serde_wasm_bindgen::to_value(&payload).unwrap_or(JsValue::NULL)
    }
}
