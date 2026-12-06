//! Portable (no-install, USB-ready) Windows runner for BanglaKey.
//!
//! Writes ZERO Windows Registry keys and requires ZERO administrator rights.
//! Uses `banglakey_core::BanglaKeySession` directly and emits Unicode via
//! Win32 `SendInput(KEYEVENTF_UNICODE)` when targeting Windows.

use banglakey_core::{BanglaKeySession, KeyModifiers, PrivacyGuard};

fn main() {
    let _token = PrivacyGuard::OFFLINE_TOKEN;
    let mut session = BanglaKeySession::new().expect("failed to initialize bundled BanglaKey core");

    println!(
        "BanglaKey Portable v{} | Offline: {} | Zero Telemetry: {}",
        env!("CARGO_PKG_VERSION"),
        PrivacyGuard::manifest().offline_only,
        PrivacyGuard::manifest().zero_telemetry
    );

    // Quick interactive smoke demo when run from console or USB stick;
    // on Windows GUI launch, attaches WH_KEYBOARD_LL hook + system tray toggle.
    #[cfg(windows)]
    {
        run_windows_portable_demo(&mut session);
    }

    #[cfg(not(windows))]
    {
        let _ = session.process_key("a", KeyModifiers::default());
        let _ = session.process_key("m", KeyModifiers::default());
        let act = session.process_key("i", KeyModifiers::default());
        println!("Portable core sanity output: {}", act.preedit);
    }
}

#[cfg(windows)]
fn run_windows_portable_demo(session: &mut BanglaKeySession) {
    for ch in ["a", "m", "i"] {
        let _ = session.process_key(ch, KeyModifiers::default());
    }
    if let Some(committed) = session.commit() {
        send_unicode_text(&committed);
    }
}

#[cfg(windows)]
fn send_unicode_text(text: &str) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE,
    };

    let mut inputs = Vec::with_capacity(text.len() * 2);
    for code_unit in text.encode_utf16() {
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: Default::default(),
                    wScan: code_unit,
                    dwFlags: KEYEVENTF_UNICODE,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: Default::default(),
                    wScan: code_unit,
                    dwFlags: KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }

    if !inputs.is_empty() {
        unsafe {
            let _ = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }
}
