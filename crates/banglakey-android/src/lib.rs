//! Android JNI bridge (`libbanglakey_android.so`) for `org.banglakey.ime.RustBridge`.
//!
//! Uses `jni` 0.22 (`EnvUnowned` + `ThrowRuntimeExAndDefault`) and an internal
//! `Mutex<BanglaKeySession>` so panics or lock errors never crash the IME process.
//! Zero network calls, zero analytics, zero Android INTERNET permission.

use banglakey_core::{BanglaKeySession, KeyModifiers, PrivacyGuard};
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JObjectArray, JString};
use jni::sys::{jboolean, jint, jobjectArray, jstring, JNI_FALSE, JNI_TRUE};
use jni::EnvUnowned;
use std::sync::{Mutex, OnceLock};

const _PRIVACY_TOKEN: banglakey_core::PrivacyAssertion = PrivacyGuard::assert_offline_build();

static SESSION: OnceLock<Mutex<BanglaKeySession>> = OnceLock::new();

fn session_mutex() -> &'static Mutex<BanglaKeySession> {
    SESSION.get_or_init(|| {
        #[cfg(target_os = "android")]
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Warn)
                .with_tag("BanglaKeyRust"),
        );
        Mutex::new(BanglaKeySession::new().expect("bundled BanglaKey core valid"))
    })
}

fn format_action_payload(preedit: &str, commit: Option<&str>, consumed: bool) -> String {
    serde_json_escape(preedit, commit.unwrap_or(""), consumed)
}

fn serde_json_escape(preedit: &str, commit: &str, consumed: bool) -> String {
    fn esc(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        for ch in s.chars() {
            match ch {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                _ => out.push(ch),
            }
        }
        out
    }
    format!(
        "{{\"consumed\":{consumed},\"preedit\":\"{}\",\"commit\":\"{}\"}}",
        esc(preedit),
        esc(commit)
    )
}

/// Initializes the Rust engine and returns the compile-time privacy status string.
#[no_mangle]
pub extern "system" fn Java_org_banglakey_ime_RustBridge_nativeInit<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jstring {
    unowned_env
        .with_env(|env| -> jni::errors::Result<jstring> {
            let _ = session_mutex();
            let manifest = PrivacyGuard::manifest();
            let status = format!(
                "offline={},zero_telemetry={},zero_network={}",
                manifest.offline_only, manifest.zero_telemetry, manifest.zero_network_deps
            );
            Ok(JString::from_str(env, &status)?.into_raw())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Processes a Unicode keycode (Android `KeyEvent` / soft keyboard codepoint) and
/// returns a JSON payload `{consumed, preedit, commit}`.
#[no_mangle]
pub extern "system" fn Java_org_banglakey_ime_RustBridge_nativeProcessKey<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
    key_code: jint,
    shift: jboolean,
) -> jstring {
    unowned_env
        .with_env(|env| -> jni::errors::Result<jstring> {
            let payload = {
                let mut guard = session_mutex().lock().unwrap_or_else(|e| e.into_inner());
                if key_code == -5 || key_code == 67 {
                    let act = guard.backspace();
                    format_action_payload(&act.preedit, act.commit.as_deref(), act.consumed)
                } else if let Some(ch) = u32::try_from(key_code).ok().and_then(char::from_u32) {
                    let mut buf = [0u8; 4];
                    let label = ch.encode_utf8(&mut buf);
                    let mods = KeyModifiers {
                        shift: shift != JNI_FALSE,
                        ..KeyModifiers::default()
                    };
                    let act = guard.process_key(label, mods);
                    format_action_payload(&act.preedit, act.commit.as_deref(), act.consumed)
                } else {
                    format_action_payload("", None, false)
                }
            };
            Ok(JString::from_str(env, &payload)?.into_raw())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Returns up to 5 offline Bangla word suggestions for `partial`.
#[no_mangle]
pub extern "system" fn Java_org_banglakey_ime_RustBridge_nativeGetSuggestions<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
    partial: JString<'local>,
) -> jobjectArray {
    unowned_env
        .with_env(|env| -> jni::errors::Result<jobjectArray> {
            let partial_rust = partial.try_to_string(env)?;
            let words: Vec<String> = {
                let guard = session_mutex().lock().unwrap_or_else(|e| e.into_inner());
                let preedit = guard.current_preedit();
                let query = if partial_rust.is_empty() {
                    preedit.as_str()
                } else {
                    partial_rust.as_str()
                };
                guard
                    .suggestion_engine()
                    .suggest(query, None, None, 5)
                    .into_iter()
                    .map(|s| s.word)
                    .collect()
            };

            let empty = JString::from_str(env, "")?;
            let arr = JObjectArray::<JString>::new(env, words.len(), &empty)?;
            for (idx, word) in words.iter().enumerate() {
                let jword = JString::from_str(env, word)?;
                arr.set_element(env, idx, &jword)?;
            }
            Ok(arr.into_raw())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Switches the active layout (`avro-phonetic`, `bijoy-classic`, `probhat`, `national-jatiya`).
#[no_mangle]
pub extern "system" fn Java_org_banglakey_ime_RustBridge_nativeSwitchLayout<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
    layout_name: JString<'local>,
) -> jboolean {
    unowned_env
        .with_env(|env| -> jni::errors::Result<jboolean> {
            let layout = layout_name.try_to_string(env)?;
            let mut guard = session_mutex().lock().unwrap_or_else(|e| e.into_inner());
            let ok = guard.switch_layout(&layout).is_ok();
            Ok(if ok { JNI_TRUE } else { JNI_FALSE })
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Commits and clears any active preedit buffer.
#[no_mangle]
pub extern "system" fn Java_org_banglakey_ime_RustBridge_nativeCommit<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jstring {
    unowned_env
        .with_env(|env| -> jni::errors::Result<jstring> {
            let committed = {
                let mut guard = session_mutex().lock().unwrap_or_else(|e| e.into_inner());
                guard.commit().unwrap_or_default()
            };
            Ok(JString::from_str(env, &committed)?.into_raw())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Resets the current composition state without committing.
#[no_mangle]
pub extern "system" fn Java_org_banglakey_ime_RustBridge_nativeReset<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
) {
    unowned_env
        .with_env(|_env| -> jni::errors::Result<()> {
            let mut guard = session_mutex().lock().unwrap_or_else(|e| e.into_inner());
            guard.reset();
            Ok(())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}
