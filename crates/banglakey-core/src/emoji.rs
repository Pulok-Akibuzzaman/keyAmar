//! Built-in offline Bangla symbol & emoji catalog (zero external assets).

/// Category of symbol or emoji in the keyboard panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolCategory {
    BanglaPunctuation,
    BanglaDigits,
    Smileys,
    Gestures,
    Nature,
}

/// Single selectable symbol/emoji entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SymbolEntry {
    pub glyph: &'static str,
    pub label: &'static str,
    pub category: SymbolCategory,
}

/// Offline catalog of Bangla punctuation, digits, and common emojis.
pub const BUILTIN_SYMBOLS: &[SymbolEntry] = &[
    SymbolEntry { glyph: "।", label: "Dari", category: SymbolCategory::BanglaPunctuation },
    SymbolEntry { glyph: "॥", label: "Double Dari", category: SymbolCategory::BanglaPunctuation },
    SymbolEntry { glyph: "৳", label: "Taka", category: SymbolCategory::BanglaPunctuation },
    SymbolEntry { glyph: "ং", label: "Anusvara", category: SymbolCategory::BanglaPunctuation },
    SymbolEntry { glyph: "ঃ", label: "Visarga", category: SymbolCategory::BanglaPunctuation },
    SymbolEntry { glyph: "ঁ", label: "Candrabindu", category: SymbolCategory::BanglaPunctuation },
    SymbolEntry { glyph: "ৎ", label: "Khanda Ta", category: SymbolCategory::BanglaPunctuation },
    SymbolEntry { glyph: "০", label: "Zero", category: SymbolCategory::BanglaDigits },
    SymbolEntry { glyph: "১", label: "One", category: SymbolCategory::BanglaDigits },
    SymbolEntry { glyph: "২", label: "Two", category: SymbolCategory::BanglaDigits },
    SymbolEntry { glyph: "৩", label: "Three", category: SymbolCategory::BanglaDigits },
    SymbolEntry { glyph: "৪", label: "Four", category: SymbolCategory::BanglaDigits },
    SymbolEntry { glyph: "৫", label: "Five", category: SymbolCategory::BanglaDigits },
    SymbolEntry { glyph: "৬", label: "Six", category: SymbolCategory::BanglaDigits },
    SymbolEntry { glyph: "৭", label: "Seven", category: SymbolCategory::BanglaDigits },
    SymbolEntry { glyph: "৮", label: "Eight", category: SymbolCategory::BanglaDigits },
    SymbolEntry { glyph: "৯", label: "Nine", category: SymbolCategory::BanglaDigits },
    SymbolEntry { glyph: "😊", label: "Smiling", category: SymbolCategory::Smileys },
    SymbolEntry { glyph: "😂", label: "Joy", category: SymbolCategory::Smileys },
    SymbolEntry { glyph: "❤️", label: "Heart", category: SymbolCategory::Smileys },
    SymbolEntry { glyph: "🇧🇩", label: "Bangladesh Flag", category: SymbolCategory::Nature },
    SymbolEntry { glyph: "🙏", label: "Folded Hands", category: SymbolCategory::Gestures },
    SymbolEntry { glyph: "👍", label: "Thumbs Up", category: SymbolCategory::Gestures },
    SymbolEntry { glyph: "🌿", label: "Herb", category: SymbolCategory::Nature },
    SymbolEntry { glyph: "🌸", label: "Blossom", category: SymbolCategory::Nature },
];

/// Returns all offline symbols belonging to `category`.
#[must_use]
pub fn symbols_for_category(category: SymbolCategory) -> Vec<&'static SymbolEntry> {
    BUILTIN_SYMBOLS
        .iter()
        .filter(|entry| entry.category == category)
        .collect()
}
