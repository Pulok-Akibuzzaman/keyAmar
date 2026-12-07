//! Panic-safe `extern "C"` FFI bridge between Fcitx5's C++ Addon API and `keymy-core`.
//!
//! Every exported function catches Rust panics with `std::panic::catch_unwind`
//! so an unexpected error never unwinds across FFI or crashes the `fcitx5` daemon.

use keymy_core::{KeyAction, KeyMySession, KeyModifiers, PrivacyGuard};
use serde::Deserialize;
use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::ptr;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const _PRIVACY_TOKEN: keymy_core::PrivacyAssertion = PrivacyGuard::assert_offline_build();

const XK_BACKSPACE: u32 = 0xFF08;
const XK_TAB: u32 = 0xFF09;
const XK_ISO_LEFT_TAB: u32 = 0xFE20;
const XK_RETURN: u32 = 0xFF0D;
const XK_ESCAPE: u32 = 0xFF1B;
const XK_PAGE_UP: u32 = 0xFF55;
const XK_PAGE_DOWN: u32 = 0xFF56;
const XK_F9: u32 = 0xFFC6;
const XK_SPACE: u32 = 0x0020;

const XK_KP_SPACE: u32 = 0xFF80;
const XK_KP_ENTER: u32 = 0xFF8D;
const XK_KP_MULTIPLY: u32 = 0xFFAA;
const XK_KP_ADD: u32 = 0xFFAB;
const XK_KP_SUBTRACT: u32 = 0xFFAD;
const XK_KP_DECIMAL: u32 = 0xFFAE;
const XK_KP_DIVIDE: u32 = 0xFFAF;
const XK_KP_0: u32 = 0xFFB0;
const XK_KP_9: u32 = 0xFFB9;

/// Opaque handle owned by `keymy::KeyMyEngine` in C++.
pub struct KeyMyFcitxHandle {
    session: KeyMySession,
    last_cfg_mtime: Option<SystemTime>,
    last_cfg_check: Instant,
}

#[derive(Debug, Deserialize)]
#[serde(default)]
struct SharedFcitxSettings {
    preview_enabled: bool,
    suggestions_enabled: bool,
    autocorrect_enabled: bool,
    suffix_enabled: bool,
    ascii_digits: bool,
    english_passthrough: bool,
    bijoy_ansi_output: bool,
}

impl Default for SharedFcitxSettings {
    fn default() -> Self {
        Self {
            preview_enabled: true,
            suggestions_enabled: true,
            autocorrect_enabled: true,
            suffix_enabled: true,
            ascii_digits: false,
            english_passthrough: false,
            bijoy_ansi_output: false,
        }
    }
}

fn shared_config_dir() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return Some(PathBuf::from(xdg).join("keymy"));
        }
    }
    let home = std::env::var("HOME").ok()?;
    if home.trim().is_empty() {
        return None;
    }
    Some(PathBuf::from(home).join(".config").join("keymy"))
}

fn sync_shared_settings(h: &mut KeyMyFcitxHandle, force: bool) {
    if cfg!(test) {
        return;
    }
    let now = Instant::now();
    if !force && now.duration_since(h.last_cfg_check) < Duration::from_millis(150) {
        return;
    }
    h.last_cfg_check = now;
    let Some(dir) = shared_config_dir() else {
        return;
    };
    let path = dir.join("ibus.toml");
    let mt = std::fs::metadata(&path).ok().and_then(|m| m.modified().ok());
    if !force && mt == h.last_cfg_mtime {
        return;
    }
    h.last_cfg_mtime = mt;
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return;
    };
    let Ok(s) = toml::from_str::<SharedFcitxSettings>(&raw) else {
        return;
    };
    let cfg = h.session.config_mut();
    cfg.preview_enabled = s.preview_enabled;
    cfg.suggestions_enabled = s.suggestions_enabled;
    cfg.autocorrect_enabled = s.autocorrect_enabled;
    cfg.suffix_enabled = s.suffix_enabled;
    cfg.ascii_digits = s.ascii_digits;
    cfg.english_passthrough = s.english_passthrough;
    cfg.bijoy_ansi_output = s.bijoy_ansi_output;
}

fn write_live_state(session: &KeyMySession) {
    if cfg!(test) {
        return;
    }
    let Some(dir) = shared_config_dir() else {
        return;
    };
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let stats = session.stats();
    let cfg = session.config();
    let updated_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let payload = serde_json::json!({
        "backend": "fcitx5",
        "active_layout": session.active_layout_id(),
        "bangla_active": !cfg.english_passthrough,
        "bijoy_ansi_output": cfg.bijoy_ansi_output,
        "words_committed": stats.words_committed,
        "bangla_chars_committed": stats.bangla_chars_committed,
        "autocorrects_applied": stats.autocorrects_applied,
        "updated_ms": updated_ms,
    });
    let dest = dir.join("live_state.json");
    let tmp = dir.join("live_state.tmp");
    if let Ok(raw) = serde_json::to_vec(&payload) {
        if std::fs::write(&tmp, raw).is_ok() {
            let _ = std::fs::rename(&tmp, dest);
        }
    }
}

/// FFI result returned across the C boundary and freed via [`keymy_fcitx5_free_result`].
#[repr(C)]
pub struct KeyMyFfiResult {
    pub consumed: bool,
    pub preedit_utf8: *mut c_char,
    pub commit_utf8: *mut c_char,
    pub suggestions_tsv_utf8: *mut c_char,
    pub selected_index: usize,
}

impl Default for KeyMyFfiResult {
    fn default() -> Self {
        Self {
            consumed: false,
            preedit_utf8: ptr::null_mut(),
            commit_utf8: ptr::null_mut(),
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

fn action_to_ffi_result(action: KeyAction) -> KeyMyFfiResult {
    let suggestions_joined = action
        .suggestions
        .iter()
        .map(|s| s.word.as_str())
        .collect::<Vec<_>>()
        .join("\t");

    KeyMyFfiResult {
        consumed: action.consumed,
        preedit_utf8: to_c_string(&action.preedit),
        commit_utf8: action
            .commit
            .as_deref()
            .map(to_c_string)
            .unwrap_or(ptr::null_mut()),
        suggestions_tsv_utf8: to_c_string(&suggestions_joined),
        selected_index: action.selected_index,
    }
}

fn reload_custom_layouts(session: &mut KeyMySession) {
    let mut dirs = Vec::new();
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.trim().is_empty() {
            dirs.push(PathBuf::from(xdg).join("keymy/layouts"));
        }
    } else if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            dirs.push(PathBuf::from(home).join(".local/share/keymy/layouts"));
        }
    }
    dirs.push(PathBuf::from("layouts"));
    for dir in dirs {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if let Ok(raw) = std::fs::read_to_string(&path) {
                        if ext.eq_ignore_ascii_case("toml") {
                            let _ = session.reload_layout_toml(&raw);
                        } else if ext.eq_ignore_ascii_case("json") {
                            let _ = session.reload_layout_json(&raw);
                        }
                    }
                }
            }
        }
    }
}

fn map_printable_or_keypad_keysym(keysym: u32) -> Option<char> {
    if (0x0021..=0x007E).contains(&keysym) {
        return char::from_u32(keysym);
    }
    if (XK_KP_0..=XK_KP_9).contains(&keysym) {
        let digit = (keysym - XK_KP_0) as u8;
        return Some((b'0' + digit) as char);
    }
    match keysym {
        XK_KP_MULTIPLY => Some('*'),
        XK_KP_ADD => Some('+'),
        XK_KP_SUBTRACT => Some('-'),
        XK_KP_DECIMAL => Some('.'),
        XK_KP_DIVIDE => Some('/'),
        _ => None,
    }
}

fn map_layout_name(raw: &str) -> &str {
    match raw {
        "keymy-bijoy" | "bijoy-classic" => "bijoy-classic",
        "keymy-unijoy" | "unijoy" => "unijoy",
        "keymy-probhat" | "probhat" => "probhat",
        "keymy-national" | "national-jatiya" => "national-jatiya",
        _ => "avro-phonetic",
    }
}

/// Creates a new Fcitx5 engine session handle for the given layout ID.
///
/// # Safety
/// `layout_id_utf8` may be null or must point to a valid NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn keymy_fcitx5_create(
    layout_id_utf8: *const c_char,
) -> *mut KeyMyFcitxHandle {
    let result = panic::catch_unwind(|| {
        let mut session = KeyMySession::new().ok()?;
        // Linux Fcitx5 always outputs UTF-8 Unicode Bangla (never legacy Windows SutonnyMJ ANSI).
        session.config_mut().bijoy_ansi_output = false;
        reload_custom_layouts(&mut session);
        if !layout_id_utf8.is_null() {
            if let Ok(name) = CStr::from_ptr(layout_id_utf8).to_str() {
                let _ = session.switch_layout(map_layout_name(name));
            }
        }
        let mut handle = KeyMyFcitxHandle {
            session,
            last_cfg_mtime: None,
            last_cfg_check: Instant::now(),
        };
        sync_shared_settings(&mut handle, true);
        write_live_state(&handle.session);
        Some(Box::into_raw(Box::new(handle)))
    });
    result.ok().flatten().unwrap_or(ptr::null_mut())
}

/// Destroys a handle previously returned by [`keymy_fcitx5_create`].
///
/// # Safety
/// `handle` must be null or a non-freed pointer returned by [`keymy_fcitx5_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_fcitx5_destroy(handle: *mut KeyMyFcitxHandle) {
    if handle.is_null() {
        return;
    }
    let _ = panic::catch_unwind(AssertUnwindSafe(|| {
        drop(Box::from_raw(handle));
    }));
}

/// Switches the active layout on an existing handle.
///
/// # Safety
/// `handle` must be a valid pointer from [`keymy_fcitx5_create`], and
/// `layout_id_utf8` must be a valid NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn keymy_fcitx5_switch_layout(
    handle: *mut KeyMyFcitxHandle,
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
        let ok = h.session.switch_layout(map_layout_name(name)).is_ok();
        sync_shared_settings(h, true);
        write_live_state(&h.session);
        ok
    }))
    .unwrap_or(false)
}

/// Processes a key event and returns allocated UTF-8 buffers to be freed via [`keymy_fcitx5_free_result`].
///
/// # Safety
/// `handle` must be null or a valid pointer from [`keymy_fcitx5_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_fcitx5_process_key(
    handle: *mut KeyMyFcitxHandle,
    keysym: u32,
    shift: bool,
    ctrl: bool,
    alt: bool,
    alt_gr: bool,
) -> KeyMyFfiResult {
    if handle.is_null() {
        return KeyMyFfiResult::default();
    }

    panic::catch_unwind(AssertUnwindSafe(|| {
        let h = &mut *handle;
        sync_shared_settings(h, false);
        let mods = KeyModifiers {
            shift,
            ctrl,
            alt,
            alt_gr,
        };

        if keysym == XK_F9 && !ctrl && !alt {
            let commit = h.session.commit();
            h.session.toggle_english_passthrough();
            write_live_state(&h.session);
            return KeyMyFfiResult {
                consumed: true,
                preedit_utf8: ptr::null_mut(),
                commit_utf8: commit.as_deref().map(to_c_string).unwrap_or(ptr::null_mut()),
                suggestions_tsv_utf8: ptr::null_mut(),
                selected_index: 0,
            };
        }

        if keysym == XK_ESCAPE {
            h.session.reset();
            return KeyMyFfiResult::default();
        }
        if keysym == XK_RETURN || keysym == XK_KP_ENTER {
            let commit = h.session.commit();
            if commit.is_some() {
                write_live_state(&h.session);
            }
            return KeyMyFfiResult {
                consumed: false,
                preedit_utf8: ptr::null_mut(),
                commit_utf8: commit.as_deref().map(to_c_string).unwrap_or(ptr::null_mut()),
                suggestions_tsv_utf8: ptr::null_mut(),
                selected_index: 0,
            };
        }
        if keysym == XK_TAB || keysym == XK_ISO_LEFT_TAB {
            if !h.session.current_preedit().is_empty() {
                let delta = if keysym == XK_ISO_LEFT_TAB || shift { -1 } else { 1 };
                return action_to_ffi_result(h.session.move_selection(delta));
            }
            return KeyMyFfiResult::default();
        }
        if keysym == XK_PAGE_UP || keysym == XK_PAGE_DOWN {
            if !h.session.current_preedit().is_empty() {
                let delta = if keysym == XK_PAGE_UP { -5 } else { 5 };
                return action_to_ffi_result(h.session.move_selection(delta));
            }
            return KeyMyFfiResult::default();
        }

        if keysym == XK_BACKSPACE && (ctrl || alt) {
            let commit = h.session.commit();
            return KeyMyFfiResult {
                consumed: false,
                preedit_utf8: ptr::null_mut(),
                commit_utf8: commit.as_deref().map(to_c_string).unwrap_or(ptr::null_mut()),
                suggestions_tsv_utf8: ptr::null_mut(),
                selected_index: 0,
            };
        }

        let action = if keysym == XK_BACKSPACE {
            h.session.backspace()
        } else if keysym == XK_SPACE || keysym == XK_KP_SPACE {
            h.session.process_key(" ", mods)
        } else if let Some(ch) = map_printable_or_keypad_keysym(keysym) {
            let mut buf = [0u8; 4];
            let label = ch.encode_utf8(&mut buf);
            h.session.process_key(label, mods)
        } else {
            return KeyMyFfiResult::default();
        };

        if action.commit.is_some() {
            write_live_state(&h.session);
        }
        action_to_ffi_result(action)
    }))
    .unwrap_or_default()
}

/// Selects and commits a candidate suggestion at `index`.
///
/// # Safety
/// `handle` must be null or a valid pointer from [`keymy_fcitx5_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_fcitx5_select_candidate(
    handle: *mut KeyMyFcitxHandle,
    index: usize,
) -> KeyMyFfiResult {
    if handle.is_null() {
        return KeyMyFfiResult::default();
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        let h = &mut *handle;
        match h.session.select_candidate_at(index) {
            Some(action) => action_to_ffi_result(action),
            None => KeyMyFfiResult::default(),
        }
    }))
    .unwrap_or_default()
}

/// Commits any pending composition buffer.
///
/// # Safety
/// `handle` must be null or a valid pointer from [`keymy_fcitx5_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_fcitx5_commit(
    handle: *mut KeyMyFcitxHandle,
) -> KeyMyFfiResult {
    if handle.is_null() {
        return KeyMyFfiResult::default();
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        let h = &mut *handle;
        let commit = h.session.commit();
        KeyMyFfiResult {
            consumed: commit.is_some(),
            preedit_utf8: ptr::null_mut(),
            commit_utf8: commit.as_deref().map(to_c_string).unwrap_or(ptr::null_mut()),
            suggestions_tsv_utf8: ptr::null_mut(),
            selected_index: 0,
        }
    }))
    .unwrap_or_default()
}

/// Hot-reloads custom `.toml` / `.json` layouts from `$XDG_DATA_HOME/keymy/layouts` and `./layouts`.
///
/// # Safety
/// `handle` must be null or a valid pointer returned by [`keymy_fcitx5_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_fcitx5_reload_layouts(handle: *mut KeyMyFcitxHandle) {
    if handle.is_null() {
        return;
    }
    let _ = panic::catch_unwind(AssertUnwindSafe(|| {
        reload_custom_layouts(&mut (&mut *handle).session);
    }));
}

/// Clears any pending composition buffer without committing.
///
/// # Safety
/// `handle` must be null or a valid pointer from [`keymy_fcitx5_create`].
#[no_mangle]
pub unsafe extern "C" fn keymy_fcitx5_reset(handle: *mut KeyMyFcitxHandle) {
    if handle.is_null() {
        return;
    }
    let _ = panic::catch_unwind(AssertUnwindSafe(|| {
        (&mut *handle).session.reset();
    }));
}

/// Frees all non-null strings inside a [`KeyMyFfiResult`] returned by this library.
///
/// # Safety
/// Each non-null pointer in `result` must have been allocated by this library and not yet freed.
#[no_mangle]
pub unsafe extern "C" fn keymy_fcitx5_free_result(result: KeyMyFfiResult) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_all_five_linux_layouts() {
        assert_eq!(map_layout_name("avro-phonetic"), "avro-phonetic");
        assert_eq!(map_layout_name("keymy-bijoy"), "bijoy-classic");
        assert_eq!(map_layout_name("unijoy"), "unijoy");
        assert_eq!(map_layout_name("keymy-unijoy"), "unijoy");
        assert_eq!(map_layout_name("probhat"), "probhat");
        assert_eq!(map_layout_name("national-jatiya"), "national-jatiya");
    }

    #[test]
    fn ffi_lifecycle_handles_phonetic_and_candidate_selection() {
        unsafe {
            let layout = CString::new("avro-phonetic").unwrap();
            let handle = keymy_fcitx5_create(layout.as_ptr());
            assert!(!handle.is_null());

            let r1 = keymy_fcitx5_process_key(handle, b'a' as u32, false, false, false, false);
            assert!(r1.consumed);
            assert!(!r1.preedit_utf8.is_null());
            keymy_fcitx5_free_result(r1);

            let r2 = keymy_fcitx5_process_key(handle, b'm' as u32, false, false, false, false);
            assert!(r2.consumed);
            keymy_fcitx5_free_result(r2);

            let r3 = keymy_fcitx5_process_key(handle, b'i' as u32, false, false, false, false);
            assert!(r3.consumed);
            let preedit = CStr::from_ptr(r3.preedit_utf8).to_str().unwrap().to_string();
            assert_eq!(preedit, "আমি");
            keymy_fcitx5_free_result(r3);

            let selected = keymy_fcitx5_select_candidate(handle, 0);
            assert!(selected.consumed);
            assert!(!selected.commit_utf8.is_null());
            keymy_fcitx5_free_result(selected);

            let unijoy = CString::new("unijoy").unwrap();
            assert!(keymy_fcitx5_switch_layout(handle, unijoy.as_ptr()));
            let u = keymy_fcitx5_process_key(handle, b'j' as u32, false, false, false, false);
            assert!(u.consumed);
            let committed = CStr::from_ptr(u.commit_utf8).to_str().unwrap().to_string();
            assert_eq!(committed, "ক");
            keymy_fcitx5_free_result(u);

            keymy_fcitx5_reset(handle);
            keymy_fcitx5_destroy(handle);
        }
    }
}
