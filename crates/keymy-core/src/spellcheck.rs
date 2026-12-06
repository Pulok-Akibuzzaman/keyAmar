//! Offline Bangla spell checker powered by the bundled frequency dictionary,
//! phonetic skeleton folding, and Damerau-Levenshtein edit distance.
//!
//! Inspired by Avro Keyboard 5.6.0's `Avro Spell Checker.exe`, running 100%
//! locally with zero AI training and zero network requests.

use crate::suggestion::{
    damerau_levenshtein, phonetic_skeleton, separate_padding, SuggestionEngine,
};
use crate::unicode::UnicodeUtils;

/// Result of checking a single Bangla word offline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpellCheckIssue {
    /// Original word as found in input text (excluding surrounding punctuation).
    pub word: String,
    /// Zero-based character offset in the input string.
    pub char_offset: usize,
    /// Ranked replacement suggestions from the offline dictionary.
    pub suggestions: Vec<String>,
}

/// Offline Bangla spell checker reusing [`SuggestionEngine`].
pub struct SpellChecker<'a> {
    dict: &'a SuggestionEngine,
}

impl<'a> SpellChecker<'a> {
    /// Wraps an existing [`SuggestionEngine`] without duplicating dictionary memory.
    #[must_use]
    pub const fn new(dict: &'a SuggestionEngine) -> Self {
        Self { dict }
    }

    /// Returns `true` if `word` (ignoring surrounding punctuation) is valid in the offline dictionary.
    #[must_use]
    pub fn is_correct(&self, word: &str) -> bool {
        let (_, middle, _) = separate_padding(word);
        let clean = trim_bangla_punctuation(middle);
        if clean.is_empty() || !clean.chars().any(UnicodeUtils::is_bangla_char) {
            return true;
        }
        // Ignore pure Bangla numerals.
        if clean.chars().all(|c| matches!(c, '০'..='৯')) {
            return true;
        }
        let normalized = UnicodeUtils::normalize(clean);
        self.dict.contains_exact(&normalized)
    }

    /// Returns up to `limit` spelling corrections for a single Bangla word.
    #[must_use]
    pub fn suggest_corrections(&self, word: &str, limit: usize) -> Vec<String> {
        let (_, middle, _) = separate_padding(word);
        let clean = trim_bangla_punctuation(middle);
        if clean.is_empty() || limit == 0 {
            return Vec::new();
        }
        let normalized = UnicodeUtils::normalize(clean);
        let mut ranked = self.dict.suggest(&normalized, None, None, limit * 2);

        // Also match coarse phonetic skeleton when exact prefix is empty/weak.
        let skel = phonetic_skeleton(&normalized);
        if !skel.is_empty() && ranked.len() <= 1 {
            // Query via prefix on first character to keep lookup fast.
            if let Some(first) = normalized.chars().next() {
                let first_str = first.to_string();
                for cand in self.dict.suggest(&first_str, None, None, 20) {
                    if !ranked.iter().any(|r| r.word == cand.word) {
                        ranked.push(cand);
                    }
                }
            }
        }

        ranked.retain(|s| s.word != normalized);
        ranked.sort_by(|a, b| {
            let da = damerau_levenshtein(&normalized, &a.word);
            let db = damerau_levenshtein(&normalized, &b.word);
            da.cmp(&db).then_with(|| b.frequency.cmp(&a.frequency))
        });

        ranked.into_iter().take(limit).map(|s| s.word).collect()
    }

    /// Scans a multi-word Bangla text and returns misspelled tokens with suggestions.
    #[must_use]
    pub fn check_text(&self, text: &str, max_suggestions: usize) -> Vec<SpellCheckIssue> {
        let mut issues = Vec::new();
        let mut char_offset = 0usize;

        for chunk in text.split_inclusive(char::is_whitespace) {
            let token = chunk.trim_end_matches(char::is_whitespace);
            if !token.is_empty() && !self.is_correct(token) {
                let (_, middle, _) = separate_padding(token);
                let clean = trim_bangla_punctuation(middle);
                issues.push(SpellCheckIssue {
                    word: clean.to_string(),
                    char_offset,
                    suggestions: self.suggest_corrections(clean, max_suggestions),
                });
            }
            char_offset += chunk.chars().count();
        }

        issues
    }
}

fn trim_bangla_punctuation(s: &str) -> &str {
    s.trim_matches(|c: char| matches!(c, '।' | '॥' | '৳'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spell_checker_validates_known_words_and_flags_typos() {
        let dict = SuggestionEngine::bundled().expect("bundled dict");
        let checker = SpellChecker::new(&dict);

        assert!(checker.is_correct("আমি"));
        assert!(checker.is_correct("বাংলা।"));
        assert!(checker.is_correct("২০২৬"));
        assert!(!checker.is_correct("আমাার"));

        let issues = checker.check_text("আমি আমাার বাংলা ভালোবাসা।", 3);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].word, "আমাার");
        assert!(issues[0].suggestions.iter().any(|s| s == "আমার"));
    }
}
