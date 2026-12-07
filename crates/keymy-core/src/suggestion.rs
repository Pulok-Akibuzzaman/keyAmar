//! Offline frequency-ranked Bangla dictionary, compressed prefix index,
//! fuzzy phonetic ambiguity scorer, bigram next-word predictor, local user
//! vocabulary tracker, and glide-typing candidate scorer.
//!
//! Zero network access: suggestions are computed strictly from the bundled
//! `dictionary/bangla_words.tsv` or caller-provided offline dictionaries.

use crate::phonetic::PhoneticEngine;
use crate::suffix::SuffixEngine;
use crate::unicode::UnicodeUtils;
use crate::CoreError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
    /// Fuzzy spelling/phonetic confusion match (`স/শ/ষ`, `ন/ণ`, `জ/য`, `ি/ী`, `ু/ূ`, `ৎ/ত`, `ঙ/ং`).
    FuzzyPhoneticCorrection,
    /// Morphological stem + Bangla suffix inflection (e.g., `desh` + `er` -> `দেশের`).
    SuffixInflection,
    /// Matched via the offline autocorrect / emoticon table.
    Autocorrect,
    /// Matched via an offline user-defined text-expansion macro.
    MacroExpansion,
    /// Predicted from the previous committed word via offline bigrams.
    NextWordPrediction,
    /// Previously selected or frequently typed by the user (stored locally).
    UserLearned,
}

/// Ranked candidate returned by [`SuggestionEngine`] or [`BigramPredictor`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub word: String,
    pub frequency: u32,
    pub source: SuggestionSource,
}

#[derive(Debug, Clone)]
struct DictEntry {
    word: Box<str>,
    skeleton: Box<str>,
    frequency: u32,
}

/// In-memory offline suggestion engine backed by a sorted Bangla word list,
/// compressed leading-char range index, and coarse Bangla phonetic skeleton index.
#[derive(Debug, Clone)]
pub struct SuggestionEngine {
    entries: Vec<DictEntry>,
    /// Compressed leading-character slice index `[start, end)` for fast prefix narrowing.
    prefix_ranges: BTreeMap<char, (usize, usize)>,
    suffixes: SuffixEngine,
}

impl SuggestionEngine {
    /// Loads the bundled offline dictionary (`dictionary/bangla_words.tsv`).
    #[cfg(feature = "bundled-assets")]
    pub fn bundled() -> Result<Self, CoreError> {
        Self::from_tsv(BUNDLED_DICT_TSV)
    }

    /// Parses a tab-separated (`word\tfrequency`) dictionary string with NFC normalization.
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
            let normalized = UnicodeUtils::normalize(word);
            let skeleton = phonetic_skeleton(&normalized);
            entries.push(DictEntry {
                word: normalized.into_boxed_str(),
                skeleton: skeleton.into_boxed_str(),
                frequency: freq,
            });
        }

        // Sort lexicographically by NFC word so binary search prefix lookup is O(log N).
        entries.sort_by(|a, b| a.word.cmp(&b.word));
        entries.dedup_by(|a, b| a.word == b.word);
        entries.shrink_to_fit();

        let mut prefix_ranges: BTreeMap<char, (usize, usize)> = BTreeMap::new();
        for (idx, entry) in entries.iter().enumerate() {
            if let Some(first) = entry.word.chars().next() {
                prefix_ranges
                    .entry(first)
                    .and_modify(|r| r.1 = idx + 1)
                    .or_insert((idx, idx + 1));
            }
        }

        Ok(Self {
            entries,
            prefix_ranges,
            suffixes: SuffixEngine::new(),
        })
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

    /// Returns `true` if `word` exists verbatim (after NFC normalization) in the dictionary.
    #[must_use]
    pub fn contains_exact(&self, word: &str) -> bool {
        let normalized = UnicodeUtils::normalize(word);
        let Some(first) = normalized.chars().next() else {
            return false;
        };
        let Some(&(start, end)) = self.prefix_ranges.get(&first) else {
            return false;
        };
        self.entries[start..end]
            .binary_search_by(|entry| entry.word.as_ref().cmp(normalized.as_str()))
            .is_ok()
    }

    /// Returns up to `limit` frequency- and fuzzy-phonetic-ranked suggestions
    /// for a Bangla prefix (plus phonetic ambiguity variants and suffix inflections).
    #[must_use]
    pub fn suggest(
        &self,
        bangla_partial: &str,
        roman_partial: Option<&str>,
        phonetic: Option<&PhoneticEngine>,
        limit: usize,
    ) -> Vec<Suggestion> {
        self.suggest_with_user_vocab(bangla_partial, roman_partial, phonetic, None, limit)
    }

    /// Ranked suggestions boosted by optional local [`UserVocabularyTracker`] frequencies.
    #[must_use]
    pub fn suggest_with_user_vocab(
        &self,
        bangla_partial: &str,
        roman_partial: Option<&str>,
        phonetic: Option<&PhoneticEngine>,
        user_vocab: Option<&UserVocabularyTracker>,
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

        // 1. Direct prefix lookup in compressed-range sorted offline dictionary.
        let mut candidates = self.prefix_matches(&normalized_prefix, limit * 3);

        // 2. Phonetic ambiguity variants + fuzzy spelling/phonetic skeleton matches + suffixes.
        let query_skeleton = phonetic_skeleton(&normalized_prefix);
        if let (Some(roman), Some(engine)) = (roman_partial, phonetic) {
            for variant in generate_roman_case_variants(roman) {
                let variant_bangla = engine.convert(&variant);
                if variant_bangla != normalized_prefix && !variant_bangla.is_empty() {
                    for mut item in self.prefix_matches(&variant_bangla, limit) {
                        item.source = SuggestionSource::PhoneticDictionaryVariant;
                        candidates.push(item);
                    }
                    if self.contains_exact(&variant_bangla) {
                        candidates.push(Suggestion {
                            word: variant_bangla,
                            frequency: u32::MAX - 1,
                            source: SuggestionSource::PhoneticDictionaryVariant,
                        });
                    }
                }
            }

            if !query_skeleton.is_empty() {
                for entry in &self.entries {
                    if entry.skeleton.as_ref() == query_skeleton
                        || (query_skeleton.len() >= 2 && entry.skeleton.starts_with(&query_skeleton))
                    {
                        let source = if entry.word.as_ref() != normalized_prefix
                            && shares_bangla_confusion(&normalized_prefix, &entry.word)
                        {
                            SuggestionSource::FuzzyPhoneticCorrection
                        } else {
                            SuggestionSource::PhoneticDictionaryVariant
                        };
                        candidates.push(Suggestion {
                            word: entry.word.to_string(),
                            frequency: entry.frequency,
                            source,
                        });
                    }
                }
            }

            for (stem_roman, suffix_bangla) in self.suffixes.split_candidates(roman) {
                let stem_bangla = engine.convert(stem_roman);
                let stem_skeleton = phonetic_skeleton(&stem_bangla);
                let mut stem_hits: Vec<&DictEntry> = self
                    .entries
                    .iter()
                    .filter(|e| {
                        e.word.as_ref() == stem_bangla
                            || (!stem_skeleton.is_empty() && e.skeleton.as_ref() == stem_skeleton)
                    })
                    .collect();
                stem_hits.sort_by_key(|e| std::cmp::Reverse(e.frequency));
                for hit in stem_hits.into_iter().take(2) {
                    let inflected = self.suffixes.attach_suffix(&hit.word, suffix_bangla);
                    candidates.push(Suggestion {
                        word: inflected,
                        frequency: hit.frequency,
                        source: SuggestionSource::SuffixInflection,
                    });
                }
            }
        } else if !normalized_prefix.is_empty() && candidates.len() < limit {
            // Direct Bangla fuzzy typo recovery even without Roman input (e.g., spellcheck / fixed layout).
            let q_len = normalized_prefix.chars().count();
            for entry in &self.entries {
                if !query_skeleton.is_empty() && entry.skeleton.as_ref() == query_skeleton {
                    candidates.push(Suggestion {
                        word: entry.word.to_string(),
                        frequency: entry.frequency,
                        source: SuggestionSource::FuzzyPhoneticCorrection,
                    });
                    continue;
                }
                let e_len = entry.word.chars().count();
                if q_len.abs_diff(e_len) <= 2 && fuzzy_phonetic_distance(&normalized_prefix, &entry.word) <= 3 {
                    candidates.push(Suggestion {
                        word: entry.word.to_string(),
                        frequency: entry.frequency,
                        source: SuggestionSource::FuzzyPhoneticCorrection,
                    });
                }
            }
        }

        // Apply local user frequency boost when tracker is provided.
        if let Some(vocab) = user_vocab {
            for cand in &mut candidates {
                let boost = vocab.word_frequency(&cand.word).saturating_mul(250);
                cand.frequency = cand.frequency.saturating_add(boost);
            }
        }

        // Precompute fuzzy + Damerau-Levenshtein keys once per candidate (O(K) instead of O(K log K)).
        candidates.sort_by_cached_key(|cand| {
            (
                fuzzy_phonetic_distance(&normalized_prefix, &cand.word),
                damerau_levenshtein(&normalized_prefix, &cand.word),
                std::cmp::Reverse(cand.frequency),
                cand.word.clone(),
            )
        });

        for item in candidates {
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

    /// Searches all dictionary words matching a phonetic skeleton (used by glide typing).
    #[must_use]
    pub fn words_matching_skeleton(&self, skeleton: &str, limit: usize) -> Vec<Suggestion> {
        if skeleton.is_empty() || limit == 0 {
            return Vec::new();
        }
        let mut hits: Vec<Suggestion> = self
            .entries
            .iter()
            .filter(|e| e.skeleton.as_ref() == skeleton || e.skeleton.starts_with(skeleton))
            .map(|e| Suggestion {
                word: e.word.to_string(),
                frequency: e.frequency,
                source: SuggestionSource::PhoneticDictionaryVariant,
            })
            .collect();
        hits.sort_by(|a, b| {
            a.word
                .chars()
                .count()
                .cmp(&b.word.chars().count())
                .then_with(|| b.frequency.cmp(&a.frequency))
        });
        hits.truncate(limit);
        hits
    }

    fn prefix_matches(&self, prefix: &str, max_collect: usize) -> Vec<Suggestion> {
        if prefix.is_empty() || max_collect == 0 {
            return Vec::new();
        }
        let Some(first) = prefix.chars().next() else {
            return Vec::new();
        };
        let Some(&(bucket_start, bucket_end)) = self.prefix_ranges.get(&first) else {
            return Vec::new();
        };
        let slice = &self.entries[bucket_start..bucket_end];
        let start = slice.partition_point(|e| e.word.as_ref() < prefix);
        let mut matches = Vec::new();
        for entry in &slice[start..] {
            if !entry.word.starts_with(prefix) {
                break;
            }
            matches.push(Suggestion {
                word: entry.word.to_string(),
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

/// Local user-learned vocabulary and bigram frequency tracker (strictly local persistence).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserVocabularyTracker {
    #[serde(default)]
    word_freq: BTreeMap<String, u32>,
    #[serde(default)]
    bigrams: BTreeMap<String, BTreeMap<String, u32>>,
}

impl UserVocabularyTracker {
    /// Creates an empty tracker.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records an occurrence of a committed Bangla word.
    pub fn record_word(&mut self, word: &str) {
        let normalized = UnicodeUtils::normalize(word.trim());
        if normalized.is_empty() {
            return;
        }
        let entry = self.word_freq.entry(normalized).or_insert(0);
        *entry = entry.saturating_add(1);
    }

    /// Records a `(prev_word -> next_word)` bigram transition for offline next-word prediction.
    pub fn record_bigram(&mut self, prev_word: &str, next_word: &str) {
        let prev = UnicodeUtils::normalize(prev_word.trim());
        let next = UnicodeUtils::normalize(next_word.trim());
        if prev.is_empty() || next.is_empty() {
            return;
        }
        let next_map = self.bigrams.entry(prev).or_default();
        let count = next_map.entry(next).or_insert(0);
        *count = count.saturating_add(1);
    }

    /// Returns the locally observed frequency for `word`.
    #[must_use]
    pub fn word_frequency(&self, word: &str) -> u32 {
        let normalized = UnicodeUtils::normalize(word.trim());
        self.word_freq.get(&normalized).copied().unwrap_or(0)
    }

    /// Returns locally learned next-word predictions following `prev_word`.
    #[must_use]
    pub fn predict_next(&self, prev_word: &str, limit: usize) -> Vec<(String, u32)> {
        if limit == 0 {
            return Vec::new();
        }
        let prev = UnicodeUtils::normalize(prev_word.trim());
        let Some(next_map) = self.bigrams.get(&prev) else {
            return Vec::new();
        };
        let mut items: Vec<(String, u32)> = next_map.iter().map(|(k, &v)| (k.clone(), v)).collect();
        items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        items.truncate(limit);
        items
    }

    /// Serializes local vocabulary and bigram counts as JSON for on-disk / IndexedDB / SQLite storage.
    pub fn export_json(&self) -> Result<String, CoreError> {
        serde_json::to_string_pretty(self)
            .map_err(|err| CoreError::InvalidDictionary(format!("vocab serialize error: {err}")))
    }

    /// Merges previously saved local JSON vocabulary and bigram frequencies into this tracker.
    pub fn import_json(&mut self, json: &str) -> Result<(), CoreError> {
        let parsed: Self = serde_json::from_str(json)
            .map_err(|err| CoreError::InvalidDictionary(format!("vocab parse error: {err}")))?;
        for (w, freq) in parsed.word_freq {
            let entry = self.word_freq.entry(w).or_insert(0);
            *entry = entry.saturating_add(freq);
        }
        for (prev, next_map) in parsed.bigrams {
            let target = self.bigrams.entry(prev).or_default();
            for (next, freq) in next_map {
                let entry = target.entry(next).or_insert(0);
                *entry = entry.saturating_add(freq);
            }
        }
        Ok(())
    }
}

/// Offline Bangla bigram next-word predictor combining curated Bangla collocations
/// with locally learned user frequencies.
#[derive(Debug, Clone)]
pub struct BigramPredictor {
    static_bigrams: BTreeMap<&'static str, &'static [(&'static str, u32)]>,
}

impl Default for BigramPredictor {
    fn default() -> Self {
        Self::new()
    }
}

impl BigramPredictor {
    /// Initializes the built-in offline Bangla bigram collocation table.
    #[must_use]
    pub fn new() -> Self {
        let mut static_bigrams: BTreeMap<&'static str, &'static [(&'static str, u32)]> =
            BTreeMap::new();
        static_bigrams.insert("আমি", &[("ভালোবাসি", 900), ("আছি", 850), ("করি", 800), ("যাব", 750), ("লিখছি", 700)]);
        static_bigrams.insert("আমার", &[("সোনার", 950), ("বাংলা", 900), ("দেশ", 850), ("নাম", 800), ("মা", 750)]);
        static_bigrams.insert("সোনার", &[("বাংলা", 980), ("দেশ", 800)]);
        static_bigrams.insert("বাংলা", &[("ভাষা", 960), ("দেশ", 920), ("সাহিত্য", 820), ("লিখি", 780)]);
        static_bigrams.insert("বাংলাদেশ", &[("আমার", 900), ("আমাদের", 860), ("জিন্দাবাদ", 780)]);
        static_bigrams.insert("কেমন", &[("আছেন", 950), ("আছো", 900), ("আছিস", 800)]);
        static_bigrams.insert("ভালো", &[("আছি", 950), ("লাগে", 880), ("থাকবেন", 840)]);
        static_bigrams.insert("শুভ", &[("সকাল", 940), ("রাত্রি", 910), ("জন্মদিন", 890), ("নববর্ষ", 860)]);
        static_bigrams.insert("ধন্যবাদ", &[("সবাইকে", 920), ("ভাই", 860), ("আপনাকে", 840)]);
        static_bigrams.insert("আপনি", &[("কেমন", 940), ("কোথায়", 860), ("ভালো", 820)]);
        static_bigrams.insert("আমরা", &[("সবাই", 920), ("বাঙালি", 880), ("করি", 820)]);
        Self { static_bigrams }
    }

    /// Predicts up to `limit` next words given `prev_word` and local `user_vocab`.
    #[must_use]
    pub fn predict_next(
        &self,
        prev_word: &str,
        user_vocab: Option<&UserVocabularyTracker>,
        limit: usize,
    ) -> Vec<Suggestion> {
        if limit == 0 {
            return Vec::new();
        }
        let normalized_prev = UnicodeUtils::normalize(prev_word.trim());
        if normalized_prev.is_empty() {
            return Vec::new();
        }

        let mut merged: BTreeMap<String, (u32, SuggestionSource)> = BTreeMap::new();
        if let Some(pairs) = self.static_bigrams.get(normalized_prev.as_str()) {
            for &(next, score) in *pairs {
                merged.insert(next.to_string(), (score, SuggestionSource::NextWordPrediction));
            }
        }
        if let Some(vocab) = user_vocab {
            for (next, count) in vocab.predict_next(&normalized_prev, limit * 2) {
                let boost = count.saturating_mul(1000);
                merged
                    .entry(next)
                    .and_modify(|(s, src)| {
                        *s = s.saturating_add(boost);
                        *src = SuggestionSource::NextWordPrediction;
                    })
                    .or_insert((boost, SuggestionSource::NextWordPrediction));
            }
        }

        let mut out: Vec<Suggestion> = merged
            .into_iter()
            .map(|(word, (frequency, source))| Suggestion {
                word,
                frequency,
                source,
            })
            .collect();
        out.sort_by(|a, b| b.frequency.cmp(&a.frequency).then_with(|| a.word.cmp(&b.word)));
        out.truncate(limit);
        out
    }
}

/// Normalized `(x, y)` key center in `[0.0, 1.0]` space for offline glide/swipe typing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlideKeyPos {
    pub ch: char,
    pub x: f32,
    pub y: f32,
}

/// Offline glide/swipe-typing path-to-candidate scorer mapping touch coordinates
/// over QWERTY phonetic geometry to Bangla dictionary candidates.
#[derive(Debug, Clone)]
pub struct GlideTypingEngine {
    keys: Vec<GlideKeyPos>,
}

impl Default for GlideTypingEngine {
    fn default() -> Self {
        Self::qwerty_default()
    }
}

impl GlideTypingEngine {
    /// Standard 3-row QWERTY normalized key centers (`x, y` in `0.0..=1.0`).
    #[must_use]
    pub fn qwerty_default() -> Self {
        let rows: [(&str, f32, f32); 3] = [
            ("qwertyuiop", 0.0, 0.20),
            ("asdfghjkl", 0.05, 0.50),
            ("zxcvbnm", 0.15, 0.80),
        ];
        let mut keys = Vec::new();
        for (chars, x_offset, y) in rows {
            for (idx, ch) in chars.chars().enumerate() {
                let x = x_offset + (idx as f32 + 0.5) * 0.095;
                keys.push(GlideKeyPos { ch, x, y });
            }
        }
        Self { keys }
    }

    /// Maps a touch path `points` (`(x, y)` in `0.0..=1.0`) to ranked Bangla candidates.
    #[must_use]
    pub fn decode_path(
        &self,
        points: &[(f32, f32)],
        phonetic: &PhoneticEngine,
        suggestions: &SuggestionEngine,
        limit: usize,
    ) -> Vec<Suggestion> {
        if points.is_empty() || limit == 0 {
            return Vec::new();
        }
        let mut raw_roman = String::new();
        for &(px, py) in points {
            let mut best: Option<(char, f32)> = None;
            for k in &self.keys {
                let dx = px - k.x;
                let dy = py - k.y;
                let dist2 = dx * dx + dy * dy;
                if match best {
                    None => true,
                    Some((_, bd)) => dist2 < bd,
                } {
                    best = Some((k.ch, dist2));
                }
            }
            if let Some((ch, _)) = best {
                if !raw_roman.ends_with(ch) {
                    raw_roman.push(ch);
                }
            }
        }

        if raw_roman.is_empty() {
            return Vec::new();
        }
        let bangla = phonetic.convert(&raw_roman);
        let skel = phonetic_skeleton(&bangla);
        let mut results = suggestions.suggest(&bangla, Some(&raw_roman), Some(phonetic), limit);
        if results.len() < limit && !skel.is_empty() {
            for extra in suggestions.words_matching_skeleton(&skel, limit) {
                if !results.iter().any(|r| r.word == extra.word) {
                    results.push(extra);
                }
            }
        }
        results.truncate(limit);
        results
    }
}

/// Splits leading and trailing ASCII punctuation padding from a token,
/// returning `(begin_padding, middle_word, end_padding)` like `ibus-avro`'s `_separatePadding`.
#[must_use]
pub fn separate_padding(input: &str) -> (&str, &str, &str) {
    let is_pad = |ch: char| {
        matches!(
            ch,
            '"' | '\''
                | '('
                | ')'
                | '['
                | ']'
                | '{'
                | '}'
                | '<'
                | '>'
                | '!'
                | '?'
                | ','
                | ';'
                | '-'
                | '_'
                | '*'
                | '/'
                | '~'
                | '@'
                | '#'
                | '%'
                | '&'
                | '='
                | '+'
                | '|'
                | '.'
                | ':'
        )
    };

    let mut start = 0;
    for (idx, ch) in input.char_indices() {
        if is_pad(ch) {
            start = idx + ch.len_utf8();
        } else {
            break;
        }
    }

    if start == input.len() {
        return (input, "", "");
    }

    let mut end = input.len();
    for (idx, ch) in input[start..].char_indices().rev() {
        if is_pad(ch) {
            end = start + idx;
        } else {
            break;
        }
    }

    (&input[..start], &input[start..end], &input[end..])
}

/// Returns `true` when `a` and `b` belong to a common Bangla phonetic/orthographic
/// confusion class (`স/শ/ষ`, `ন/ণ`, `জ/য`, `ি/ী`, `ু/ূ`, `ৎ/ত`, `ঙ/ং`, etc.).
#[must_use]
pub const fn is_bangla_confusion_pair(a: char, b: char) -> bool {
    if a == b {
        return true;
    }
    matches!(
        (a, b),
        ('স' | 'শ' | 'ষ', 'স' | 'শ' | 'ষ')
            | ('ন' | 'ণ', 'ন' | 'ণ')
            | ('জ' | 'য', 'জ' | 'য')
            | ('ি' | 'ী', 'ি' | 'ী')
            | ('ই' | 'ঈ', 'ই' | 'ঈ')
            | ('ু' | 'ূ', 'ু' | 'ূ')
            | ('উ' | 'ঊ', 'উ' | 'ঊ')
            | ('ৎ' | 'ত', 'ৎ' | 'ত')
            | ('ঙ' | 'ং', 'ঙ' | 'ং')
            | ('ত' | 'ট', 'ত' | 'ট')
            | ('থ' | 'ঠ', 'থ' | 'ঠ')
            | ('দ' | 'ড', 'দ' | 'ড')
            | ('ধ' | 'ঢ', 'ধ' | 'ঢ')
            | ('ব' | 'ভ', 'ব' | 'ভ')
            | ('ক' | 'খ', 'ক' | 'খ')
            | ('গ' | 'ঘ', 'গ' | 'ঘ')
            | ('চ' | 'ছ', 'চ' | 'ছ')
            | ('প' | 'ফ', 'প' | 'ফ')
    )
}

fn shares_bangla_confusion(a: &str, b: &str) -> bool {
    a.chars()
        .zip(b.chars())
        .any(|(ca, cb)| ca != cb && is_bangla_confusion_pair(ca, cb))
}

/// Zero-heap-allocation stack-buffered weighted edit distance for Bangla words <= 63 chars.
fn weighted_osa_distance(
    a: &str,
    b: &str,
    ins_del_cost: usize,
    transposition_cost: usize,
    sub_cost_fn: impl Fn(char, char) -> usize,
) -> usize {
    const STACK_CAP: usize = 64;

    let mut a_stack = ['\0'; STACK_CAP];
    let mut b_stack = ['\0'; STACK_CAP];
    let mut a_heap = Vec::new();
    let mut b_heap = Vec::new();

    let n = a.chars().count();
    let m = b.chars().count();
    if n == 0 {
        return m * ins_del_cost;
    }
    if m == 0 {
        return n * ins_del_cost;
    }

    let a_chars: &[char] = if n <= STACK_CAP {
        for (i, ch) in a.chars().enumerate() {
            a_stack[i] = ch;
        }
        &a_stack[..n]
    } else {
        a_heap.extend(a.chars());
        &a_heap
    };

    let b_chars: &[char] = if m <= STACK_CAP {
        for (j, ch) in b.chars().enumerate() {
            b_stack[j] = ch;
        }
        &b_stack[..m]
    } else {
        b_heap.extend(b.chars());
        &b_heap
    };

    if m < STACK_CAP {
        let mut row0 = [0usize; STACK_CAP];
        let mut row1 = [0usize; STACK_CAP];
        let mut row2 = [0usize; STACK_CAP];
        for (j, cell) in row1.iter_mut().enumerate().take(m + 1) {
            *cell = j * ins_del_cost;
        }
        for i in 1..=n {
            row2[0] = i * ins_del_cost;
            let ca = a_chars[i - 1];
            for j in 1..=m {
                let cb = b_chars[j - 1];
                let sub_cost = sub_cost_fn(ca, cb);
                let mut best = (row1[j] + ins_del_cost)
                    .min(row2[j - 1] + ins_del_cost)
                    .min(row1[j - 1] + sub_cost);
                if i > 1 && j > 1 && ca == b_chars[j - 2] && a_chars[i - 2] == cb {
                    best = best.min(row0[j - 2] + transposition_cost.min(sub_cost));
                }
                row2[j] = best;
            }
            row0[..=m].copy_from_slice(&row1[..=m]);
            row1[..=m].copy_from_slice(&row2[..=m]);
        }
        return row1[m];
    }

    let mut row0 = vec![0usize; m + 1];
    let mut row1: Vec<usize> = (0..=m).map(|j| j * ins_del_cost).collect();
    let mut row2 = vec![0usize; m + 1];
    for i in 1..=n {
        row2[0] = i * ins_del_cost;
        let ca = a_chars[i - 1];
        for j in 1..=m {
            let cb = b_chars[j - 1];
            let sub_cost = sub_cost_fn(ca, cb);
            let mut best = (row1[j] + ins_del_cost)
                .min(row2[j - 1] + ins_del_cost)
                .min(row1[j - 1] + sub_cost);
            if i > 1 && j > 1 && ca == b_chars[j - 2] && a_chars[i - 2] == cb {
                best = best.min(row0[j - 2] + transposition_cost.min(sub_cost));
            }
            row2[j] = best;
        }
        row0.copy_from_slice(&row1);
        row1.copy_from_slice(&row2);
    }
    row1[m]
}

/// Weighted phonetic edit distance scoring Bangla confusion pairs (`স/শ/ষ`, `ন/ণ`,
/// `জ/য`, `ি/ী`, `ু/ূ`, `ৎ/ত`, `ঙ/ং`) at cost 1 and unrelated substitutions at cost 3.
#[must_use]
pub fn fuzzy_phonetic_distance(a: &str, b: &str) -> usize {
    weighted_osa_distance(a, b, 2, 1, |ca, cb| {
        if ca == cb {
            0
        } else if is_bangla_confusion_pair(ca, cb) {
            1
        } else {
            3
        }
    })
}

/// Computes character-level Damerau-Levenshtein edit distance (optimal string alignment)
/// for ranking Bangla phonetic candidates cleanly across UTF-8 codepoints.
#[must_use]
pub fn damerau_levenshtein(a: &str, b: &str) -> usize {
    weighted_osa_distance(a, b, 1, 1, |ca, cb| usize::from(ca != cb))
}

/// Maps a Bangla string to a coarse phonetic skeleton folding aspirated,
/// dental/retroflex, sibilant, and long/short vowel distinctions.
#[must_use]
pub fn phonetic_skeleton(bangla: &str) -> String {
    let precomposed = bangla
        .replace("ড\u{09BC}", "\u{09DC}")
        .replace("ঢ\u{09BC}", "\u{09DD}")
        .replace("য\u{09BC}", "\u{09DF}");
    let mut out = String::with_capacity(precomposed.len());
    for ch in precomposed.chars() {
        let mapped = match ch {
            'অ' | 'আ' | 'া' => Some('a'),
            'ই' | 'ঈ' | 'ি' | 'ী' => Some('i'),
            'উ' | 'ঊ' | 'ু' | 'ূ' => Some('u'),
            'এ' | 'ঐ' | 'ে' | 'ৈ' => Some('e'),
            'ও' | 'ঔ' | 'ো' | 'ৌ' => Some('o'),
            'ক' | 'খ' => Some('k'),
            'গ' | 'ঘ' => Some('g'),
            'ঙ' | 'ং' => Some('N'),
            'চ' | 'ছ' => Some('c'),
            'জ' | 'ঝ' | 'য' => Some('j'),
            'ট' | 'ঠ' | 'ত' | 'থ' | 'ৎ' => Some('t'),
            'ড' | 'ঢ' | 'দ' | 'ধ' => Some('d'),
            'ণ' | 'ন' | 'ঞ' => Some('n'),
            'প' | 'ফ' => Some('p'),
            'ব' | 'ভ' => Some('b'),
            'ম' => Some('m'),
            'র' | '\u{09DC}' | '\u{09DD}' | 'ঋ' | 'ৃ' => Some('r'),
            'ল' => Some('l'),
            'শ' | 'ষ' | 'স' => Some('s'),
            'হ' | 'ঃ' => Some('h'),
            '\u{09DF}' => Some('y'),
            // Ignore hasanta, chandrabindu, nukta when building coarse skeleton.
            '্' | 'ঁ' | '়' => None,
            other if other.is_ascii_alphanumeric() => Some(other.to_ascii_lowercase()),
            _ => None,
        };
        if let Some(m) = mapped {
            if !out.ends_with(m) {
                out.push(m);
            }
        }
    }
    out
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damerau_levenshtein_handles_utf8_and_transpositions() {
        assert_eq!(damerau_levenshtein("আমি", "আমি"), 0);
        assert_eq!(damerau_levenshtein("আম", "আমি"), 1);
        assert_eq!(damerau_levenshtein("ab", "ba"), 1);
        assert_eq!(damerau_levenshtein("", "বাংলা"), 5);
    }

    #[test]
    fn fuzzy_phonetic_recovers_bangla_confusion_pairs() {
        // স/শ/ষ, ন/ণ, জ/য, ি/ী, ু/ূ, ৎ/ত, ঙ/ং
        assert!(fuzzy_phonetic_distance("ভাসা", "ভাষা") < fuzzy_phonetic_distance("ভাসা", "ভাকা"));
        assert!(fuzzy_phonetic_distance("কারন", "কারণ") == 1);
        assert!(fuzzy_phonetic_distance("যদি", "জদি") == 1);
        assert!(fuzzy_phonetic_distance("নদি", "নদী") == 1);
        assert!(fuzzy_phonetic_distance("দুর", "দূর") == 1);
        assert!(fuzzy_phonetic_distance("হঠাত", "হঠাৎ") == 1);
        assert!(fuzzy_phonetic_distance("বাঙলা", "বাংলা") == 1);

        let dict = SuggestionEngine::bundled().unwrap();
        let recovered = dict.suggest("ভাষা", None, None, 5);
        assert!(recovered.iter().any(|s| s.word == "ভাষা"));
        let typo = dict.suggest("ভাসা", None, None, 5);
        assert!(typo.iter().any(|s| s.word == "ভাষা"));
    }

    #[test]
    fn bigram_predictor_and_user_vocab_tracker_work_offline() {
        let mut vocab = UserVocabularyTracker::new();
        vocab.record_word("বাংলা");
        vocab.record_bigram("আমি", "লিখব");
        vocab.record_bigram("আমি", "লিখব");

        let json = vocab.export_json().unwrap();
        let mut restored = UserVocabularyTracker::new();
        restored.import_json(&json).unwrap();
        assert_eq!(restored.word_frequency("বাংলা"), 1);

        let predictor = BigramPredictor::new();
        let preds = predictor.predict_next("আমি", Some(&restored), 5);
        assert_eq!(preds.first().map(|s| s.word.as_str()), Some("লিখব"));
        assert!(preds.iter().any(|s| s.word == "ভালোবাসি"));
    }

    #[test]
    fn glide_typing_scores_candidates_from_qwerty_path() {
        let phonetic = PhoneticEngine::bundled().unwrap();
        let dict = SuggestionEngine::bundled().unwrap();
        let glide = GlideTypingEngine::qwerty_default();
        // Path roughly visiting a -> m -> i on QWERTY
        let pts = [(0.0975, 0.50), (0.7675, 0.80), (0.7125, 0.20)];
        let res = glide.decode_path(&pts, &phonetic, &dict, 5);
        assert!(res.iter().any(|s| s.word == "আমি"));
    }

    #[test]
    fn padding_separator_extracts_begin_middle_end() {
        assert_eq!(separate_padding("(ami)"), ("(", "ami", ")"));
        assert_eq!(separate_padding("...bangla!"), ("...", "bangla", "!"));
        assert_eq!(separate_padding(":)"), (":)", "", ""));
    }

    #[test]
    fn suffix_inflections_appear_for_dictionary_roots() {
        let phonetic = PhoneticEngine::bundled().unwrap();
        let dict = SuggestionEngine::bundled().unwrap();
        let res = dict.suggest(&phonetic.convert("desher"), Some("desher"), Some(&phonetic), 5);
        assert!(res.iter().any(|s| s.word == "দেশের"));
    }
}
