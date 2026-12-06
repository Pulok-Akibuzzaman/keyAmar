# Bangla Unicode Reference (`U+0980–U+09FF`)

## Key Codepoints & Structural Rules

| Character / Sequence | Codepoint(s) | Role |
| --- | --- | --- |
| Hasanta (Virama) `্` | `U+09CD` | Suppresses inherent vowel and joins consonants into conjuncts |
| Nukta `়` | `U+09BC` | Canonical forms prefer NFC precomposed `ড়` (`U+09DC`), `ঢ়` (`U+09DD`), `য়` (`U+09DF`) |
| Khanda Ta `ৎ` | `U+09CE` | Dead consonant form distinct from `ত্` |
| Taka Sign `৳` | `U+09F3` | Currency symbol |
| Dari / Double Dari `।` `॥` | `U+0964`, `U+0965` | Sentence punctuation |
| ZWNJ / ZWJ | `U+200C`, `U+200D` | Controls explicit non-joining (`ক্‌ষ`) or Ya-phala joining |

## Multi-Codepoint Conjuncts

- `ক্ষ` = `ক` (`U+0995`) + `্` (`U+09CD`) + `ষ` (`U+09B7`)
- `জ্ঞ` = `জ` (`U+099C`) + `্` (`U+09CD`) + `ঞ` (`U+099E`)
- `ক্ক` = `ক` (`U+0995`) + `্` (`U+09CD`) + `ক` (`U+0995`)
- `ঙ্ক` = `ঙ` (`U+0999`) + `্` (`U+09CD`) + `ক` (`U+0995`)
- **Reph**: `র` (`U+09B0`) + `্` (`U+09CD`) placed *before* the following consonant (`কর্ম` = `ক + র + ্ + ম`).

## Visual vs. Logical Vowel-Sign (Kar) Ordering

In Bijoy Classic typing, pre-base vowel signs (`ি` `U+09BF`, `ে` `U+09C7`, `ৈ` `U+09C8`) are typed before the consonant, whereas Unicode requires **logical order** (`consonant + kar`). `banglakey_core::layout::LayoutEngine` buffers pre-base kars in `KarReordering::VisualBeforeConsonant` mode and emits `consonant + kar` once the consonant arrives.

Two-part split kars (`ো` `U+09CB` = `ে + া`, `ৌ` `U+09CC` = `ে + ৗ`) are always normalized into NFC (`UnicodeUtils::normalize`).
