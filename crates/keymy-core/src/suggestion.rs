//! Offline frequency-ranked Bangla dictionary, phonetic fuzzy search,
//! Damerau-Levenshtein ranking, and suffix-inflection suggestion engine.
//!
//! Zero network access: suggestions are computed strictly from the bundled
//! `dictionary/bangla_words.tsv` or caller-provided offline dictionaries.

use crate::phonetic::PhoneticEngine;
use crate::suffix::SuffixEngine;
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
    /// Morphological stem + Bangla suffix inflection (e.g., `desh` + `er` -> `দেশের`).
    SuffixInflection,
    /// Matched via the offline autocorrect / emoticon table.
    Autocorrect,
    /// Previously selected by the user for this Roman input (stored locally).
    UserLearned,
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
    skeleton: String,
    frequency: u32,
}

/// In-memory offline suggestion engine backed by a sorted Bangla word list
/// and coarse Bangla phonetic skeleton index.
#[derive(Debug, Clone)]
pub struct SuggestionEngine {
    entries: Vec<DictEntry>,
    suffixes: SuffixEngine,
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
            let normalized = UnicodeUtils::normalize(word);
            let skeleton = phonetic_skeleton(&normalized);
            entries.push(DictEntry {
                word: normalized,
                skeleton,
                frequency: freq,
            });
        }

        // Sort lexicographically by word so binary search prefix lookup is O(log N).
        entries.sort_by(|a, b| a.word.cmp(&b.word));
        entries.dedup_by(|a, b| a.word == b.word);
        Ok(Self {
            entries,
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

    /// Returns `true` if `word` exists verbatim in the offline dictionary.
    #[must_use]
    pub fn contains_exact(&self, word: &str) -> bool {
        self.entries
            .binary_search_by(|entry| entry.word.as_str().cmp(word))
            .is_ok()
    }

    /// Returns up to `limit` frequency- and edit-distance-ranked suggestions
    /// for a Bangla prefix (plus phonetic ambiguity variants and suffix inflections
    /// when `phonetic` and `roman_partial` are supplied).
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
        let mut candidates = self.prefix_matches(&normalized_prefix, limit * 3);

        // 2. Phonetic ambiguity variants + coarse phonetic skeleton search + suffix inflections.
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

            // Coarse phonetic skeleton scan handles dental/retroflex/sibilant/vowel folding.
            let query_skeleton = phonetic_skeleton(&normalized_prefix);
            if !query_skeleton.is_empty() {
                for entry in &self.entries {
                    if entry.skeleton == query_skeleton
                        || (query_skeleton.len() >= 2 && entry.skeleton.starts_with(&query_skeleton))
                    {
                        candidates.push(Suggestion {
                            word: entry.word.clone(),
                            frequency: entry.frequency,
                            source: SuggestionSource::PhoneticDictionaryVariant,
                        });
                    }
                }
            }

            // Morphological suffix inflections: split `roman` into `(stem, suffix)`
            // and inflect matching stem words from the offline dictionary.
            for (stem_roman, suffix_bangla) in self.suffixes.split_candidates(roman) {
                let stem_bangla = engine.convert(stem_roman);
                let stem_skeleton = phonetic_skeleton(&stem_bangla);
                let mut stem_hits: Vec<&DictEntry> = self
                    .entries
                    .iter()
                    .filter(|e| {
                        e.word == stem_bangla
                            || (!stem_skeleton.is_empty() && e.skeleton == stem_skeleton)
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
        }

        // Rank by Damerau-Levenshtein distance to the exact phonetic word, then by corpus frequency.
        candidates.sort_by(|a, b| {
            let da = damerau_levenshtein(&normalized_prefix, &a.word);
            let db = damerau_levenshtein(&normalized_prefix, &b.word);
            da.cmp(&db)
                .then_with(|| b.frequency.cmp(&a.frequency))
                .then_with(|| a.word.cmp(&b.word))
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

/// Computes character-level Damerau-Levenshtein edit distance (optimal string alignment)
/// for ranking Bangla phonetic candidates cleanly across UTF-8 codepoints.
#[must_use]
pub fn damerau_levenshtein(a: &str, b: &str) -> usize {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let n = a_chars.len();
    let m = b_chars.len();

    if n == 0 {
        return m;
    }
    if m == 0 {
        return n;
    }

    let mut dp = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in dp.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in dp[0].iter_mut().enumerate() {
        *cell = j;
    }

    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(a_chars[i - 1] != b_chars[j - 1]);
            let mut best = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);

            if i > 1
                && j > 1
                && a_chars[i - 1] == b_chars[j - 2]
                && a_chars[i - 2] == b_chars[j - 1]
            {
                best = best.min(dp[i - 2][j - 2] + cost);
            }
            dp[i][j] = best;
        }
    }

    dp[n][m]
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
            if out.chars().next_back() != Some(m) {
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
