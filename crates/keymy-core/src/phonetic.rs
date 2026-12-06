//! Grammar-driven Avro Phonetic transliteration engine.
//!
//! Converts Roman ("Banglish") keystrokes into Unicode Bangla using
//! longest-match pattern lookup combined with prefix/suffix context rules.
//! Zero network calls — grammar rules are parsed strictly from local JSON.

use crate::unicode::UnicodeUtils;
use crate::CoreError;
use serde::{Deserialize, Serialize};

#[cfg(feature = "bundled-assets")]
const BUNDLED_AVRO_JSON: &str = include_str!("../../../layouts/avro-phonetic.json");

/// Positional side evaluated by a phonetic context rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MatchType {
    Prefix,
    Suffix,
}

/// Character category tested by a rule (negative forms begin with `!` in JSON).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchScope {
    Vowel { negated: bool },
    Consonant { negated: bool },
    Punctuation { negated: bool },
    Exact { negated: bool },
}

impl MatchScope {
    fn parse(raw: &str) -> Result<Self, CoreError> {
        let (negated, base) = if let Some(stripped) = raw.strip_prefix('!') {
            (true, stripped)
        } else {
            (false, raw)
        };
        match base {
            "vowel" => Ok(Self::Vowel { negated }),
            "consonant" => Ok(Self::Consonant { negated }),
            "punctuation" => Ok(Self::Punctuation { negated }),
            "exact" => Ok(Self::Exact { negated }),
            other => Err(CoreError::InvalidGrammar(format!(
                "unsupported phonetic rule scope: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct RawRule {
    #[serde(rename = "type")]
    match_type: MatchType,
    scope: String,
    #[serde(default)]
    value: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawPattern {
    find: String,
    replace: String,
    #[serde(default)]
    rules: Vec<RawRule>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawPhoneticGrammar {
    name: String,
    version: String,
    vowel: String,
    consonant: String,
    #[serde(default)]
    number: String,
    casesensitive: String,
    patterns: Vec<RawPattern>,
}

/// Compiled rule inside a [`PhoneticPattern`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneticRule {
    pub match_type: MatchType,
    pub scope: MatchScope,
    pub value: Option<String>,
}

/// Compiled pattern mapping a Roman substring to Bangla Unicode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneticPattern {
    pub find: String,
    pub replace: String,
    pub rules: Vec<PhoneticRule>,
}

/// Grammar-driven Roman-to-Bangla phonetic conversion engine.
#[derive(Debug, Clone)]
pub struct PhoneticEngine {
    name: String,
    version: String,
    vowels: String,
    consonants: String,
    numbers: String,
    case_sensitive: String,
    /// Patterns sorted by descending `find.len()` so longest match wins deterministically.
    patterns: Vec<PhoneticPattern>,
}

impl PhoneticEngine {
    /// Constructs an engine from the bundled `layouts/avro-phonetic.json` grammar.
    #[cfg(feature = "bundled-assets")]
    pub fn bundled() -> Result<Self, CoreError> {
        Self::from_json(BUNDLED_AVRO_JSON)
    }

    /// Parses an Avro Phonetic JSON grammar string without touching disk or network.
    pub fn from_json(json: &str) -> Result<Self, CoreError> {
        let raw: RawPhoneticGrammar = serde_json::from_str(json)
            .map_err(|err| CoreError::InvalidGrammar(format!("JSON parse error: {err}")))?;

        let mut patterns = Vec::with_capacity(raw.patterns.len());
        for pat in raw.patterns {
            if pat.find.is_empty() {
                continue;
            }
            let mut compiled_rules = Vec::with_capacity(pat.rules.len());
            for rule in pat.rules {
                compiled_rules.push(PhoneticRule {
                    match_type: rule.match_type,
                    scope: MatchScope::parse(&rule.scope)?,
                    value: rule.value,
                });
            }
            patterns.push(PhoneticPattern {
                find: pat.find,
                replace: pat.replace,
                rules: compiled_rules,
            });
        }

        // Preserve relative priority among equal-length patterns while ensuring
        // longer sequences (`kSh`, `kkh`, `ngg`, `ch`) are always checked first.
        patterns.sort_by_key(|a| std::cmp::Reverse(a.find.len()));

        Ok(Self {
            name: raw.name,
            version: raw.version,
            vowels: raw.vowel,
            consonants: raw.consonant,
            numbers: raw.number,
            case_sensitive: raw.casesensitive,
            patterns,
        })
    }

    /// Returns the loaded grammar's name and version.
    #[must_use]
    pub fn metadata(&self) -> (&str, &str) {
        (&self.name, &self.version)
    }

    /// Converts a Roman/Banglish string into normalized Bangla Unicode.
    #[must_use]
    pub fn convert(&self, input: &str) -> String {
        if input.is_empty() {
            return String::new();
        }

        let normalized_roman = self.normalize_case(input);
        let mut output = String::with_capacity(input.len() * 3);
        let mut cursor = 0;

        while cursor < normalized_roman.len() {
            let slice = &normalized_roman[cursor..];
            let mut matched = false;

            for pattern in &self.patterns {
                let pat_len = pattern.find.len();
                if pat_len <= slice.len()
                    && slice.starts_with(&pattern.find)
                    && self.rules_match(&normalized_roman, cursor, cursor + pat_len, &pattern.rules)
                {
                    output.push_str(&pattern.replace);
                    cursor += pat_len;
                    matched = true;
                    break;
                }
            }

            if !matched {
                // Pass through unmatched characters (whitespace, punctuation, or ASCII).
                if let Some(ch) = normalized_roman[cursor..].chars().next() {
                    output.push(ch);
                    cursor += ch.len_utf8();
                } else {
                    break;
                }
            }
        }

        UnicodeUtils::normalize(&output)
    }

    /// Preserves uppercase only for characters explicitly listed in `casesensitive`.
    fn normalize_case(&self, input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        for ch in input.chars() {
            if self.case_sensitive.contains(ch) {
                out.push(ch);
            } else {
                for lc in ch.to_lowercase() {
                    out.push(lc);
                }
            }
        }
        out
    }

    fn is_vowel(&self, ch: char) -> bool {
        self.vowels.contains(ch)
    }

    fn is_consonant(&self, ch: char) -> bool {
        self.consonants.contains(ch)
    }

    fn is_punctuation(&self, ch: char) -> bool {
        !self.is_vowel(ch) && !self.is_consonant(ch) && !self.numbers.contains(ch)
    }

    fn rules_match(&self, full: &str, start: usize, end: usize, rules: &[PhoneticRule]) -> bool {
        rules
            .iter()
            .all(|rule| self.single_rule_matches(full, start, end, rule))
    }

    fn single_rule_matches(
        &self,
        full: &str,
        start: usize,
        end: usize,
        rule: &PhoneticRule,
    ) -> bool {
        match rule.scope {
            MatchScope::Exact { negated } => {
                let target = rule.value.as_deref().unwrap_or("");
                let hit = match rule.match_type {
                    MatchType::Prefix => full[..start].ends_with(target),
                    MatchType::Suffix => full[end..].starts_with(target),
                };
                if negated { !hit } else { hit }
            }
            MatchScope::Vowel { negated } => {
                let hit = self
                    .neighbor_char(full, start, end, rule.match_type)
                    .is_some_and(|ch| self.is_vowel(ch));
                if negated { !hit } else { hit }
            }
            MatchScope::Consonant { negated } => {
                let hit = self
                    .neighbor_char(full, start, end, rule.match_type)
                    .is_some_and(|ch| self.is_consonant(ch));
                if negated { !hit } else { hit }
            }
            MatchScope::Punctuation { negated } => {
                // Start-of-input or end-of-input behaves as a punctuation boundary.
                let hit = match self.neighbor_char(full, start, end, rule.match_type) {
                    None => true,
                    Some(ch) => self.is_punctuation(ch),
                };
                if negated { !hit } else { hit }
            }
        }
    }

    fn neighbor_char(
        &self,
        full: &str,
        start: usize,
        end: usize,
        match_type: MatchType,
    ) -> Option<char> {
        match match_type {
            MatchType::Prefix => full[..start].chars().next_back(),
            MatchType::Suffix => full[end..].chars().next(),
        }
    }
}
