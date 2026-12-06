//! Offline autocorrect, emoticon preservation, and common loanword engine.
//!
//! Inspired by `ibus-avro`'s `autocorrect.js`, implemented cleanly in safe Rust
//! with runtime custom rule support and zero network calls.

use crate::unicode::UnicodeUtils;
use hashbrown::HashMap;

/// Result of matching an input token against [`AutocorrectEngine`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutocorrectMatch {
    /// Replacement text (already normalized to Bangla Unicode when non-exact).
    pub text: String,
    /// `true` when the trigger matched an exact/verbatim token (e.g., `:)`, `<3`)
    /// so surrounding punctuation padding should not be altered.
    pub exact: bool,
}

/// Built-in exact/emoticon tokens preserved verbatim without phonetic conversion.
const EXACT_EMOTICONS: &[&str] = &[
    ":)", ":-)", ":))", ":(", ":-(", ":((", ":D", ":-D", ";)", ";-)", ":P", ":-P", ":p", ":-p",
    ":O", ":-O", ":*", ":-*", ":|", ":/", ":-/", ":'(", "<3", "</3", ">_<", "^_^", "o_O", "O_o",
    "-_-", "xD", "XD", "1st", "2nd", "3rd",
];

/// Built-in `(trigger, replacement)` pairs for common English tech terms, places,
/// and frequent Banglish spellings (`trigger` matched case-insensitively on middle token).
const DEFAULT_REPLACEMENTS: &[(&str, &str)] = &[
    ("bangladesh", "বাংলাদেশ"),
    ("dhaka", "ঢাকা"),
    ("chittagong", "চট্টগ্রাম"),
    ("chattogram", "চট্টগ্রাম"),
    ("rajshahi", "রাজশাহী"),
    ("sylhet", "সিলেট"),
    ("khulna", "খুলনা"),
    ("barishal", "বরিশাল"),
    ("rangpur", "রংপুর"),
    ("mymensingh", "ময়মনসিংহ"),
    ("facebook", "ফেসবুক"),
    ("youtube", "ইউটিউব"),
    ("google", "গুগল"),
    ("internet", "ইন্টারনেট"),
    ("computer", "কম্পিউটার"),
    ("mobile", "মোবাইল"),
    ("laptop", "ল্যাপটপ"),
    ("software", "সফটওয়্যার"),
    ("hardware", "হার্ডওয়্যার"),
    ("keyboard", "কীবোর্ড"),
    ("windows", "উইন্ডোজ"),
    ("linux", "লিনাক্স"),
    ("ubuntu", "উবুন্টু"),
    ("android", "অ্যান্ড্রয়েড"),
    ("wifi", "ওয়াইফাই"),
    ("email", "ইমেইল"),
    ("website", "ওয়েবসাইট"),
    ("download", "ডাউনলোড"),
    ("upload", "আপলোড"),
    ("password", "পাসওয়ার্ড"),
    ("message", "মেসেজ"),
    ("video", "ভিডিও"),
    ("photo", "ফটো"),
    ("phone", "ফোন"),
    ("university", "ইউনিভার্সিটি"),
    ("college", "কলেজ"),
    ("school", "স্কুল"),
    ("hospital", "হাসপাতাল"),
    ("office", "অফিস"),
    ("bank", "ব্যাংক"),
    ("bkash", "বিকাশ"),
    ("nagad", "নগদ"),
    ("taka", "টাকা"),
    ("avro", "অভ্র"),
    ("bijoy", "বিজয়"),
    ("probhat", "প্রভাত"),
    ("ekushey", "একুশে"),
    ("shaheed", "শহীদ"),
    ("swadhinota", "স্বাধীনতা"),
    ("bhalobasha", "ভালোবাসা"),
    ("valobasha", "ভালোবাসা"),
    ("dhonnobad", "ধন্যবাদ"),
    ("nomoshkar", "নমস্কার"),
    ("assalamu", "আসসালামু"),
    ("alaikum", "আলাইকুম"),
    ("shonar", "সোনার"),
    ("shundor", "সুন্দর"),
    ("biddaloy", "বিদ্যালয়"),
    ("bishwabiddaloy", "বিশ্ববিদ্যালয়"),
    ("shomoy", "সময়"),
    ("jibon", "জীবন"),
    ("prithibi", "পৃথিবী"),
];

#[derive(Debug, Clone)]
struct RuleEntry {
    replacement: String,
    exact: bool,
}

/// Offline autocorrect and emoticon-preservation engine.
#[derive(Debug, Clone)]
pub struct AutocorrectEngine {
    rules: HashMap<String, RuleEntry>,
}

impl Default for AutocorrectEngine {
    fn default() -> Self {
        Self::bundled()
    }
}

impl AutocorrectEngine {
    /// Builds an [`AutocorrectEngine`] preloaded with default emoticon and Banglish rules.
    #[must_use]
    pub fn bundled() -> Self {
        let mut engine = Self {
            rules: HashMap::with_capacity(EXACT_EMOTICONS.len() + DEFAULT_REPLACEMENTS.len()),
        };

        for &smiley in EXACT_EMOTICONS {
            engine.rules.insert(
                smiley.to_string(),
                RuleEntry {
                    replacement: smiley.to_string(),
                    exact: true,
                },
            );
        }

        for &(trigger, target) in DEFAULT_REPLACEMENTS {
            engine.rules.insert(
                trigger.to_string(),
                RuleEntry {
                    replacement: UnicodeUtils::normalize(target),
                    exact: false,
                },
            );
        }

        engine
    }

    /// Registers or overrides a custom autocorrect entry in memory.
    pub fn add_rule(&mut self, trigger: &str, replacement: &str, exact: bool) {
        if trigger.is_empty() {
            return;
        }
        let key = if exact {
            trigger.to_string()
        } else {
            trigger.to_ascii_lowercase()
        };
        let value = if exact {
            replacement.to_string()
        } else {
            UnicodeUtils::normalize(replacement)
        };
        self.rules.insert(
            key,
            RuleEntry {
                replacement: value,
                exact,
            },
        );
    }

    /// Removes a trigger from the autocorrect table; returns `true` if it existed.
    pub fn remove_rule(&mut self, trigger: &str) -> bool {
        self.rules.remove(trigger).is_some()
            || self.rules.remove(&trigger.to_ascii_lowercase()).is_some()
    }

    /// Looks up `raw_token` (exact match first) and `middle_token` (case-insensitive).
    #[must_use]
    pub fn lookup(&self, raw_token: &str, middle_token: &str) -> Option<AutocorrectMatch> {
        if let Some(entry) = self.rules.get(raw_token) {
            return Some(AutocorrectMatch {
                text: entry.replacement.clone(),
                exact: entry.exact,
            });
        }
        if middle_token.is_empty() {
            return None;
        }
        if let Some(entry) = self.rules.get(middle_token) {
            return Some(AutocorrectMatch {
                text: entry.replacement.clone(),
                exact: entry.exact,
            });
        }
        let lower = middle_token.to_ascii_lowercase();
        self.rules
            .get(&lower)
            .filter(|entry| !entry.exact)
            .map(|entry| AutocorrectMatch {
                text: entry.replacement.clone(),
                exact: false,
            })
    }

    /// Number of rules loaded in this engine.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rules.len()
    }

    /// Returns `true` if no rules are loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_emoticons_preserved_verbatim() {
        let engine = AutocorrectEngine::bundled();
        let smiley = engine.lookup(":)", ":)").expect("smiley match");
        assert_eq!(smiley.text, ":)");
        assert!(smiley.exact);

        let heart = engine.lookup("<3", "<3").expect("heart match");
        assert_eq!(heart.text, "<3");
        assert!(heart.exact);
    }

    #[test]
    fn common_banglish_and_loanwords_match_case_insensitively() {
        let engine = AutocorrectEngine::bundled();
        let bd = engine.lookup("Bangladesh", "Bangladesh").expect("bangladesh");
        assert_eq!(bd.text, "বাংলাদেশ");
        assert!(!bd.exact);

        let fb = engine.lookup("facebook", "facebook").expect("facebook");
        assert_eq!(fb.text, "ফেসবুক");
    }

    #[test]
    fn custom_rules_add_and_remove() {
        let mut engine = AutocorrectEngine::bundled();
        engine.add_rule("keymy", "কীমাই", false);
        assert_eq!(
            engine.lookup("KeyMy", "KeyMy").map(|m| m.text),
            Some("কীমাই".to_string())
        );
        assert!(engine.remove_rule("keymy"));
        assert!(engine.lookup("keymy", "keymy").is_none());
    }
}
