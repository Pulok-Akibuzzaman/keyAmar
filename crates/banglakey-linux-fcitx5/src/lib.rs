//! Panic-safe `extern "C"` FFI bridge between Fcitx5's C++ Addon API and `banglakey-core`.
//!
//! Every exported function catches Rust panics with `std::panic::catch_unwind`
//! so an unexpected error never unwinds across FFI or crashes the `fcitx5` daemon.

use banglakey_core::{BanglaKeySession, KeyModifiers, PrivacyGuard};
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{self, AssertUnwindSafe};
use std::ptr;

const _PRIVACY_TOKEN: banglakey_core::PrivacyAssertion = PrivacyGuard::assert_offline_build();

const XK_BACKSPACE: u32 = 0xFF08;
const XK_RETURN: u32 = 0xFF0D;
const XK_ESCAPE: u32 = 0xFF1B;
const XK_SPACE: u32 = 0x0020;

/// Opaque handle owned by `banglakey::BanglaKeyEngine` in C++.
pub struct BanglaKeyFcitxHandle {
    session: BanglaKeySession,
}

/// FFI result returned across the C boundary and freed via [`banglakey_fcitx5_free_result`].
#[repr(C)]
pub struct BanglaKeyFfiResult {
    pub consumed: bool,
    pub preedit_utf8: *mut c_char,
    pub commit_utf8: *mut c_char,
    pub suggestions_tsv_utf8: *mut c_char,
}

impl Default for BanglaKeyFfiResult {
    fn default() -> Self {
        Self {
            consumed: false,
            preedit_utf8: ptr::null_mut(),
            commit_utf8: ptr::null_mut(),
            suggestions_tsv_utf8: ptr::null_mut(),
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

fn map_layout_name(raw: &str) -> &str {
    match raw {
        "banglakey-bijoy" | "bijoy-classic" => "bijoy-classic",
        "banglakey-probhat" | "probhat" => "probhat",
        "banglakey-national" | "national-jatiya" => "national-jatiya",
        _ => "avro-phonetic",
    }
}

#[no_mangle]
pub unsafe extern "C" fn banglakey_fcitx5_create(
    layout_id_utf8: *const c_char,
) -> *mut BanglaKeyFcitxHandle {
    let result = panic::catch_unwind(|| {
        let mut session = BanglaKeySession::new().ok()?;
        if !layout_id_utf8.is_null() {
            if let Ok(name) = CStr::from_ptr(layout_id_utf8).to_str() {
                let _ = session.switch_layout(map_layout_name(name));
            }
        }
        Some(Box::into_raw(Box::new(BanglaKeyFcitxHandle { session })))
    });
    result.ok().flatten().unwrap_or(ptr::null_mut())
}

#[no_mangle]
pub unsafe extern "C" fn banglakey_fcitx5_destroy(handle: *mut BanglaKeyFcitxHandle) {
    if handle.is_null() {
        return;
    }
    let _ = panic::catch_unwind(AssertUnwindSafe(|| {
        drop(Box::from_raw(handle));
    }));
}

#[no_mangle]
pub unsafe extern "C" fn banglakey_fcitx5_switch_layout(
    handle: *mut BanglaKeyFcitxHandle,
    layout_id_utf8: *const c_char,
) -> bool {
    if handle.is_null() || layout_id_utf8.is_null() {
        return false;
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        let h = &mut *handle;
        let Ok(name) = CStr::from_ptr(layout_id_utf8).to_str() else {
            return false;
        };
        h.session.switch_layout(map_layout_name(name)).is_ok()
    }))
    .unwrap_or(false)
}

#[no_mangle]
pub unsafe extern "C" fn banglakey_fcitx5_process_key(
    handle: *mut BanglaKeyFcitxHandle,
    keysym: u32,
    shift: bool,
    ctrl: bool,
    alt: bool,
    alt_gr: bool,
) -> BanglaKeyFfiResult {
    if handle.is_null() {
        return BanglaKeyFfiResult::default();
    }

    panic::catch_unwind(AssertUnwindSafe(|| {
        let h = &mut *handle;
        let mods = KeyModifiers {
            shift,
            ctrl,
            alt,
            alt_gr,
        };

        if keysym == XK_ESCAPE {
            h.session.reset();
            return BanglaKeyFfiResult::default();
        }
        if keysym == XK_RETURN {
            let commit = h.session.commit();
            return BanglaKeyFfiResult {
                consumed: false,
                preedit_utf8: ptr::null_mut(),
                commit_utf8: commit.as_deref().map(to_c_string).unwrap_or(ptr::null_mut()),
                suggestions_tsv_utf8: ptr::null_mut(),
            };
        }

        let action = if keysym == XK_BACKSPACE {
            h.session.backspace()
        } else if keysym == XK_SPACE {
            h.session.process_key(" ", mods)
        } else if (0x0021..=0x007E).contains(&keysym) {
            let ch = char::from_u32(keysym).unwrap_or_default();
            let mut buf = [0u8; 4];
            let label = ch.encode_utf8(&mut buf);
            h.session.process_key(label, mods)
        } else {
            return BanglaKeyFfiResult::default();
        };

        let suggestions_joined = action
            .suggestions
            .iter()
            .map(|s| s.word.as_str())
            .collect::<Vec<_>>()
            .join("\t");

        BanglaKeyFfiResult {
            consumed: action.consumed,
            preedit_utf8: to_c_string(&action.preedit),
            commit_utf8: action
                .commit
                .as_deref()
                .map(to_c_string)
                .unwrap_or(ptr::null_mut()),
            suggestions_tsv_utf8: to_c_string(&suggestions_joined),
        }
    }))
    .unwrap_or_default()
}

#[no_mangle]
pub unsafe extern "C" fn banglakey_fcitx5_commit(
    handle: *mut BanglaKeyFcitxHandle,
) -> BanglaKeyFfiResult {
    if handle.is_null() {
        return BanglaKeyFfiResult::default();
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        let h = &mut *handle;
        let commit = h.session.commit();
        BanglaKeyFfiResult {
            consumed: commit.is_some(),
            preedit_utf8: ptr::null_mut(),
            commit_utf8: commit.as_deref().map(to_c_string).unwrap_or(ptr::null_mut()),
            suggestions_tsv_utf8: ptr::null_mut(),
        }
    }))
    .unwrap_or_default()
}

#[no_mangle]
pub unsafe extern "C" fn banglakey_fcitx5_reset(handle: *mut BanglaKeyFcitxHandle) {
    if handle.is_null() {
        return;
    }
    let _ = panic::catch_unwind(AssertUnwindSafe(|| {
        (&mut *handle).session.reset();
    }));
}

#[no_mangle]
pub unsafe extern "C" fn banglakey_fcitx5_free_result(result: BanglaKeyFfiResult) {
    let _ = panic::catch_unwind(AssertUnwindSafe(|| {
        if !result.preedit_utf8.is_null() {
            drop(CString::from_raw(result.preedit_utf8));
        }
        if !result.commit_utf8.is_null() {
            drop(CString::from_raw(result.commit_utf8));
        }
        if !result.suggestions_tsv_utf8.is_null() {
            drop(CString::from_raw(result.suggestions_tsv_utf8));
        }
    }));
}
