//! Android JNI bridge (`libkeymy_android.so`) for `org.keymy.ime.RustBridge`.
//!
//! Uses `jni` 0.22 (`EnvUnowned` + `ThrowRuntimeExAndDefault`) and an internal
//! `Mutex<KeyMySession>` so panics or lock errors never crash the IME process.
//! Zero network calls, zero analytics, zero Android INTERNET permission.

use keymy_core::{
    GlideTypingEngine, KeyMySession, KeyModifiers, PhoneticEngine, PrivacyGuard,
};
use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JFloatArray, JObjectArray, JString};
use jni::sys::{jboolean, jfloat, jint, jobjectArray, jstring, JNI_FALSE, JNI_TRUE};
use jni::EnvUnowned;
use std::sync::{Mutex, OnceLock};

const _PRIVACY_TOKEN: keymy_core::PrivacyAssertion = PrivacyGuard::assert_offline_build();

static SESSION: OnceLock<Mutex<KeyMySession>> = OnceLock::new();

fn session_mutex() -> &'static Mutex<KeyMySession> {
    SESSION.get_or_init(|| {
        #[cfg(target_os = "android")]
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Warn)
                .with_tag("keyAmarRust"),
        );
        Mutex::new(KeyMySession::new().expect("bundled keyAmar core valid"))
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
pub extern "system" fn Java_org_keymy_ime_RustBridge_nativeInit<'local>(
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
pub extern "system" fn Java_org_keymy_ime_RustBridge_nativeProcessKey<'local>(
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
pub extern "system" fn Java_org_keymy_ime_RustBridge_nativeGetSuggestions<'local>(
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
pub extern "system" fn Java_org_keymy_ime_RustBridge_nativeSwitchLayout<'local>(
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
pub extern "system" fn Java_org_keymy_ime_RustBridge_nativeCommit<'local>(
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
pub extern "system" fn Java_org_keymy_ime_RustBridge_nativeReset<'local>(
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

/// Scores glide/swipe touch coordinates `(xs, ys)` in normalized `[0..1]` space
/// against the offline Bangla dictionary and phonetic engine.
#[no_mangle]
pub extern "system" fn Java_org_keymy_ime_RustBridge_nativeProcessGlidePath<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
    xs: JFloatArray<'local>,
    ys: JFloatArray<'local>,
) -> jobjectArray {
    unowned_env
        .with_env(|env| -> jni::errors::Result<jobjectArray> {
            let x_len = xs.len(env)?;
            let y_len = ys.len(env)?;
            let n = x_len.min(y_len);
            let mut x_buf = vec![0.0f32; n];
            let mut y_buf = vec![0.0f32; n];
            if n > 0 {
                xs.get_region(env, 0, &mut x_buf)?;
                ys.get_region(env, 0, &mut y_buf)?;
            }
            let points: Vec<(f32, f32)> = x_buf.into_iter().zip(y_buf).collect();
            let words: Vec<String> = {
                let guard = session_mutex().lock().unwrap_or_else(|e| e.into_inner());
                let phonetic = PhoneticEngine::bundled()
                    .unwrap_or_else(|_| PhoneticEngine::from_json("{}").unwrap());
                GlideTypingEngine::qwerty_default()
                    .decode_path(&points, &phonetic, guard.suggestion_engine(), 6)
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

/// Returns the UTF-16 code-unit length of the trailing grapheme cluster before the cursor
/// so Kotlin `InputConnection.deleteSurroundingText(len, 0)` deletes whole Bangla conjuncts.
#[no_mangle]
pub extern "system" fn Java_org_keymy_ime_RustBridge_nativeSmartBackspaceCommitted<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
    text_before_cursor: JString<'local>,
) -> jint {
    unowned_env
        .with_env(|env| -> jni::errors::Result<jint> {
            let before = text_before_cursor.try_to_string(env)?;
            let utf16_len = KeyMySession::smart_backspace_committed_utf16(&before);
            Ok(utf16_len as jint)
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Converts horizontal spacebar drag delta (px) into discrete cursor steps (`-N..+N`).
#[no_mangle]
pub extern "system" fn Java_org_keymy_ime_RustBridge_nativeSpacebarDragStep<'local>(
    _env: EnvUnowned<'local>,
    _class: JClass<'local>,
    delta_x_px: jfloat,
    threshold_px: jfloat,
) -> jint {
    if threshold_px <= 0.0 {
        return 0;
    }
    (delta_x_px / threshold_px).trunc() as jint
}

/// Predicts up to 5 next words using offline Bangla bigrams and local user frequencies.
#[no_mangle]
pub extern "system" fn Java_org_keymy_ime_RustBridge_nativePredictNextWords<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jobjectArray {
    unowned_env
        .with_env(|env| -> jni::errors::Result<jobjectArray> {
            let words: Vec<String> = {
                let guard = session_mutex().lock().unwrap_or_else(|e| e.into_inner());
                guard
                    .predict_next_words(5)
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

/// Registers an offline text expansion macro in the active Rust session.
#[no_mangle]
pub extern "system" fn Java_org_keymy_ime_RustBridge_nativeAddMacro<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
    trigger: JString<'local>,
    expansion: JString<'local>,
) -> jboolean {
    unowned_env
        .with_env(|env| -> jni::errors::Result<jboolean> {
            let trig = trigger.try_to_string(env)?;
            let exp = expansion.try_to_string(env)?;
            let mut guard = session_mutex().lock().unwrap_or_else(|e| e.into_inner());
            let ok = guard.macro_engine_mut().add_macro(trig, exp, None).is_ok();
            Ok(if ok { JNI_TRUE } else { JNI_FALSE })
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Exports local learned vocabulary & bigram frequencies as JSON for SQLite/SharedPreferences storage.
#[no_mangle]
pub extern "system" fn Java_org_keymy_ime_RustBridge_nativeExportVocabJson<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
) -> jstring {
    unowned_env
        .with_env(|env| -> jni::errors::Result<jstring> {
            let json = {
                let guard = session_mutex().lock().unwrap_or_else(|e| e.into_inner());
                guard.export_user_vocab_json().unwrap_or_else(|_| "{}".to_string())
            };
            Ok(JString::from_str(env, &json)?.into_raw())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Imports locally persisted vocabulary JSON into the active Rust session.
#[no_mangle]
pub extern "system" fn Java_org_keymy_ime_RustBridge_nativeImportVocabJson<'local>(
    mut unowned_env: EnvUnowned<'local>,
    _class: JClass<'local>,
    vocab_json: JString<'local>,
) -> jboolean {
    unowned_env
        .with_env(|env| -> jni::errors::Result<jboolean> {
            let json = vocab_json.try_to_string(env)?;
            let mut guard = session_mutex().lock().unwrap_or_else(|e| e.into_inner());
            let ok = guard.import_user_vocab_json(&json).is_ok();
            Ok(if ok { JNI_TRUE } else { JNI_FALSE })
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}
