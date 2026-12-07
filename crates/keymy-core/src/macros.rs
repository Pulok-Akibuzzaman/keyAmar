//! Offline user-defined text expansion macros (`MacroEngine`).
//!
//! Zero network access: trigger snippets (e.g., `;addr` -> custom Bangla/English
//! address) are parsed strictly from local JSON or TOML strings.

use crate::unicode::UnicodeUtils;
use crate::CoreError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Single text expansion macro entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroEntry {
    pub trigger: String,
    pub expansion: String,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct MacroDocument {
    #[serde(default)]
    macros: Vec<MacroEntry>,
}

/// Offline snippet & text-expansion store indexed deterministically by trigger.
#[derive(Debug, Clone, Default)]
pub struct MacroEngine {
    entries: BTreeMap<String, MacroEntry>,
}

impl MacroEngine {
    /// Creates an empty macro engine.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a macro engine preloaded with helpful offline Bangla presets.
    #[must_use]
    pub fn with_defaults() -> Self {
        let mut engine = Self::new();
        for (trigger, expansion, desc) in [
            (";bd", "বাংলাদেশ", "Country name"),
            (";bn", "বাংলা", "Language name"),
            (";dhk", "ঢাকা", "Capital city"),
            (";ty", "ধন্যবাদ", "Thank you"),
            (";salam", "আসসালামু আলাইকুম", "Greeting"),
        ] {
            let _ = engine.add_macro(trigger, expansion, Some(desc.to_string()));
        }
        engine
    }

    /// Loads macros from JSON (either `{"macros": [...]}` or `{"trigger": "expansion"}`).
    pub fn from_json(json: &str) -> Result<Self, CoreError> {
        let mut engine = Self::new();
        if let Ok(doc) = serde_json::from_str::<MacroDocument>(json) {
            if !doc.macros.is_empty() || json.contains("\"macros\"") {
                for entry in doc.macros {
                    engine.add_macro(entry.trigger, entry.expansion, entry.description)?;
                }
                return Ok(engine);
            }
        }
        let map: BTreeMap<String, String> = serde_json::from_str(json)
            .map_err(|err| CoreError::InvalidLayout(format!("macro JSON parse error: {err}")))?;
        for (trigger, expansion) in map {
            engine.add_macro(trigger, expansion, None)?;
        }
        Ok(engine)
    }

    /// Loads macros from TOML (`[[macros]]` array of tables or `[macros]` key-value map).
    pub fn from_toml(toml_str: &str) -> Result<Self, CoreError> {
        let mut engine = Self::new();
        if let Ok(doc) = toml::from_str::<MacroDocument>(toml_str) {
            for entry in doc.macros {
                engine.add_macro(entry.trigger, entry.expansion, entry.description)?;
            }
            return Ok(engine);
        }

        #[derive(Deserialize)]
        struct TableMacros {
            #[serde(default)]
            macros: BTreeMap<String, String>,
        }
        let doc: TableMacros = toml::from_str(toml_str)
            .map_err(|err| CoreError::InvalidLayout(format!("macro TOML parse error: {err}")))?;
        for (trigger, expansion) in doc.macros {
            engine.add_macro(trigger, expansion, None)?;
        }
        Ok(engine)
    }

    /// Exports all registered macros as JSON.
    pub fn to_json(&self) -> Result<String, CoreError> {
        let doc = MacroDocument {
            macros: self.entries.values().cloned().collect(),
        };
        serde_json::to_string_pretty(&doc)
            .map_err(|err| CoreError::InvalidLayout(format!("macro JSON serialize error: {err}")))
    }

    /// Exports all registered macros as TOML.
    pub fn to_toml(&self) -> Result<String, CoreError> {
        let doc = MacroDocument {
            macros: self.entries.values().cloned().collect(),
        };
        toml::to_string_pretty(&doc)
            .map_err(|err| CoreError::InvalidLayout(format!("macro TOML serialize error: {err}")))
    }

    /// Inserts or updates a macro trigger (NFC-normalized expansion).
    pub fn add_macro(
        &mut self,
        trigger: impl Into<String>,
        expansion: impl Into<String>,
        description: Option<String>,
    ) -> Result<(), CoreError> {
        let trig = trigger.into().trim().to_string();
        if trig.is_empty() {
            return Err(CoreError::InvalidLayout(
                "macro trigger cannot be empty".to_string(),
            ));
        }
        let exp = UnicodeUtils::normalize(&expansion.into());
        self.entries.insert(
            trig.clone(),
            MacroEntry {
                trigger: trig,
                expansion: exp,
                description,
            },
        );
        Ok(())
    }

    /// Removes a macro trigger if present.
    pub fn remove_macro(&mut self, trigger: &str) -> bool {
        self.entries.remove(trigger.trim()).is_some()
    }

    /// Exact trigger lookup (case-sensitive first, then lowercase fallback).
    #[must_use]
    pub fn lookup(&self, trigger: &str) -> Option<&MacroEntry> {
        let trimmed = trigger.trim();
        self.entries
            .get(trimmed)
            .or_else(|| self.entries.get(&trimmed.to_ascii_lowercase()))
    }

    /// Convenience helper returning only the expanded text for `token`.
    #[must_use]
    pub fn expand_token(&self, token: &str) -> Option<&str> {
        self.lookup(token).map(|m| m.expansion.as_str())
    }

    /// Returns up to `limit` macros whose triggers start with `prefix`.
    #[must_use]
    pub fn prefix_matches(&self, prefix: &str, limit: usize) -> Vec<&MacroEntry> {
        if prefix.is_empty() || limit == 0 {
            return Vec::new();
        }
        let lower = prefix.to_ascii_lowercase();
        self.entries
            .values()
            .filter(|m| m.trigger.starts_with(prefix) || m.trigger.to_ascii_lowercase().starts_with(&lower))
            .take(limit)
            .collect()
    }

    /// Lists all registered macros in sorted trigger order.
    #[must_use]
    pub fn list(&self) -> Vec<&MacroEntry> {
        self.entries.values().collect()
    }

    /// Number of registered macros.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when no macros are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json_and_toml_macros_and_expands_triggers() {
        let json = r#"{
            "macros": [
                {"trigger": ";addr", "expansion": "ঢাকা-১২১২, বাংলাদেশ", "description": "Home address"},
                {"trigger": ";sig", "expansion": "ধন্যবাদান্তে,\nপুলক"}
            ]
        }"#;
        let engine = MacroEngine::from_json(json).unwrap();
        assert_eq!(engine.expand_token(";addr"), Some("ঢাকা-১২১২, বাংলাদেশ"));
        assert_eq!(engine.prefix_matches(";a", 5).len(), 1);

        let toml_src = r#"
[macros]
";mail" = "example@local.invalid"
";org" = "বাংলা ভাষা প্রকল্প"
"#;
        let toml_engine = MacroEngine::from_toml(toml_src).unwrap();
        assert_eq!(toml_engine.expand_token(";org"), Some("বাংলা ভাষা প্রকল্প"));

        let roundtrip = MacroEngine::from_toml(&engine.to_toml().unwrap()).unwrap();
        assert_eq!(roundtrip.expand_token(";addr"), Some("ঢাকা-১২১২, বাংলাদেশ"));
    }
}
