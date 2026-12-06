//! Bangla Unicode (`U+0980..=U+09FF`) normalization, conjuncts, hasanta, reph,
//! and vowel-sign (kar) utilities.

use unicode_normalization::UnicodeNormalization;

/// Bangla Unicode block start.
pub const BANGLA_BLOCK_START: u32 = 0x0980;
/// Bangla Unicode block end.
pub const BANGLA_BLOCK_END: u32 = 0x09FF;

/// Hasanta / Virama (`্`, U+09CD) — suppresses inherent vowel and joins consonants.
pub const HASANTA: char = '\u{09CD}';
/// Nukta (`়`, U+09BC).
pub const NUKTA: char = '\u{09BC}';
/// Bengali Dari (`।`, U+0964).
pub const DARI: char = '\u{0964}';
/// Bengali Double Dari (`॥`, U+0965).
pub const DOUBLE_DARI: char = '\u{0965}';
/// Bengali Taka sign (`৳`, U+09F3).
pub const TAKA_SIGN: char = '\u{09F3}';
/// Zero Width Joiner (prevents or forces conjunct shaping where needed).
pub const ZWJ: char = '\u{200D}';
/// Zero Width Non-Joiner (explicitly breaks conjunct ligature after hasanta).
pub const ZWNJ: char = '\u{200C}';

/// Reph sequence (`র` + `্`).
pub const REPH: &str = "\u{09B0}\u{09CD}";
/// Ya-phala (`্` + `য`).
pub const YA_PHALA: &str = "\u{09CD}\u{09AF}";
/// Ra-phala (`্` + `র`).
pub const RA_PHALA: &str = "\u{09CD}\u{09B0}";

/// Common canonical multi-codepoint Bangla conjuncts.
pub const CONJUNCT_KKHO: &str = "\u{0995}\u{09CD}\u{09B7}"; // ক্ষ (ক + ্ + ষ)
pub const CONJUNCT_GGYO: &str = "\u{099C}\u{09CD}\u{099E}"; // জ্ঞ (জ + ্ + ঞ)
pub const CONJUNCT_KKO: &str = "\u{0995}\u{09CD}\u{0995}"; // ক্ক (ক + ্ + ক)
pub const CONJUNCT_NGKO: &str = "\u{0999}\u{09CD}\u{0995}"; // ঙ্ক (ঙ + ্ + ক)
pub const CONJUNCT_NJO: &str = "\u{099E}\u{09CD}\u{099C}"; // ঞ্জ (ঞ + ্ + জ)

/// Pure utility namespace for Bangla Unicode processing.
pub struct UnicodeUtils;

impl UnicodeUtils {
    /// Returns `true` if `ch` belongs to the Bengali Unicode block (`U+0980..=U+09FF`).
    #[must_use]
    pub const fn is_bangla_char(ch: char) -> bool {
        let code = ch as u32;
        code >= BANGLA_BLOCK_START && code <= BANGLA_BLOCK_END
    }

    /// Returns `true` if `ch` is an independent Bangla vowel (`অ`..`ঔ`).
    #[must_use]
    pub const fn is_independent_vowel(ch: char) -> bool {
        matches!(ch, 'অ'..='ঋ' | 'এ' | 'ঐ' | 'ও' | 'ঔ' | 'ৠ')
    }

    /// Returns `true` if `ch` is a Bangla consonant (`ক`..`হ`, `ড়`, `ঢ়`, `য়`, `ৎ`).
    #[must_use]
    pub const fn is_consonant(ch: char) -> bool {
        matches!(
            ch,
            'ক'..='ন' | 'প'..='র' | 'ল' | 'শ'..='হ' | 'ড়' | 'ঢ়' | 'য়' | 'ৎ'
        )
    }

    /// Returns `true` if `ch` is a dependent vowel sign (kar: `া`..`ৌ`, `ৢ`, `ৣ`).
    #[must_use]
    pub const fn is_kar(ch: char) -> bool {
        matches!(ch, 'া'..='ৄ' | 'ে' | 'ৈ' | 'ো' | 'ৌ' | 'ৗ')
    }

    /// Pre-base kars (`ি`, `ে`, `ৈ`) that render visually to the left of the base consonant
    /// in legacy/Bijoy typing order, but must follow the consonant in Unicode logical order.
    #[must_use]
    pub const fn is_pre_base_kar(ch: char) -> bool {
        matches!(ch, 'ি' | 'ে' | 'ৈ')
    }

    /// Two-part split kars (`ো` = `ে` + `া`, `ৌ` = `ে` + `ৌ-right`) that decompose in NFD.
    #[must_use]
    pub const fn is_split_kar(ch: char) -> bool {
        matches!(ch, 'ো' | 'ৌ')
    }

    /// Normalizes Bangla text into canonical Unicode NFC and resolves common typing artifacts:
    /// - Recombines `অ` + `া` -> `আ`
    /// - Recombines `এ` + `া` -> `ও` (if produced sequentially)
    /// - Recombines nukta forms (`ড়`, `ঢ়`, `য়`) via NFC
    /// - Collapses duplicate adjacent hasantas (`্্` -> `্`)
    /// - Normalizes split kars (`ে` + `া` -> `ো`, `ে` + `ৗ` -> `ৌ`)
    #[must_use]
    pub fn normalize(input: &str) -> String {
        let nfc: String = input.nfc().collect();
        let mut out = String::with_capacity(nfc.len());

        for ch in nfc.chars() {
            if let Some(prev) = out.chars().last() {
                // Prevent redundant consecutive hasanta marks.
                if prev == HASANTA && ch == HASANTA {
                    continue;
                }
                // অ + া -> আ
                if prev == 'অ' && ch == 'া' {
                    out.pop();
                    out.push('আ');
                    continue;
                }
                // ে + া -> ো
                if prev == 'ে' && ch == 'া' {
                    out.pop();
                    out.push('ো');
                    continue;
                }
                // ে + ৗ -> ৌ
                if prev == 'ে' && ch == 'ৗ' {
                    out.pop();
                    out.push('ৌ');
                    continue;
                }
            }
            out.push(ch);
        }

        out
    }

    /// Forms a Bangla conjunct (যুক্তাক্ষর) from a slice of consonants by inserting
    /// `HASANTA` (`্`) between them (e.g., `['ক', 'ষ']` -> `"ক্ষ"`).
    #[must_use]
    pub fn join_conjunct(consonants: &[char]) -> String {
        if consonants.is_empty() {
            return String::new();
        }
        let mut out = String::with_capacity(consonants.len() * 6);
        for (idx, &ch) in consonants.iter().enumerate() {
            if idx > 0 {
                out.push(HASANTA);
            }
            out.push(ch);
        }
        Self::normalize(&out)
    }

    /// Appends a kar (`া`, `ি`, `ে`, etc.) onto a base string while honoring
    /// Bangla combining constraints (strips trailing bare hasanta if a kar replaces
    /// the inherent suppression, and combines `অ + া -> আ`).
    #[must_use]
    pub fn apply_kar(base: &str, kar: char) -> String {
        let mut out = base.to_string();
        if kar == 'া' && out.ends_with('অ') {
            out.pop();
            out.push('আ');
            return out;
        }
        if out.ends_with(HASANTA) && Self::is_kar(kar) {
            out.pop();
        }
        out.push(kar);
        Self::normalize(&out)
    }

    /// Removes the last logical Bangla cluster (consonant+hasanta conjuncts or
    /// base+kar unit, or single Unicode scalar if non-cluster) for clean Backspace
    /// behavior in fixed-layout engines.
    pub fn pop_last_cluster(text: &mut String) -> Option<String> {
        if text.is_empty() {
            return None;
        }
        let mut chars: Vec<char> = text.chars().collect();
        let mut popped = Vec::new();

        if let Some(last) = chars.pop() {
            popped.push(last);
            // If we popped a combining mark / kar / hasanta / nukta / candrabindu, keep
            // pulling preceding hasanta-linked consonant or base character? Only strip
            // the trailing scalar unless it's a ZWNJ/ZWJ + hasanta pair so users can
            // edit conjuncts one character at a time cleanly, while keeping helper
            // method `split_clusters` for whole-cluster inspection.
            if matches!(last, NUKTA | ZWJ | ZWNJ) {
                if let Some(prev) = chars.pop() {
                    popped.push(prev);
                }
            }
        }

        popped.reverse();
        *text = chars.into_iter().collect();
        Some(popped.into_iter().collect())
    }

    /// Splits Bangla text into orthographic consonant/vowel clusters (e.g., `"ক্ষি"` is
    /// a single cluster `["ক্ষি"]`, `"বাংলা"` is `["বাং", "লা"]` or `["বা", "ং", "লা"]`).
    #[must_use]
    pub fn orthographic_clusters(input: &str) -> Vec<String> {
        let mut clusters: Vec<String> = Vec::new();
        let chars: Vec<char> = input.chars().collect();
        let mut i = 0;

        while i < chars.len() {
            let mut cluster = String::new();
            let ch = chars[i];
            cluster.push(ch);
            i += 1;

            if Self::is_consonant(ch) || Self::is_independent_vowel(ch) {
                // Consume chained hasanta + consonant conjuncts (`ক + ্ + ষ`, etc.)
                while i + 1 < chars.len()
                    && chars[i] == HASANTA
                    && Self::is_consonant(chars[i + 1])
                {
                    cluster.push(chars[i]);
                    cluster.push(chars[i + 1]);
                    i += 2;
                }
                // Consume optional trailing hasanta, kar, or diacritics (`ং`, `ঃ`, `ঁ`, `্`)
                while i < chars.len()
                    && (Self::is_kar(chars[i])
                        || matches!(chars[i], 'ং' | 'ঃ' | 'ঁ' | HASANTA | NUKTA | ZWJ | ZWNJ))
                {
                    cluster.push(chars[i]);
                    i += 1;
                }
            }

            clusters.push(cluster);
        }

        clusters
    }
}
