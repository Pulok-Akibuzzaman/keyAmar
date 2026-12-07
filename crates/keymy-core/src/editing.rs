//! Grapheme-cluster and Bangla conjunct-aware smart editing primitives.
//!
//! - [`CompositionBuffer`]: during active composition, peels off individual
//!   Unicode scalar values (kar, hasanta, nukta, ZWJ, base consonant) so users
//!   can repair conjuncts like `ক্ষ্ম` → `ক্ষ্` → `ক্ষ` → `ক্` → `ক`.
//! - Committed-text helpers implement UAX #29 Extended Grapheme Cluster
//!   boundaries (including Bengali `InCB=Conjunct` sequences and emoji ZWJ) so
//!   backspacing committed text removes one full visual cluster cleanly.

use crate::unicode::{UnicodeUtils, HASANTA, NUKTA, ZWNJ, ZWJ};

/// Active composition buffer supporting scalar-by-scalar conjunct decomposition.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompositionBuffer {
    text: String,
}

impl CompositionBuffer {
    /// Creates an empty composition buffer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a composition buffer initialized with `initial` (NFC-normalized).
    #[must_use]
    pub fn with_text(initial: &str) -> Self {
        Self {
            text: UnicodeUtils::normalize(initial),
        }
    }

    /// Appends a single Unicode scalar to the composition buffer.
    pub fn push_char(&mut self, ch: char) {
        self.text.push(ch);
    }

    /// Appends a string slice to the composition buffer.
    pub fn push_str(&mut self, s: &str) {
        self.text.push_str(s);
    }

    /// Replaces the entire active composition text.
    pub fn set_text(&mut self, s: &str) {
        self.text.clear();
        self.text.push_str(s);
    }

    /// Returns the active composition slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Returns `true` when the composition buffer is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Clears the composition buffer.
    pub fn clear(&mut self) {
        self.text.clear();
    }

    /// Smart Backspace during active composition: peels off the trailing Unicode
    /// scalar value (`kar`, `hasanta`, `nukta`, `ZWJ`, or consonant) inside a conjunct
    /// (e.g., `ক্ষ্ম` → `ক্ষ্` → `ক্ষ` → `ক্` → `ক`).
    pub fn backspace_scalar(&mut self) -> Option<char> {
        self.text.pop()
    }
}

/// Peels off one trailing Unicode scalar value from `input`, decomposing Bangla
/// conjuncts (`ক্ষ্ম`, `ক্ষ`, `জ্ঞ`, `র‍্য`, `শ্র`, `হ্ম`) step by step.
#[must_use]
pub fn decompose_conjunct_step(input: &str) -> String {
    let mut buf = CompositionBuffer {
        text: input.to_string(),
    };
    let _ = buf.backspace_scalar();
    buf.text
}

/// Coarse UAX #29 + Indic Conjunct Break (`InCB`) classification for grapheme boundaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GraphemeClass {
    Cr,
    Lf,
    Control,
    Extend,
    SpacingMark,
    Zwj,
    RegionalIndicator,
    ExtendedPictographic,
    BanglaConsonant,
    BanglaLinker,
    L,
    V,
    T,
    Lv,
    Lvt,
    Other,
}

fn is_extended_pictographic(ch: char) -> bool {
    let cp = ch as u32;
    matches!(
        cp,
        0x231A..=0x231B
            | 0x23E9..=0x23F3
            | 0x23F8..=0x23FA
            | 0x25AA..=0x25AB
            | 0x25B6
            | 0x25C0
            | 0x25FB..=0x25FE
            | 0x2600..=0x27BF
            | 0x2934..=0x2935
            | 0x2B05..=0x2B07
            | 0x2B1B..=0x2B1C
            | 0x2B50
            | 0x2B55
            | 0x3030
            | 0x303D
            | 0x3297
            | 0x3299
            | 0x1F004
            | 0x1F0CF
            | 0x1F170..=0x1F18E
            | 0x1F191..=0x1F19A
            | 0x1F201..=0x1F251
            | 0x1F300..=0x1FAFF
    )
}

fn classify_char(ch: char) -> GraphemeClass {
    let cp = ch as u32;
    if ch == '\r' {
        return GraphemeClass::Cr;
    }
    if ch == '\n' {
        return GraphemeClass::Lf;
    }
    if ch == ZWJ {
        return GraphemeClass::Zwj;
    }
    if ch == HASANTA {
        return GraphemeClass::BanglaLinker;
    }
    if ch == NUKTA || ch == ZWNJ || ch == '\u{0981}' || ch == '\u{09FE}' || ch == '\u{FE0F}' || ch == '\u{FE0E}' {
        return GraphemeClass::Extend;
    }
    // Bengali pre/post-base kars and anusvara/visarga.
    if UnicodeUtils::is_kar(ch) || matches!(ch, 'ং' | 'ঃ' | 'ঁ') {
        return GraphemeClass::SpacingMark;
    }
    if UnicodeUtils::is_consonant(ch) && ch != 'ৎ' {
        return GraphemeClass::BanglaConsonant;
    }
    if matches!(cp, 0x1F1E6..=0x1F1FF) {
        return GraphemeClass::RegionalIndicator;
    }
    if matches!(
        cp,
        0x0000..=0x0009 | 0x000B..=0x000C | 0x000E..=0x001F | 0x007F..=0x009F | 0x2028..=0x2029
    ) {
        return GraphemeClass::Control;
    }
    // Common Unicode combining diacritical marks (Mn) & variation selectors.
    if matches!(
        cp,
        0x0300..=0x036F
            | 0x0483..=0x0489
            | 0x0591..=0x05BD
            | 0x05BF
            | 0x05C1..=0x05C2
            | 0x05C4..=0x05C5
            | 0x05C7
            | 0x064B..=0x065F
            | 0x0670
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
            | 0x1F3FB..=0x1F3FF
    ) {
        return GraphemeClass::Extend;
    }
    // Hangul Jamo ranges.
    if matches!(cp, 0x1100..=0x115F | 0xA960..=0xA97C) {
        return GraphemeClass::L;
    }
    if matches!(cp, 0x1160..=0x11A7 | 0xD7B0..=0xD7C6) {
        return GraphemeClass::V;
    }
    if matches!(cp, 0x11A8..=0x11FF | 0xD7CB..=0xD7FB) {
        return GraphemeClass::T;
    }
    if matches!(cp, 0xAC00..=0xD7A3) {
        return if (cp - 0xAC00) % 28 == 0 {
            GraphemeClass::Lv
        } else {
            GraphemeClass::Lvt
        };
    }
    if is_extended_pictographic(ch) {
        return GraphemeClass::ExtendedPictographic;
    }
    GraphemeClass::Other
}

/// Splits `input` into UAX #29 extended grapheme clusters (including Bengali
/// `InCB=Conjunct` clusters such as `ক্ষ`, `ক্ষ্ম`, `জ্ঞ`, `র‍্য`, `শ্র`, `হ্ম`).
#[must_use]
pub fn grapheme_clusters(input: &str) -> Vec<&str> {
    if input.is_empty() {
        return Vec::new();
    }

    let chars: Vec<(usize, char, GraphemeClass)> = input
        .char_indices()
        .map(|(idx, ch)| (idx, ch, classify_char(ch)))
        .collect();

    let mut clusters = Vec::new();
    let mut start = 0usize;
    let mut ri_run = usize::from(chars[0].2 == GraphemeClass::RegionalIndicator);
    let mut incb_has_consonant = chars[0].2 == GraphemeClass::BanglaConsonant;
    let mut incb_has_linker = false;
    let mut ep_active = chars[0].2 == GraphemeClass::ExtendedPictographic;
    let mut ep_zwj_pending = false;

    for i in 1..chars.len() {
        let (_, _, prev) = chars[i - 1];
        let (byte_idx, _, curr) = chars[i];

        let join = match (prev, curr) {
            // GB3: CR x LF
            (GraphemeClass::Cr, GraphemeClass::Lf) => true,
            // GB4 / GB5: Control / CR / LF boundaries
            (GraphemeClass::Cr | GraphemeClass::Lf | GraphemeClass::Control, _)
            | (_, GraphemeClass::Cr | GraphemeClass::Lf | GraphemeClass::Control) => false,
            // GB6-GB8: Hangul syllable sequences
            (GraphemeClass::L, GraphemeClass::L | GraphemeClass::V | GraphemeClass::Lv | GraphemeClass::Lvt) => true,
            (GraphemeClass::Lv | GraphemeClass::V, GraphemeClass::V | GraphemeClass::T) => true,
            (GraphemeClass::Lvt | GraphemeClass::T, GraphemeClass::T) => true,
            // GB9 / GB9a: Extend, ZWJ, SpacingMark, BanglaLinker
            (_, GraphemeClass::Extend | GraphemeClass::Zwj | GraphemeClass::SpacingMark | GraphemeClass::BanglaLinker) => true,
            // GB9c: Bengali Indic Conjunct Break (Consonant [Extend|ZWJ]* Linker [Extend|ZWJ]* Consonant)
            (_, GraphemeClass::BanglaConsonant) if incb_has_consonant && incb_has_linker => true,
            // GB11: Emoji ZWJ sequences
            (GraphemeClass::Zwj, GraphemeClass::ExtendedPictographic) if ep_active && ep_zwj_pending => true,
            // GB12 / GB13: Regional Indicator pairs
            (GraphemeClass::RegionalIndicator, GraphemeClass::RegionalIndicator) if ri_run % 2 == 1 => true,
            _ => false,
        };

        if !join {
            clusters.push(&input[start..byte_idx]);
            start = byte_idx;
            ri_run = usize::from(curr == GraphemeClass::RegionalIndicator);
            incb_has_consonant = curr == GraphemeClass::BanglaConsonant;
            incb_has_linker = false;
            ep_active = curr == GraphemeClass::ExtendedPictographic;
            ep_zwj_pending = false;
        } else {
            if curr == GraphemeClass::RegionalIndicator {
                ri_run += 1;
            }
            if curr == GraphemeClass::BanglaConsonant {
                incb_has_consonant = true;
                incb_has_linker = false;
            } else if curr == GraphemeClass::BanglaLinker && incb_has_consonant {
                incb_has_linker = true;
            } else if !matches!(curr, GraphemeClass::Extend | GraphemeClass::Zwj) {
                incb_has_consonant = false;
                incb_has_linker = false;
            }
            if curr == GraphemeClass::Zwj && ep_active {
                ep_zwj_pending = true;
            } else if curr == GraphemeClass::ExtendedPictographic {
                ep_active = true;
                ep_zwj_pending = false;
            } else if curr != GraphemeClass::Extend {
                ep_active = false;
                ep_zwj_pending = false;
            }
        }
    }

    clusters.push(&input[start..]);
    clusters
}

/// Returns the final extended grapheme cluster in `input`, if non-empty.
#[must_use]
pub fn last_grapheme_cluster(input: &str) -> Option<&str> {
    grapheme_clusters(input).into_iter().last()
}

/// Returns `(remaining_prefix, removed_cluster)` after removing the final grapheme cluster.
#[must_use]
pub fn pop_grapheme_cluster(input: &str) -> (String, Option<String>) {
    let Some(last) = last_grapheme_cluster(input) else {
        return (String::new(), None);
    };
    let prefix_len = input.len() - last.len();
    (input[..prefix_len].to_string(), Some(last.to_string()))
}

/// Returns the UTF-8 byte length of the trailing grapheme cluster in `input`.
#[must_use]
pub fn trailing_grapheme_byte_len(input: &str) -> usize {
    last_grapheme_cluster(input).map_or(0, str::len)
}

/// Returns the UTF-16 code-unit length of the trailing grapheme cluster in `input`
/// (used by Android `deleteSurroundingText`, Windows TSF, and Apple `NSRange`).
#[must_use]
pub fn trailing_grapheme_utf16_len(input: &str) -> usize {
    last_grapheme_cluster(input).map_or(0, |g| g.encode_utf16().count())
}

/// Counts user-perceived extended grapheme clusters in `input`.
#[must_use]
pub fn grapheme_count(input: &str) -> usize {
    grapheme_clusters(input).len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composition_buffer_decomposes_conjuncts_scalar_by_scalar() {
        // ক্ষ্ম = ক + ্ + ষ + ্ + ম
        let mut buf = CompositionBuffer::with_text("ক্ষ্ম");
        assert_eq!(buf.as_str(), "ক্ষ্ম");
        assert_eq!(buf.backspace_scalar(), Some('ম'));
        assert_eq!(buf.as_str(), "ক্ষ্");
        assert_eq!(buf.backspace_scalar(), Some('্'));
        assert_eq!(buf.as_str(), "ক্ষ");
        assert_eq!(buf.backspace_scalar(), Some('ষ'));
        assert_eq!(buf.as_str(), "ক্");
        assert_eq!(buf.backspace_scalar(), Some('্'));
        assert_eq!(buf.as_str(), "ক");
        assert_eq!(buf.backspace_scalar(), Some('ক'));
        assert!(buf.is_empty());

        // জ্ঞ, র‍্য, শ্র, হ্ম step-by-step decomposition
        assert_eq!(decompose_conjunct_step("জ্ঞ"), "জ্");
        assert_eq!(decompose_conjunct_step("জ্"), "জ");
        assert_eq!(decompose_conjunct_step("র\u{200D}্য"), "র\u{200D}্");
        assert_eq!(decompose_conjunct_step("র\u{200D}্"), "র\u{200D}");
        assert_eq!(decompose_conjunct_step("শ্র"), "শ্");
        assert_eq!(decompose_conjunct_step("হ্ম"), "হ্");
    }

    #[test]
    fn committed_text_deletes_full_grapheme_clusters() {
        let clusters = grapheme_clusters("বাংলাক্ষ্মী");
        assert_eq!(clusters, vec!["বাং", "লা", "ক্ষ্মী"]);
        assert_eq!(grapheme_count("ক্ষ্মী"), 1);

        let (rest, popped) = pop_grapheme_cluster("আমার ক্ষ্মী");
        assert_eq!(popped.as_deref(), Some("ক্ষ্মী"));
        assert_eq!(rest, "আমার ");

        // Emoji ZWJ sequence stays a single grapheme cluster
        let family = "👩\u{200D}👩\u{200D}👧";
        assert_eq!(grapheme_clusters(family), vec![family]);
        assert_eq!(trailing_grapheme_utf16_len(family), family.encode_utf16().count());
    }
}
