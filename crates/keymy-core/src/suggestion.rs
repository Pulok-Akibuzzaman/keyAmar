//! Offline frequency-ranked Bangla dictionary & word suggestion engine.
//!
//! Zero network access: suggestions are computed strictly from the bundled
//! `dictionary/bangla_words.tsv` or caller-provided offline dictionaries.

use crate::phonetic::PhoneticEngine;
use crate::unicode::UnicodeUtils;
use crate::CoreError;

#[cfg(feature = "bundled-assets")]
const BUNDLED_DICT_TSV: &str = include_str!("../../../dictionary/bangla_words.tsv");

/// Origin of a word suggestion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestionSource {
    /// Exact phonetic transliteration of the current buffer.
    PhoneticExact,
    /// Prefix match in the bundled offline Bangla dictionary.
    DictionaryPrefix,
    /// Ambiguity-relaxed phonetic match (e.g., `dhaka` -> `ঢাকা`, `t` -> `ত`/`ট`).
    PhoneticDictionaryVariant,
}

/// Ranked candidate returned by [`SuggestionEngine`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub word: String,
    pub frequency: u32,
    pub source: SuggestionSource,
}

#[derive(Debug, Clone)]
struct DictEntry {
    word: String,
    frequency: u32,
}

/// In-memory offline suggestion engine backed by a sorted Bangla word list.
#[derive(Debug, Clone)]
pub struct SuggestionEngine {
    entries: Vec<DictEntry>,
}

impl SuggestionEngine {
    /// Loads the bundled offline dictionary (`dictionary/bangla_words.tsv`).
    #[cfg(feature = "bundled-assets")]
    pub fn bundled() -> Result<Self, CoreError> {
        Self::from_tsv(BUNDLED_DICT_TSV)
    }

    /// Parses a tab-separated (`word\tfrequency`) dictionary string.
    pub fn from_tsv(tsv: &str) -> Result<Self, CoreError> {
        let mut entries = Vec::new();
        for (line_no, raw_line) in tsv.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.split('\t');
            let word = parts.next().unwrap_or_default().trim();
            if word.is_empty() {
                continue;
            }
            let freq = match parts.next() {
                Some(raw_freq) => raw_freq.trim().parse::<u32>().map_err(|err| {
                    CoreError::InvalidDictionary(format!(
                        "invalid frequency on line {}: {err}",
                        line_no + 1
                    ))
                })?,
                None => 100,
            };
            entries.push(DictEntry {
                word: UnicodeUtils::normalize(word),
                frequency: freq,
            });
        }

        // Sort lexicographically by word so binary search prefix lookup is O(log N).
        entries.sort_by(|a, b| a.word.cmp(&b.word));
        entries.dedup_by(|a, b| a.word == b.word);
        Ok(Self { entries })
    }

    /// Number of unique Bangla words loaded in the offline dictionary.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` when the dictionary has zero entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns up to `limit` frequency-ranked suggestions for a Bangla prefix
    /// (plus phonetic ambiguity variants when `phonetic` and `roman` are supplied).
    #[must_use]
    pub fn suggest(
        &self,
        bangla_partial: &str,
        roman_partial: Option<&str>,
        phonetic: Option<&PhoneticEngine>,
        limit: usize,
    ) -> Vec<Suggestion> {
        if limit == 0 {
            return Vec::new();
        }

        let normalized_prefix = UnicodeUtils::normalize(bangla_partial);
        let mut results: Vec<Suggestion> = Vec::new();

        if !normalized_prefix.is_empty() {
            results.push(Suggestion {
                word: normalized_prefix.clone(),
                frequency: u32::MAX,
                source: SuggestionSource::PhoneticExact,
            });
        }

        // 1. Direct prefix lookup in sorted offline dictionary.
        let mut dict_matches = self.prefix_matches(&normalized_prefix, limit * 2);

        // 2. If Roman phonetic input is present, generate common Bangla phonetic
        //    consonant ambiguities (e.g., 'd'->'ড', 'dh'->'ঢ', 't'->'ট', 's'->'শ')
        //    so lowercase typing like "dhaka" surfaces "ঢাকা".
        if let (Some(roman), Some(engine)) = (roman_partial, phonetic) {
            for variant in generate_roman_case_variants(roman) {
                let variant_bangla = engine.convert(&variant);
                if variant_bangla != normalized_prefix && !variant_bangla.is_empty() {
                    let exact_matches = self.prefix_matches(&variant_bangla, limit);
                    for mut item in exact_matches {
                        item.source = SuggestionSource::PhoneticDictionaryVariant;
                        dict_matches.push(item);
                    }
                    if self.contains_exact(&variant_bangla) {
                        results.push(Suggestion {
                            word: variant_bangla,
                            frequency: u32::MAX - 1,
                            source: SuggestionSource::PhoneticDictionaryVariant,
                        });
                    }
                }
            }
        }

        dict_matches.sort_by(|a, b| b.frequency.cmp(&a.frequency).then_with(|| a.word.cmp(&b.word)));

        for item in dict_matches {
            if results.len() >= limit {
                break;
            }
            if !results.iter().any(|existing| existing.word == item.word) {
                results.push(item);
            }
        }

        results.truncate(limit);
        results
    }

    fn contains_exact(&self, word: &str) -> bool {
        self.entries
            .binary_search_by(|entry| entry.word.as_str().cmp(word))
            .is_ok()
    }

    fn prefix_matches(&self, prefix: &str, max_collect: usize) -> Vec<Suggestion> {
        if prefix.is_empty() {
            return Vec::new();
        }
        let start = self.entries.partition_point(|e| e.word.as_str() < prefix);
        let mut matches = Vec::new();
        for entry in &self.entries[start..] {
            if !entry.word.starts_with(prefix) {
                break;
            }
            matches.push(Suggestion {
                word: entry.word.clone(),
                frequency: entry.frequency,
                source: SuggestionSource::DictionaryPrefix,
            });
            if matches.len() >= max_collect * 4 {
                break;
            }
        }
        matches.sort_by_key(|a| std::cmp::Reverse(a.frequency));
        matches.truncate(max_collect);
        matches
    }
}

/// Generates high-value uppercase/lowercase Bangla disambiguation candidates
/// for common Avro phonetic shortcuts (capped at 6 variants to stay O(1)).
fn generate_roman_case_variants(roman: &str) -> Vec<String> {
    const SUBSTITUTIONS: &[(&str, &str)] = &[
        ("dh", "Dh"),
        ("th", "Th"),
        ("d", "D"),
        ("t", "T"),
        ("n", "N"),
        ("s", "S"),
        ("o", "O"),
    ];
    let mut variants = Vec::new();
    for &(from, to) in SUBSTITUTIONS {
        if roman.contains(from) {
            variants.push(roman.replacen(from, to, 1));
            if variants.len() >= 6 {
                break;
            }
        }
    }
    variants
}
