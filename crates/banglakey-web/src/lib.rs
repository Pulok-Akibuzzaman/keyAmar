//! WebAssembly (`wasm-pack`) wrapper over `banglakey-core`.
//!
//! Executes 100% locally in the browser. Zero `fetch`, zero `XHR`, zero `WebSocket`.

use banglakey_core::{BanglaKeySession, KeyModifiers, PrivacyGuard};
use serde::Serialize;
use wasm_bindgen::prelude::*;

const _PRIVACY_TOKEN: banglakey_core::PrivacyAssertion = PrivacyGuard::assert_offline_build();

#[derive(Serialize)]
struct JsKeyAction {
    consumed: bool,
    preedit: String,
    commit: String,
    suggestions: Vec<String>,
}

#[derive(Serialize)]
struct JsPrivacyManifest {
    offline_only: bool,
    zero_telemetry: bool,
    zero_keylogging: bool,
    zero_network_deps: bool,
}

/// Stateful WASM engine instance exposed to JavaScript (`BanglaKey.init()`).
#[wasm_bindgen]
pub struct BanglaKeyWasm {
    session: BanglaKeySession,
}

#[wasm_bindgen]
impl BanglaKeyWasm {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Result<BanglaKeyWasm, JsValue> {
        let session = BanglaKeySession::new()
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

    fn serialize_action(action: banglakey_core::KeyAction) -> JsValue {
        let payload = JsKeyAction {
            consumed: action.consumed,
            preedit: action.preedit,
            commit: action.commit.unwrap_or_default(),
            suggestions: action.suggestions.into_iter().map(|s| s.word).collect(),
        };
        serde_wasm_bindgen::to_value(&payload).unwrap_or(JsValue::NULL)
    }
}
