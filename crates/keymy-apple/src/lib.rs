//! Panic-safe C-ABI library for macOS (`InputMethodKit`) and iOS (`UIInputViewController`).
//!
//! 100% offline, zero network dependencies, zero telemetry.

use keymy_core::{
    bijoy_to_unicode, unicode_to_bijoy, KeyAction, KeyModifiers, KeyMySession, PrivacyGuard,
    SpellChecker, SuggestionEngine,
};
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{self, AssertUnwindSafe};
use std::ptr;

const _PRIVACY_TOKEN: keymy_core::PrivacyAssertion = PrivacyGuard::assert_offline_build();

/// Session statistics snapshot exported over C-ABI.
#[repr(C)]
#[derive(Default)]
pub struct KeyMyAppleStats {
    pub words_committed: u64,
    pub bangla_chars_committed: u64,
    pub autocorrects_applied: u64,
}
/// Opaque session handle owned by Swift (`IMKInputController` / `UIInputViewController`).
pub struct KeyMyAppleSession {
    session: KeyMySession,
}

/// FFI result returned to Swift and freed via [`keymy_apple_free_result`].
#[repr(C)]
pub struct KeyMyAppleResult {
    pub consumed: bool,
    pub preedit_utf8: *mut c_char,
    pub commit_utf8: *mut c_char,
    pub auxiliary_utf8: *mut c_char,
    pub suggestions_tsv_utf8: *mut c_char,
    pub selected_index: usize,
}

impl Default for KeyMyAppleResult {
    fn default() -> Self {
        Self {
            consumed: false,
            preedit_utf8: ptr::null_mut(),
            commit_utf8: ptr::null_mut(),
            auxiliary_utf8: ptr::null_mut(),
            suggestions_tsv_utf8: ptr::null_mut(),
            selected_index: 0,
        }
    }
}

fn to_c_string(text: &str) -> *mut c_char {
    if text.is_empty() {
        return ptr::null_mut();
    }
    CString::new(text)
        .map(CString::into_raw)
        .unwrap_or(ptr::null_mut())
}

fn to_c_string_nonempty_or_empty(text: &str) -> *mut c_char {
    CString::new(text)
        .map(CString::into_raw)
        .unwrap_or(ptr::null_mut())
}

fn action_to_apple_result(action: KeyAction) -> KeyMyAppleResult {
    let suggestions_joined = action
        .suggestions
        .iter()
        .map(|s| s.word.as_str())
        .collect::<Vec<_>>()
        .join("\t");

    KeyMyAppleResult {
        consumed: action.consumed,
        preedit_utf8: to_c_string(&action.preedit),
        commit_utf8: action
            .commit
            .as_deref()
            .map(to_c_string)
            .unwrap_or(ptr::null_mut()),
        auxiliary_utf8: to_c_string(&action.auxiliary),
        suggestions_tsv_utf8: to_c_string(&suggestions_joined),
        selected_index: action.selected_index,
    }
}

/// Creates a new Apple session initialized with `layout_id_utf8` (defaults to `"avro-phonetic"`).
///
/// # Safety
/// `layout_id_utf8` may be null or must point to a valid NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_create(
    layout_id_utf8: *const c_char,
) -> *mut KeyMyAppleSession {
    panic::catch_unwind(|| {
        let mut session = KeyMySession::new().ok()?;
        if !layout_id_utf8.is_null() {
            if let Ok(layout) = CStr::from_ptr(layout_id_utf8).to_str() {
                let _ = session.switch_layout(layout);
            }
        }
        Some(Box::into_raw(Box::new(KeyMyAppleSession { session })))
    })
    .ok()
    .flatten()
    .unwrap_or(ptr::null_mut())
}

/// Destroys a session created with [`keymy_apple_create`].
///
/// # Safety
/// `session` must be null or a valid non-freed pointer returned by [`keymy_apple_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_destroy(session: *mut KeyMyAppleSession) {
    if session.is_null() {
        return;
    }
    let _ = panic::catch_unwind(AssertUnwindSafe(|| {
        drop(Box::from_raw(session));
    }));
}

/// Switches the active layout (`avro-phonetic`, `bijoy-classic`, `unijoy`, `probhat`, `national-jatiya`).
///
/// # Safety
/// `session` and `layout_id_utf8` must be valid pointers.
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_switch_layout(
    session: *mut KeyMyAppleSession,
    layout_id_utf8: *const c_char,
) -> bool {
    if session.is_null() || layout_id_utf8.is_null() {
        return false;
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        let Ok(layout) = CStr::from_ptr(layout_id_utf8).to_str() else {
            return false;
        };
        (&mut *session).session.switch_layout(layout).is_ok()
    }))
    .unwrap_or(false)
}

/// Processes a UTF-8 key label with modifier flags.
///
/// # Safety
/// `session` and `key_utf8` must be valid pointers.
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_process_key(
    session: *mut KeyMyAppleSession,
    key_utf8: *const c_char,
    shift: bool,
    ctrl: bool,
    alt: bool,
) -> KeyMyAppleResult {
    if session.is_null() || key_utf8.is_null() {
        return KeyMyAppleResult::default();
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        let Ok(key_str) = CStr::from_ptr(key_utf8).to_str() else {
            return KeyMyAppleResult::default();
        };
        let mods = KeyModifiers {
            shift,
            ctrl,
            alt,
            alt_gr: false,
        };
        let action = (&mut *session).session.process_key(key_str, mods);
        action_to_apple_result(action)
    }))
    .unwrap_or_default()
}

/// Handles Backspace during active composition.
///
/// # Safety
/// `session` must be null or a valid pointer from [`keymy_apple_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_backspace(
    session: *mut KeyMyAppleSession,
) -> KeyMyAppleResult {
    if session.is_null() {
        return KeyMyAppleResult::default();
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        let action = (&mut *session).session.backspace();
        action_to_apple_result(action)
    }))
    .unwrap_or_default()
}

/// Returns the UTF-16 code-unit length of the trailing grapheme cluster before the cursor
/// so macOS `IMKInputController` / iOS `UITextDocumentProxy.deleteBackward()` deletes whole conjuncts.
///
/// # Safety
/// `text_before_cursor_utf8` may be null or a valid NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_smart_backspace_committed_utf16(
    text_before_cursor_utf8: *const c_char,
) -> usize {
    if text_before_cursor_utf8.is_null() {
        return 0;
    }
    panic::catch_unwind(|| {
        let Ok(text) = CStr::from_ptr(text_before_cursor_utf8).to_str() else {
            return 0;
        };
        KeyMySession::smart_backspace_committed_utf16(text)
    })
    .unwrap_or(0)
}

/// Cycles candidate selection by `delta` (`+1` / `-1`).
///
/// # Safety
/// `session` must be null or a valid pointer from [`keymy_apple_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_move_selection(
    session: *mut KeyMyAppleSession,
    delta: i32,
) -> KeyMyAppleResult {
    if session.is_null() {
        return KeyMyAppleResult::default();
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        let action = (&mut *session).session.move_selection(delta as isize);
        action_to_apple_result(action)
    }))
    .unwrap_or_default()
}

/// Selects and commits a candidate suggestion at `index`.
///
/// # Safety
/// `session` must be null or a valid pointer from [`keymy_apple_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_select_candidate(
    session: *mut KeyMyAppleSession,
    index: usize,
) -> KeyMyAppleResult {
    if session.is_null() {
        return KeyMyAppleResult::default();
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        match (&mut *session).session.select_candidate_at(index) {
            Some(action) => action_to_apple_result(action),
            None => KeyMyAppleResult::default(),
        }
    }))
    .unwrap_or_default()
}

/// Commits any pending composition text and returns a newly allocated UTF-8 C string.
///
/// # Safety
/// `session` must be null or a valid pointer from [`keymy_apple_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_commit(session: *mut KeyMyAppleSession) -> *mut c_char {
    if session.is_null() {
        return ptr::null_mut();
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        let committed = (&mut *session).session.commit().unwrap_or_default();
        to_c_string_nonempty_or_empty(&committed)
    }))
    .unwrap_or(ptr::null_mut())
}

/// Resets pending composition state without committing.
///
/// # Safety
/// `session` must be null or a valid pointer from [`keymy_apple_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_reset(session: *mut KeyMyAppleSession) {
    if session.is_null() {
        return;
    }
    let _ = panic::catch_unwind(AssertUnwindSafe(|| {
        (&mut *session).session.reset();
    }));
}

/// Returns tab-separated next-word bigram predictions for the last committed word.
///
/// # Safety
/// `session` must be null or a valid pointer from [`keymy_apple_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_predict_next_tsv(
    session: *mut KeyMyAppleSession,
    limit: usize,
) -> *mut c_char {
    if session.is_null() {
        return ptr::null_mut();
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        let words: Vec<String> = (&*session)
            .session
            .predict_next_words(limit)
            .into_iter()
            .map(|s| s.word)
            .collect();
        to_c_string_nonempty_or_empty(&words.join("\t"))
    }))
    .unwrap_or(ptr::null_mut())
}

/// Registers an offline text expansion macro (`trigger` -> `expansion`).
///
/// # Safety
/// `session`, `trigger_utf8`, and `expansion_utf8` must be valid pointers.
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_add_macro(
    session: *mut KeyMyAppleSession,
    trigger_utf8: *const c_char,
    expansion_utf8: *const c_char,
) -> bool {
    if session.is_null() || trigger_utf8.is_null() || expansion_utf8.is_null() {
        return false;
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        let Ok(trig) = CStr::from_ptr(trigger_utf8).to_str() else {
            return false;
        };
        let Ok(exp) = CStr::from_ptr(expansion_utf8).to_str() else {
            return false;
        };
        (&mut *session)
            .session
            .macro_engine_mut()
            .add_macro(trig, exp, None)
            .is_ok()
    }))
    .unwrap_or(false)
}

/// Exports locally learned user vocabulary and bigram counts as JSON.
///
/// # Safety
/// `session` must be null or a valid pointer from [`keymy_apple_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_export_vocab_json(
    session: *mut KeyMyAppleSession,
) -> *mut c_char {
    if session.is_null() {
        return ptr::null_mut();
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        (&*session)
            .session
            .export_user_vocab_json()
            .map(|j| to_c_string_nonempty_or_empty(&j))
            .unwrap_or(ptr::null_mut())
    }))
    .unwrap_or(ptr::null_mut())
}

/// Imports locally persisted user vocabulary JSON into the active session.
///
/// # Safety
/// `session` and `json_utf8` must be valid pointers.
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_import_vocab_json(
    session: *mut KeyMyAppleSession,
    json_utf8: *const c_char,
) -> bool {
    if session.is_null() || json_utf8.is_null() {
        return false;
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        let Ok(json) = CStr::from_ptr(json_utf8).to_str() else {
            return false;
        };
        (&mut *session).session.import_user_vocab_json(json).is_ok()
    }))
    .unwrap_or(false)
}

/// Updates session runtime flags (`preview`, `autocorrect`, `ascii_digits`, `english_passthrough`, `bijoy_ansi`).
///
/// # Safety
/// `session` must be null or a valid pointer from [`keymy_apple_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_set_config(
    session: *mut KeyMyAppleSession,
    preview_enabled: bool,
    autocorrect_enabled: bool,
    ascii_digits: bool,
    english_passthrough: bool,
    bijoy_ansi_output: bool,
) {
    if session.is_null() {
        return;
    }
    let _ = panic::catch_unwind(AssertUnwindSafe(|| {
        let cfg = (&mut *session).session.config_mut();
        cfg.preview_enabled = preview_enabled;
        cfg.autocorrect_enabled = autocorrect_enabled;
        cfg.ascii_digits = ascii_digits;
        cfg.english_passthrough = english_passthrough;
        cfg.bijoy_ansi_output = bijoy_ansi_output;
    }));
}

/// Returns cumulative session stats.
///
/// # Safety
/// `session` must be null or a valid pointer from [`keymy_apple_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_get_stats(
    session: *mut KeyMyAppleSession,
) -> KeyMyAppleStats {
    if session.is_null() {
        return KeyMyAppleStats::default();
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        let s = (&*session).session.stats();
        KeyMyAppleStats {
            words_committed: s.words_committed,
            bangla_chars_committed: s.bangla_chars_committed,
            autocorrects_applied: s.autocorrects_applied,
        }
    }))
    .unwrap_or_default()
}

/// Converts Unicode Bangla UTF-8 to Bijoy ANSI (caller frees via [`keymy_apple_free_string`]).
///
/// # Safety
/// `text_utf8` must be null or a valid NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_unicode_to_bijoy(text_utf8: *const c_char) -> *mut c_char {
    if text_utf8.is_null() {
        return ptr::null_mut();
    }
    panic::catch_unwind(|| {
        let Ok(text) = CStr::from_ptr(text_utf8).to_str() else {
            return ptr::null_mut();
        };
        to_c_string_nonempty_or_empty(&unicode_to_bijoy(text))
    })
    .unwrap_or(ptr::null_mut())
}

/// Converts Bijoy ANSI UTF-8 to Unicode Bangla (caller frees via [`keymy_apple_free_string`]).
///
/// # Safety
/// `text_utf8` must be null or a valid NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_bijoy_to_unicode(text_utf8: *const c_char) -> *mut c_char {
    if text_utf8.is_null() {
        return ptr::null_mut();
    }
    panic::catch_unwind(|| {
        let Ok(text) = CStr::from_ptr(text_utf8).to_str() else {
            return ptr::null_mut();
        };
        to_c_string_nonempty_or_empty(&bijoy_to_unicode(text))
    })
    .unwrap_or(ptr::null_mut())
}

/// Runs offline spellcheck and returns a human-readable summary string (caller frees via [`keymy_apple_free_string`]).
///
/// # Safety
/// `text_utf8` must be null or a valid NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_spellcheck_summary(text_utf8: *const c_char) -> *mut c_char {
    if text_utf8.is_null() {
        return ptr::null_mut();
    }
    panic::catch_unwind(|| {
        let Ok(text) = CStr::from_ptr(text_utf8).to_str() else {
            return ptr::null_mut();
        };
        let Ok(dict) = SuggestionEngine::bundled() else {
            return to_c_string_nonempty_or_empty("Dictionary unavailable");
        };
        let checker = SpellChecker::new(&dict);
        let issues = checker.check_text(text, 3);
        let summary = if issues.is_empty() {
            "Spell check: all words valid!".to_string()
        } else {
            let first = &issues[0];
            let sugg = if first.suggestions.is_empty() {
                "—".to_string()
            } else {
                first.suggestions.join(", ")
            };
            format!("{} issue(s): '{}' -> {}", issues.len(), first.word, sugg)
        };
        to_c_string_nonempty_or_empty(&summary)
    })
    .unwrap_or(ptr::null_mut())
}

/// Frees all allocated C strings inside a [`KeyMyAppleResult`].
///
/// # Safety
/// Each non-null pointer in `result` must have been allocated by this library and not yet freed.
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_free_result(result: KeyMyAppleResult) {
    let _ = panic::catch_unwind(AssertUnwindSafe(|| {
        keymy_apple_free_string(result.preedit_utf8);
        keymy_apple_free_string(result.commit_utf8);
        keymy_apple_free_string(result.auxiliary_utf8);
        keymy_apple_free_string(result.suggestions_tsv_utf8);
    }));
}

/// Frees a C string allocated by this library.
///
/// # Safety
/// `ptr` must be null or allocated by this library and not yet freed.
#[no_mangle]
pub unsafe extern "C" fn keymy_apple_free_string(ptr: *mut c_char) {
    if ptr.is_null() {
        return;
    }
    let _ = panic::catch_unwind(AssertUnwindSafe(|| {
        drop(CString::from_raw(ptr));
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apple_c_abi_lifecycle_and_features_work() {
        unsafe {
            let layout = CString::new("avro-phonetic").unwrap();
            let sess = keymy_apple_create(layout.as_ptr());
            assert!(!sess.is_null());

            let trig = CString::new(";home").unwrap();
            let exp = CString::new("আমার বাড়ি").unwrap();
            assert!(keymy_apple_add_macro(sess, trig.as_ptr(), exp.as_ptr()));

            for ch in ["a", "m", "i"] {
                let k = CString::new(ch).unwrap();
                let res = keymy_apple_process_key(sess, k.as_ptr(), false, false, false);
                assert!(res.consumed);
                keymy_apple_free_result(res);
            }

            let commit = keymy_apple_commit(sess);
            assert!(!commit.is_null());
            assert_eq!(CStr::from_ptr(commit).to_str().unwrap(), "আমি");
            keymy_apple_free_string(commit);

            let preds = keymy_apple_predict_next_tsv(sess, 4);
            assert!(!preds.is_null());
            let pred_str = CStr::from_ptr(preds).to_str().unwrap().to_string();
            assert!(pred_str.contains("ভালোবাসি"));
            keymy_apple_free_string(preds);

            let sample = CString::new("আমার ক্ষ্মী").unwrap();
            assert_eq!(
                keymy_apple_smart_backspace_committed_utf16(sample.as_ptr()),
                "ক্ষ্মী".encode_utf16().count()
            );

            let vocab_json = keymy_apple_export_vocab_json(sess);
            assert!(!vocab_json.is_null());
            assert!(keymy_apple_import_vocab_json(sess, vocab_json));
            keymy_apple_free_string(vocab_json);

            let stats = keymy_apple_get_stats(sess);
            assert!(stats.words_committed >= 1);

            let uni = CString::new("আমি").unwrap();
            let bij = keymy_apple_unicode_to_bijoy(uni.as_ptr());
            assert!(!bij.is_null());
            let back = keymy_apple_bijoy_to_unicode(bij);
            assert!(!back.is_null());
            keymy_apple_free_string(bij);
            keymy_apple_free_string(back);

            keymy_apple_destroy(sess);
        }
    }
}
