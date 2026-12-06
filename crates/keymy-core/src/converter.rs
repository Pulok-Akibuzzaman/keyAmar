//! Offline Unicode Bangla <-> Bijoy ANSI (SutonnyMJ) text converter.
//!
//! Inspired by Avro Keyboard 5.6.0's `Unicode to Bijoy.exe`, implemented in
//! pure safe Rust for instant zero-allocation-overhead clipboard & document conversion.

use crate::unicode::{UnicodeUtils, HASANTA};

/// Pre-base Bijoy kar markers (`w` = ি, `†`/`‡` = ে, `ˆ`/`‰` = ৈ).
fn is_bijoy_pre_kar(ch: char) -> bool {
    matches!(ch, 'w' | '†' | '‡' | 'ˆ' | '‰')
}

/// Maps standard Unicode conjuncts (longest-first) to SutonnyMJ ANSI sequences.
const CONJUNCT_TO_BIJOY: &[(&str, &str)] = &[
    ("ক্ষ্ম", "²"),
    ("স্ত্র", "¯¿"),
    ("স্ট্র", "÷ª"),
    ("স্ক্র", "¯Œ"),
    ("ষ্ট্র", "óª"),
    ("ন্দ্ব", "›Ø"),
    ("ন্দ্র", "›`ª"),
    ("ন্ত্র", "š¿"),
    ("ন্ত্ব", "š—¡"),
    ("ত্ত্ব", "Ë¡"),
    ("জ্জ্ব", "¾¡"),
    ("চ্ছ্ব", "”Q¡"),
    ("চ্ছ্র", "”Qª"),
    ("হ্ম", "þ"),
    ("হ্ন", "ý"),
    ("ক্ষ", "¶"),
    ("জ্ঞ", "Á"),
    ("ক্ত", "³"),
    ("ক্ট", "±"),
    ("ক্ক", "°"),
    ("ক্র", "µ"),
    ("ক্স", "·"),
    ("ক্ব", "K¡"),
    ("ক্ল", "K¬"),
    ("গ্ধ", "»"),
    ("গ্র", "MÖ"),
    ("গ্ল", "M−"),
    ("ঙ্ক", "¼"),
    ("ঙ্গ", "½"),
    ("চ্চ", "”P"),
    ("চ্ছ", "”Q"),
    ("জ্জ", "¾"),
    ("জ্ব", "R¡"),
    ("জ্র", "Rª"),
    ("ঞ্চ", "Â"),
    ("ঞ্জ", "Ä"),
    ("ট্ট", "Æ"),
    ("ট্র", "Uª"),
    ("ড্ড", "Ç"),
    ("ড্র", "Wª"),
    ("ণ্ট", "È"),
    ("ণ্ঠ", "É"),
    ("ণ্ড", "Ê"),
    ("ত্ত", "Ë"),
    ("ত্থ", "Ì"),
    ("ত্ন", "Zœ"),
    ("ত্ম", "Í"),
    ("ত্ব", "Z¡"),
    ("ত্র", "Î"),
    ("দ্দ", "Ï"),
    ("দ্ধ", "×"),
    ("দ্ব", "Ø"),
    ("দ্ভ", "™¢"),
    ("দ্ম", "Ù"),
    ("দ্র", "`ª"),
    ("ধ্ব", "aŸ"),
    ("ধ্র", "aª"),
    ("ন্ট", "›U"),
    ("ন্ড", "Û"),
    ("ন্ত", "š—"),
    ("ন্থ", "š’"),
    ("ন্দ", "›`"),
    ("ন্ধ", "Ü"),
    ("ন্ন", "bœ"),
    ("ন্ব", "š^"),
    ("ন্ম", "b¥"),
    ("ন্স", "Ý"),
    ("প্ত", "ß"),
    ("প্ন", "cœ"),
    ("প্প", "à"),
    ("প্র", "cÖ"),
    ("প্ল", "c­"),
    ("প্স", "á"),
    ("ফ্র", "d«"),
    ("ফ্ল", "d¬"),
    ("ব্জ", "â"),
    ("ব্দ", "ã"),
    ("ব্ধ", "ä"),
    ("ব্ব", "eŸ"),
    ("ব্র", "eª"),
    ("ব্ল", "e­"),
    ("ভ্র", "å"),
    ("ম্প", "¤c"),
    ("ম্ফ", "ç"),
    ("ম্ব", "¤^"),
    ("ম্ভ", "¤¢"),
    ("ম্ম", "¤§"),
    ("ম্র", "gª"),
    ("ম্ল", "¤¬"),
    ("ল্ক", "é"),
    ("ল্ট", "ë"),
    ("ল্ড", "ì"),
    ("ল্প", "í"),
    ("ল্ল", "j−"),
    ("শ্চ", "ð"),
    ("শ্ছ", "ñ"),
    ("শ্ন", "kœ"),
    ("শ্ব", "k¦"),
    ("শ্ম", "k¥"),
    ("শ্র", "kª"),
    ("শ্ল", "k−"),
    ("ষ্ক", "®‹"),
    ("ষ্ট", "ó"),
    ("ষ্ঠ", "ô"),
    ("ষ্ণ", "ò"),
    ("ষ্প", "®c"),
    ("ষ্ফ", "õ"),
    ("ষ্ম", "®§"),
    ("স্ক", "¯‹"),
    ("স্খ", "ö"),
    ("স্ট", "÷"),
    ("স্ত", "¯—"),
    ("স্থ", "¯’"),
    ("স্ন", "ø"),
    ("স্প", "¯c"),
    ("স্ফ", "ù"),
    ("স্ব", "¯^"),
    ("স্ম", "¯§"),
    ("স্র", "mª"),
    ("স্ল", "¯¬"),
];

/// Maps single Unicode Bangla characters to Bijoy (SutonnyMJ) sequences.
fn char_to_bijoy(ch: char) -> Option<&'static str> {
    Some(match ch {
        '০' => "0",
        '১' => "1",
        '২' => "2",
        '৩' => "3",
        '৪' => "4",
        '৫' => "5",
        '৬' => "6",
        '৭' => "7",
        '৮' => "8",
        '৯' => "9",
        'অ' => "A",
        'আ' => "Av",
        'ই' => "B",
        'ঈ' => "C",
        'উ' => "D",
        'ঊ' => "E",
        'ঋ' => "F",
        'এ' => "G",
        'ঐ' => "H",
        'ও' => "I",
        'ঔ' => "J",
        'ক' => "K",
        'খ' => "L",
        'গ' => "M",
        'ঘ' => "N",
        'ঙ' => "O",
        'চ' => "P",
        'ছ' => "Q",
        'জ' => "R",
        'ঝ' => "S",
        'ঞ' => "T",
        'ট' => "U",
        'ঠ' => "V",
        'ড' => "W",
        'ঢ' => "X",
        'ণ' => "Y",
        'ত' => "Z",
        'থ' => "_",
        'দ' => "`",
        'ধ' => "a",
        'ন' => "b",
        'প' => "c",
        'ফ' => "d",
        'ব' => "e",
        'ভ' => "f",
        'ম' => "g",
        'য' => "h",
        'র' => "i",
        'ল' => "j",
        'শ' => "k",
        'ষ' => "l",
        'স' => "m",
        'হ' => "n",
        '\u{09DC}' => "o",
        '\u{09DD}' => "p",
        '\u{09DF}' => "q",
        'ৎ' => "r",
        'ং' => "s",
        'ঃ' => "t",
        'ঁ' => "u",
        'া' => "v",
        'ী' => "x",
        'ু' => "y",
        'ূ' => "z",
        'ৃ' => "„",
        'ৗ' => "Š",
        '্' => "&",
        '৳' => "$",
        '।' => "|",
        '॥' => "\\",
        '“' => "Ò",
        '”' => "Ó",
        '‘' => "Ô",
        '’' => "Õ",
        _ => return None,
    })
}

/// Converts standard Unicode Bangla text to Bijoy (SutonnyMJ) visual ANSI encoding.
#[must_use]
pub fn unicode_to_bijoy(input: &str) -> String {
    let normalized = UnicodeUtils::normalize(input)
        .replace("ড\u{09BC}", "\u{09DC}")
        .replace("ঢ\u{09BC}", "\u{09DD}")
        .replace("য\u{09BC}", "\u{09DF}");
    let mut out = String::with_capacity(normalized.len());
    let chars: Vec<char> = normalized.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        // Handle leading reph (র্) followed by a consonant/conjunct cluster.
        if i + 2 < chars.len() && chars[i] == 'র' && chars[i + 1] == HASANTA {
            // Collect the base cluster after reph.
            let cluster_start = i + 2;
            let (cluster_bijoy, next_i) = read_consonant_cluster(&chars, cluster_start);
            let mut pre_kar = String::new();
            let mut post_kar = String::new();
            let mut after_i = next_i;

            if after_i < chars.len() {
                if let Some((pre, post)) = split_kar_bijoy(chars[after_i], out.is_empty()) {
                    pre_kar.push_str(pre);
                    post_kar.push_str(post);
                    after_i += 1;
                }
            }
            out.push_str(&pre_kar);
            out.push_str(&cluster_bijoy);
            out.push('©');
            out.push_str(&post_kar);
            i = after_i;
            continue;
        }

        if UnicodeUtils::is_consonant(chars[i]) {
            let (cluster_bijoy, next_i) = read_consonant_cluster(&chars, i);
            let mut pre_kar = String::new();
            let mut post_kar = String::new();
            let mut after_i = next_i;

            if after_i < chars.len() {
                let word_start = out.is_empty()
                    || out
                        .chars()
                        .next_back()
                        .is_some_and(|c| c.is_whitespace() || matches!(c, '|' | '(' | '"' | '\''));
                if let Some((pre, post)) = split_kar_bijoy(chars[after_i], word_start) {
                    pre_kar.push_str(pre);
                    post_kar.push_str(post);
                    after_i += 1;
                }
            }

            out.push_str(&pre_kar);
            out.push_str(&cluster_bijoy);
            out.push_str(&post_kar);
            i = after_i;
            continue;
        }

        if let Some(mapped) = char_to_bijoy(chars[i]) {
            out.push_str(mapped);
        } else {
            out.push(chars[i]);
        }
        i += 1;
    }

    out
}

fn split_kar_bijoy(kar: char, at_word_start: bool) -> Option<(&'static str, &'static str)> {
    let e_glyph = if at_word_start { "†" } else { "‡" };
    let oi_glyph = if at_word_start { "ˆ" } else { "‰" };
    match kar {
        'ি' => Some(("w", "")),
        'ে' => Some((e_glyph, "")),
        'ৈ' => Some((oi_glyph, "")),
        'ো' => Some((e_glyph, "v")),
        'ৌ' => Some((e_glyph, "Š")),
        'া' => Some(("", "v")),
        'ী' => Some(("", "x")),
        'ু' => Some(("", "y")),
        'ূ' => Some(("", "z")),
        'ৃ' => Some(("", "„")),
        _ => None,
    }
}

fn read_consonant_cluster(chars: &[char], start: usize) -> (String, usize) {
    // Find maximum consonant+hasanta+consonant span starting at `start`.
    let mut end = start + 1;
    while end + 1 < chars.len() && chars[end] == HASANTA && UnicodeUtils::is_consonant(chars[end + 1])
    {
        end += 2;
    }

    let cluster_str: String = chars[start..end].iter().collect();

    // Check longest-matching conjunct first, including trailing ya-phala / ra-phala.
    for &(uni, bij) in CONJUNCT_TO_BIJOY {
        if cluster_str == uni {
            return (bij.to_string(), end);
        }
    }

    // Handle base + ্য (ya-phala) or base + ্র (ra-phala).
    if cluster_str.ends_with("\u{09CD}য") {
        let prefix: String = chars[start..end - 2].iter().collect();
        let base = map_cluster_fallback(&prefix);
        return (format!("{base}¨"), end);
    }
    if cluster_str.ends_with("\u{09CD}র") {
        let prefix: String = chars[start..end - 2].iter().collect();
        let base = map_cluster_fallback(&prefix);
        return (format!("{base}ª"), end);
    }

    (map_cluster_fallback(&cluster_str), end)
}

fn map_cluster_fallback(s: &str) -> String {
    for &(uni, bij) in CONJUNCT_TO_BIJOY {
        if s == uni {
            return bij.to_string();
        }
    }
    let mut out = String::new();
    for ch in s.chars() {
        if let Some(m) = char_to_bijoy(ch) {
            out.push_str(m);
        } else {
            out.push(ch);
        }
    }
    out
}

/// Reverse-maps Bijoy (SutonnyMJ) visual ANSI text back into normalized Unicode Bangla.
#[must_use]
pub fn bijoy_to_unicode(input: &str) -> String {
    let mut tokens: Vec<String> = Vec::new();
    let mut rest = input;

    while !rest.is_empty() {
        // Multi-char vowels & special sequences first.
        if let Some(tail) = rest.strip_prefix("Av") {
            tokens.push("আ".to_string());
            rest = tail;
            continue;
        }
        if let Some(tail) = rest.strip_prefix("cÖ") {
            tokens.push("প্র".to_string());
            rest = tail;
            continue;
        }
        if let Some(tail) = rest.strip_prefix("MÖ") {
            tokens.push("গ্র".to_string());
            rest = tail;
            continue;
        }

        // Check conjunct reverse mappings (longest glyph first).
        let mut matched_conjunct = None;
        for &(uni, bij) in CONJUNCT_TO_BIJOY {
            if rest.starts_with(bij) {
                matched_conjunct = Some((uni, &rest[bij.len()..]));
                break;
            }
        }
        if let Some((uni, tail)) = matched_conjunct {
            tokens.push(uni.to_string());
            rest = tail;
            continue;
        }

        let ch = rest.chars().next().expect("non-empty");
        rest = &rest[ch.len_utf8()..];

        let mapped = match ch {
            '0' => "০",
            '1' => "১",
            '2' => "২",
            '3' => "৩",
            '4' => "৪",
            '5' => "৫",
            '6' => "৬",
            '7' => "৭",
            '8' => "৮",
            '9' => "৯",
            'A' => "অ",
            'B' => "ই",
            'C' => "ঈ",
            'D' => "উ",
            'E' => "ঊ",
            'F' => "ঋ",
            'G' => "এ",
            'H' => "ঐ",
            'I' => "ও",
            'J' => "ঔ",
            'K' => "ক",
            'L' => "খ",
            'M' => "গ",
            'N' => "ঘ",
            'O' => "ঙ",
            'P' => "চ",
            'Q' => "ছ",
            'R' => "জ",
            'S' => "ঝ",
            'T' => "ঞ",
            'U' => "ট",
            'V' => "ঠ",
            'W' => "ড",
            'X' => "ঢ",
            'Y' => "ণ",
            'Z' => "ত",
            '_' => "থ",
            '`' => "দ",
            'a' => "ধ",
            'b' => "ন",
            'c' => "প",
            'd' => "ফ",
            'e' => "ব",
            'f' => "ভ",
            'g' => "ম",
            'h' => "য",
            'i' => "র",
            'j' => "ল",
            'k' => "শ",
            'l' => "ষ",
            'm' => "স",
            'n' => "হ",
            'o' => "ড়",
            'p' => "ঢ়",
            'q' => "য়",
            'r' => "ৎ",
            's' => "ং",
            't' => "ঃ",
            'u' => "ঁ",
            'v' => "া",
            'w' => "w", // pre-kar placeholder
            'x' => "ী",
            'y' => "ু",
            'z' => "ূ",
            '„' => "ৃ",
            '†' | '‡' => "†", // pre-kar placeholder
            'ˆ' | '‰' => "ˆ", // pre-kar placeholder
            'Š' => "ৗ",
            '¨' => "্য",
            'ª' => "্র",
            '©' => "©", // reph placeholder
            '&' => "্",
            '$' => "৳",
            '|' => "।",
            '\\' => "॥",
            'Ò' => "“",
            'Ó' => "”",
            'Ô' => "‘",
            'Õ' => "’",
            other => {
                tokens.push(other.to_string());
                continue;
            }
        };
        tokens.push(mapped.to_string());
    }

    // Reorder visual pre-kars (`w`, `†`, `ˆ`) and post-reph (`©`).
    let mut out = String::with_capacity(input.len() * 3);
    let mut idx = 0;
    while idx < tokens.len() {
        let tok = &tokens[idx];
        if tok.len() == 1 || is_bijoy_pre_kar(tok.chars().next().unwrap_or(' ')) {
            if let Some(first_ch) = tok.chars().next() {
                if is_bijoy_pre_kar(first_ch) && idx + 1 < tokens.len() {
                    let kar = match first_ch {
                        'w' => "ি",
                        '†' | '‡' => "ে",
                        'ˆ' | '‰' => "ৈ",
                        _ => "",
                    };
                    let mut cluster = tokens[idx + 1].clone();
                    idx += 2;
                    // Consume trailing ya-phala / ra-phala attached to cluster.
                    while idx < tokens.len() && (tokens[idx] == "্য" || tokens[idx] == "্র") {
                        cluster.push_str(&tokens[idx]);
                        idx += 1;
                    }
                    // Handle reph right after cluster.
                    if idx < tokens.len() && tokens[idx] == "©" {
                        out.push_str("র্");
                        idx += 1;
                    }
                    out.push_str(&cluster);
                    out.push_str(kar);
                    continue;
                }
            }
        }

        // Reph (`©`) moves before the preceding cluster.
        if idx + 1 < tokens.len() && tokens[idx + 1] == "©" {
            out.push_str("র্");
            out.push_str(&tokens[idx]);
            idx += 2;
            continue;
        }

        out.push_str(tok);
        idx += 1;
    }

    UnicodeUtils::normalize(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode_to_bijoy_basic_words_and_reordering() {
        assert_eq!(unicode_to_bijoy("কতল"), "KZj");
        assert_eq!(unicode_to_bijoy("আমি"), "Avwg");
        assert_eq!(unicode_to_bijoy("বাংলা"), "evsjv");
        assert_eq!(unicode_to_bijoy("কে"), "†K");
        assert_eq!(unicode_to_bijoy("অর্ক"), "AK©");
        assert_eq!(unicode_to_bijoy("০১২৩৪৫৬৭৮৯৳।"), "0123456789$|");
    }

    #[test]
    fn bijoy_to_unicode_roundtrips_common_bangla() {
        assert_eq!(bijoy_to_unicode("Avwg"), "আমি");
        assert_eq!(bijoy_to_unicode("evsjv"), "বাংলা");
        assert_eq!(bijoy_to_unicode("†K"), "কে");
        assert_eq!(bijoy_to_unicode("AK©"), "অর্ক");
        assert_eq!(bijoy_to_unicode("0123$|"), "০১২৩৳।");
    }
}
