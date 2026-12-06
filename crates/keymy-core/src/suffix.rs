//! Bangla morphological suffix engine.
//!
//! Inspired by `ibus-avro`'s `suffixdict.js` and `suggestionbuilder.js`,
//! enabling root dictionary words to inflect dynamically (`desh` + `er` -> `দেশের`,
//! `rong` + `er` -> `রঙের`, `boi` + `er` -> `বইয়ের`, `bhobishyot` + `er` -> `ভবিষ্যতের`).

use crate::unicode::UnicodeUtils;

/// Roman suffix -> Bangla suffix mapping ordered by descending length for deterministic splits.
const DEFAULT_SUFFIXES: &[(&str, &str)] = &[
    ("porjonto", "পর্যন্ত"),
    ("madhyome", "মাধ্যমে"),
    ("bishoyok", "বিষয়ক"),
    ("shomuho", "সমূহ"),
    ("somuho", "সমূহ"),
    ("onujayi", "অনুযায়ী"),
    ("brindo", "বৃন্দ"),
    ("gulote", "গুলোতে"),
    ("gachha", "গাছা"),
    ("guloo", "গুলোও"),
    ("guloi", "গুলোই"),
    ("gulor", "গুলোর"),
    ("khana", "খানা"),
    ("khani", "খানি"),
    ("jonno", "জন্য"),
    ("jonyo", "জন্য"),
    ("sathe", "সাথে"),
    ("songo", "সঙ্গে"),
    ("theke", "থেকে"),
    ("bhabe", "ভাবে"),
    ("dwara", "দ্বারা"),
    ("dara", "দ্বারা"),
    ("diye", "দিয়ে"),
    ("hote", "হতে"),
    ("gulo", "গুলো"),
    ("gula", "গুলা"),
    ("guli", "গুলি"),
    ("tuku", "টুকু"),
    ("bhab", "ভাব"),
    ("shil", "শীল"),
    ("kari", "কারী"),
    ("tate", "তাতে"),
    ("dera", "দেরা"),
    ("dero", "দেরও"),
    ("deri", "দেরই"),
    ("der", "দের"),
    ("era", "েরা"),
    ("ero", "েরও"),
    ("eri", "েরই"),
    ("teo", "তেও"),
    ("tei", "তেই"),
    ("tey", "তে"),
    ("tao", "টাও"),
    ("tai", "টাই"),
    ("tio", "টিও"),
    ("tii", "টিই"),
    ("rao", "রাও"),
    ("rai", "রাই"),
    ("hin", "হীন"),
    ("moy", "ময়"),
    ("kar", "কার"),
    ("jon", "জন"),
    ("gan", "গণ"),
    ("er", "ের"),
    ("ke", "কে"),
    ("re", "রে"),
    ("te", "তে"),
    ("ra", "রা"),
    ("ta", "টা"),
    ("ti", "টি"),
    ("oy", "য়"),
    ("to", "তো"),
    ("na", "না"),
    ("ba", "বা"),
    ("e", "ে"),
    ("y", "য়"),
    ("o", "ও"),
    ("i", "ই"),
];

/// Splits and attaches Bangla grammatical suffixes onto root words.
#[derive(Debug, Clone, Default)]
pub struct SuffixEngine;

impl SuffixEngine {
    /// Creates a new [`SuffixEngine`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Returns all `(roman_stem, bangla_suffix)` splits for a Roman word (longest suffixes first).
    #[must_use]
    pub fn split_candidates<'a>(&self, roman_word: &'a str) -> Vec<(&'a str, &'static str)> {
        if roman_word.len() < 2 {
            return Vec::new();
        }
        let lower = roman_word.to_ascii_lowercase();
        let mut splits = Vec::new();
        for &(suffix_roman, suffix_bangla) in DEFAULT_SUFFIXES {
            if lower.len() > suffix_roman.len() && lower.ends_with(suffix_roman) {
                let stem_len = roman_word.len() - suffix_roman.len();
                if roman_word.is_char_boundary(stem_len) && stem_len >= 1 {
                    splits.push((&roman_word[..stem_len], suffix_bangla));
                }
            }
        }
        splits
    }

    /// Attaches a Bangla suffix to a Bangla root word following standard orthography rules:
    /// - Trailing vowel/kar + leading kar inserts `য়` (`বই` + `ের` -> `বইয়ের`)
    /// - Trailing `ৎ` + leading kar/vowel converts `ৎ` -> `ত` (`ভবিষ্যৎ` + `ের` -> `ভবিষ্যতের`)
    /// - Trailing `ং` + leading kar/vowel converts `ং` -> `ঙ` (`রং` + `ের` -> `রঙের`)
    #[must_use]
    pub fn attach_suffix(&self, root_bangla: &str, suffix_bangla: &str) -> String {
        if root_bangla.is_empty() {
            return UnicodeUtils::normalize(suffix_bangla);
        }
        if suffix_bangla.is_empty() {
            return UnicodeUtils::normalize(root_bangla);
        }

        let root_last = root_bangla.chars().next_back();
        let suffix_first = suffix_bangla.chars().next();

        let root_ends_vowel_or_kar = root_last
            .is_some_and(|ch| UnicodeUtils::is_independent_vowel(ch) || UnicodeUtils::is_kar(ch));
        let suffix_starts_kar = suffix_first.is_some_and(UnicodeUtils::is_kar);
        let suffix_starts_vowel_or_kar = suffix_first
            .is_some_and(|ch| UnicodeUtils::is_independent_vowel(ch) || UnicodeUtils::is_kar(ch));

        let joined = if root_ends_vowel_or_kar && suffix_starts_kar {
            format!("{root_bangla}\u{09DF}{suffix_bangla}")
        } else if let Some(stem) = root_bangla.strip_suffix('\u{09CE}') {
            if suffix_starts_vowel_or_kar {
                format!("{stem}ত{suffix_bangla}")
            } else {
                format!("{root_bangla}{suffix_bangla}")
            }
        } else if let Some(stem) = root_bangla.strip_suffix('\u{0982}') {
            if suffix_starts_vowel_or_kar {
                format!("{stem}ঙ{suffix_bangla}")
            } else {
                format!("{root_bangla}{suffix_bangla}")
            }
        } else {
            format!("{root_bangla}{suffix_bangla}")
        };

        UnicodeUtils::normalize(&joined)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffix_attachment_handles_bangla_sandhi() {
        let engine = SuffixEngine::new();
        assert_eq!(engine.attach_suffix("দেশ", "ের"), "দেশের");
        assert_eq!(engine.attach_suffix("বই", "ের"), "বইয়ের");
        assert_eq!(engine.attach_suffix("বাংলা", "য়"), "বাংলায়");
        assert_eq!(engine.attach_suffix("ভবিষ্যৎ", "ের"), "ভবিষ্যতের");
        assert_eq!(engine.attach_suffix("রং", "ের"), "রঙের");
        assert_eq!(engine.attach_suffix("এবং", "ও"), "এবঙও");
    }

    #[test]
    fn split_candidates_extracts_stem_and_suffix() {
        let engine = SuffixEngine::new();
        let splits = engine.split_candidates("bangladesher");
        assert!(splits.contains(&("bangladesh", "ের")));
    }
}
