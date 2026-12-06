//! Portable (zero-install, USB-ready) native Windows application for KeyMy.
//!
//! Inspired by Avro Keyboard 5.6.0 Portable, rewritten in pure Rust for
//! minimal RAM/CPU footprint:
//! - Launches natively as a Windows GUI app (zero console window) with a
//!   draggable Avro-style floating top bar + system tray icon.
//! - Writes ZERO Windows Registry keys and requires ZERO administrator rights.
//! - Zero network calls, zero telemetry, zero AI training, zero WebViews.

#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg(windows)]
mod candidate_window;

use keymy_core::{
    bijoy_to_unicode, unicode_to_bijoy, KeyMySession, KeyModifiers, PrivacyGuard, SpellChecker,
    SuggestionEngine,
};

fn main() {
    let _token = PrivacyGuard::OFFLINE_TOKEN;

    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        #[cfg(windows)]
        unsafe {
            use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
        if handle_cli_args(&args) {
            return;
        }
    }

    #[cfg(windows)]
    {
        win_portable::run_portable_tray_ime();
    }

    #[cfg(not(windows))]
    {
        let mut session = KeyMySession::new().expect("failed to initialize bundled keyAmar core");
        for ch in ["a", "m", "i"] {
            let _ = session.process_key(ch, KeyModifiers::default());
        }
        println!(
            "keyAmar Portable v{} | Offline: {} | Zero Telemetry: {} | Sample: {}",
            env!("CARGO_PKG_VERSION"),
            PrivacyGuard::manifest().offline_only,
            PrivacyGuard::manifest().zero_telemetry,
            session.current_preedit()
        );
    }
}

fn handle_cli_args(args: &[String]) -> bool {
    if args.iter().any(|a| a == "--version" || a == "-v") {
        println!(
            "keymy-portable {} (offline-only, zero-registry)",
            env!("CARGO_PKG_VERSION")
        );
        return true;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "keymy-portable {} — Ultra-lightweight Rust Bangla Portable IME\n\n\
             Launch with no arguments on Windows to run natively with the floating top bar & tray icon (F12 toggles Bangla/English).\n\n\
             CLI Utilities (100% offline):\n  \
               --check                     Verify offline privacy guarantees & bundled engine\n  \
               --unicode-to-bijoy <text>   Convert Unicode Bangla to Bijoy ANSI\n  \
               --bijoy-to-unicode <text>   Convert Bijoy ANSI to Unicode Bangla\n  \
               --spellcheck <text>         Check Bangla spelling offline\n  \
               --version                   Print version\n",
            env!("CARGO_PKG_VERSION")
        );
        return true;
    }
    if args.iter().any(|a| a == "--check") {
        let mut session = KeyMySession::new().expect("failed to initialize bundled keyAmar core");
        for ch in ["a", "m", "i"] {
            let _ = session.process_key(ch, KeyModifiers::default());
        }
        println!(
            "OK | offline={} | zero_telemetry={} | zero_network={} | sample={}",
            PrivacyGuard::manifest().offline_only,
            PrivacyGuard::manifest().zero_telemetry,
            PrivacyGuard::manifest().zero_network_deps,
            session.current_preedit()
        );
        return true;
    }
    if let Some(pos) = args.iter().position(|a| a == "--unicode-to-bijoy") {
        let input = args[pos + 1..].join(" ");
        println!("{}", unicode_to_bijoy(&input));
        return true;
    }
    if let Some(pos) = args.iter().position(|a| a == "--bijoy-to-unicode") {
        let input = args[pos + 1..].join(" ");
        println!("{}", bijoy_to_unicode(&input));
        return true;
    }
    if let Some(pos) = args.iter().position(|a| a == "--spellcheck") {
        let input = args[pos + 1..].join(" ");
        let dict = SuggestionEngine::bundled().expect("bundled dict");
        let checker = SpellChecker::new(&dict);
        let issues = checker.check_text(&input, 5);
        if issues.is_empty() {
            println!("No spelling issues found.");
        } else {
            for issue in issues {
                println!(
                    "Misspelled '{}' -> suggestions: {}",
                    issue.word,
                    issue.suggestions.join(", ")
                );
            }
        }
        return true;
    }
    false
}

#[cfg(windows)]
mod win_portable {
    use super::candidate_window::CandidateWindow;
    use keymy_core::{
        bijoy_to_unicode, unicode_to_bijoy, KeyAction, KeyMySession, KeyModifiers, SpellChecker,
    };
    use std::cell::RefCell;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{
        COLORREF, HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
    };
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
        CreateRoundRectRgn, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint,
        FillRect, InvalidateRect, RoundRect, SelectObject, SetBkMode, SetTextColor, SetWindowRgn,
        CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER,
        DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FF_SWISS, FW_BOLD, FW_SEMIBOLD, HFONT,
        OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
    };
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyState, SendInput, ToUnicode, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
        KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_BACK, VK_CAPITAL, VK_CONTROL,
        VK_ESCAPE, VK_F12, VK_MENU, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB,
    };
    use windows::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
        NOTIFYICONDATAW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CallNextHookEx, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW,
        DefWindowProcW, DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, DrawIconEx,
        GetCursorPos, GetMessageW, GetSystemMetrics, KillTimer, LoadIconW, MessageBoxW,
        PostQuitMessage, RegisterClassExW, SetForegroundWindow, SetTimer, SetWindowPos,
        SetWindowsHookExW, ShowWindow, TrackPopupMenu, TranslateMessage, UnhookWindowsHookEx,
        DI_NORMAL, HHOOK, HICON, HWND_TOPMOST, IDI_APPLICATION, KBDLLHOOKSTRUCT, LLKHF_INJECTED,
        LR_DEFAULTCOLOR, MA_NOACTIVATE, MB_ICONINFORMATION, MB_OK, MF_CHECKED, MF_SEPARATOR,
        MF_STRING, MF_UNCHECKED, MSG, SM_CXSCREEN, SWP_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE,
        TPM_BOTTOMALIGN, TPM_RIGHTBUTTON, WH_KEYBOARD_LL, WM_COMMAND, WM_DESTROY, WM_KEYDOWN,
        WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_PAINT, WM_RBUTTONUP,
        WM_SYSKEYDOWN, WM_TIMER, WM_USER, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        WS_EX_TOPMOST, WS_POPUP,
    };

    const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/keyamar-icon-64.png");
    const TRAY_CLASS: PCWSTR = w!("KeyMyPortableTrayWindow");
    const BAR_CLASS: PCWSTR = w!("KeyMyPortableDynamicIsland");
    const WM_TRAY_ICON: u32 = WM_USER + 42;
    const TRAY_ICON_ID: u32 = 1;
    const ISLAND_TIMER_ID: usize = 1;
    const CF_UNICODETEXT_ID: u32 = 13;

    const PEEK_WIDTH: i32 = 160;
    const PEEK_HEIGHT: i32 = 12;
    const COMPACT_WIDTH: i32 = 318;
    const COMPACT_HEIGHT: i32 = 38;
    const EXPANDED_WIDTH: i32 = 560;
    const EXPANDED_HEIGHT: i32 = 154;

    const IDM_TOGGLE_BAR: usize = 1000;
    const IDM_TOGGLE_BANGLA: usize = 1001;
    const IDM_LAYOUT_AVRO: usize = 1002;
    const IDM_LAYOUT_BIJOY: usize = 1003;
    const IDM_LAYOUT_PROBHAT: usize = 1004;
    const IDM_LAYOUT_NATIONAL: usize = 1005;
    const IDM_LAYOUT_UNIJOY: usize = 1006;
    const IDM_TOGGLE_PREVIEW: usize = 1010;
    const IDM_TOGGLE_AUTOCORRECT: usize = 1011;
    const IDM_TOGGLE_ASCII_DIGITS: usize = 1012;
    const IDM_TOGGLE_DARK: usize = 1013;
    const IDM_TOGGLE_BIJOY_ANSI: usize = 1014;
    const IDM_TOGGLE_AUTOHIDE: usize = 1015;
    const IDM_CLIP_UNI_TO_BIJOY: usize = 1020;
    const IDM_CLIP_BIJOY_TO_UNI: usize = 1021;
    const IDM_CLIP_SPELLCHECK: usize = 1022;
    const IDM_EXIT: usize = 1099;

    struct IslandButton {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        cmd: usize,
        label: String,
        active: bool,
    }

    struct PortableState {
        session: KeyMySession,
        bangla_active: bool,
        dark_theme: bool,
        auto_hide: bool,
        bar_visible: bool,
        expand_progress: f32,
        target_expand: f32,
        visibility_progress: f32,
        unhover_ticks: u8,
        cur_w: i32,
        cur_h: i32,
        cur_y: i32,
        displayed_utf16_len: usize,
        candidate_win: CandidateWindow,
        app_icon: HICON,
        tray_hwnd: Option<HWND>,
        bar_hwnd: Option<HWND>,
        hook: Option<HHOOK>,
    }

    thread_local! {
        static STATE: RefCell<Option<PortableState>> = const { RefCell::new(None) };
    }

    pub fn run_portable_tray_ime() {
        unsafe {
            let hinstance = GetModuleHandleW(None).unwrap_or_default();
            let tray_wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(tray_wnd_proc),
                hInstance: hinstance.into(),
                lpszClassName: TRAY_CLASS,
                ..Default::default()
            };
            let _ = RegisterClassExW(&tray_wc);

            let bar_wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(bar_wnd_proc),
                hInstance: hinstance.into(),
                lpszClassName: BAR_CLASS,
                ..Default::default()
            };
            let _ = RegisterClassExW(&bar_wc);

            let Ok(tray_hwnd) = CreateWindowExW(
                Default::default(),
                TRAY_CLASS,
                w!("keyAmar Portable"),
                Default::default(),
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinstance.into()),
                None,
            ) else {
                return;
            };

            let app_icon = CreateIconFromResourceEx(
                APP_ICON_PNG,
                true,
                0x0003_0000,
                32,
                32,
                LR_DEFAULTCOLOR,
            )
            .unwrap_or_else(|_| LoadIconW(None, IDI_APPLICATION).unwrap_or_default());

            let screen_w = GetSystemMetrics(SM_CXSCREEN).max(640);
            let bar_x = (screen_w - COMPACT_WIDTH) / 2;
            let bar_hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                BAR_CLASS,
                w!("keyAmar Dynamic Island"),
                WS_POPUP,
                bar_x,
                6,
                COMPACT_WIDTH,
                COMPACT_HEIGHT,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
            .ok();

            if let Some(bh) = bar_hwnd {
                let rgn = CreateRoundRectRgn(0, 0, COMPACT_WIDTH + 1, COMPACT_HEIGHT + 1, 22, 22);
                let _ = SetWindowRgn(bh, Some(rgn), false);
                let _ = SetTimer(Some(bh), ISLAND_TIMER_ID, 16, None);
            }

            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), None, 0).ok();

            let session = KeyMySession::new().expect("bundled keyAmar core valid");
            STATE.with(|cell| {
                *cell.borrow_mut() = Some(PortableState {
                    session,
                    bangla_active: true,
                    dark_theme: true,
                    auto_hide: false,
                    bar_visible: bar_hwnd.is_some(),
                    expand_progress: 0.0,
                    target_expand: 0.0,
                    visibility_progress: 1.0,
                    unhover_ticks: 0,
                    cur_w: COMPACT_WIDTH,
                    cur_h: COMPACT_HEIGHT,
                    cur_y: 6,
                    displayed_utf16_len: 0,
                    candidate_win: {
                        let mut cw = CandidateWindow::new();
                        cw.set_dark_theme(true);
                        cw
                    },
                    app_icon,
                    tray_hwnd: Some(tray_hwnd),
                    bar_hwnd,
                    hook,
                });
            });

            if let Some(bh) = bar_hwnd {
                let _ = ShowWindow(bh, SW_SHOWNOACTIVATE);
                let _ = InvalidateRect(Some(bh), None, false);
            }
            add_or_update_tray_icon(tray_hwnd, true, "avro-phonetic", true, app_icon);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            STATE.with(|cell| {
                if let Some(mut st) = cell.borrow_mut().take() {
                    if let Some(h) = st.hook.take() {
                        let _ = UnhookWindowsHookEx(h);
                    }
                    if let Some(bh) = st.bar_hwnd.take() {
                        let _ = KillTimer(Some(bh), ISLAND_TIMER_ID);
                        let _ = DestroyWindow(bh);
                    }
                    if !st.app_icon.is_invalid() {
                        let _ = DestroyIcon(st.app_icon);
                    }
                    st.candidate_win.hide();
                }
            });
            remove_tray_icon(tray_hwnd);
        }
    }

    fn build_tip(bangla_active: bool, layout_id: &str) -> [u16; 128] {
        let mut tip = [0u16; 128];
        let text = if bangla_active {
            format!("keyAmar Portable [Bangla: {layout_id}] — F12 to switch")
        } else {
            "keyAmar Portable [English] — F12 for Bangla".to_string()
        };
        for (dst, src) in tip.iter_mut().zip(text.encode_utf16().take(127)) {
            *dst = src;
        }
        tip
    }

    unsafe fn add_or_update_tray_icon(
        hwnd: HWND,
        add: bool,
        layout_id: &str,
        bangla_active: bool,
        icon: HICON,
    ) {
        let h_icon = if icon.is_invalid() {
            LoadIconW(None, IDI_APPLICATION).unwrap_or_default()
        } else {
            icon
        };
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY_ICON,
            hIcon: h_icon,
            szTip: build_tip(bangla_active, layout_id),
            ..Default::default()
        };
        let msg = if add { NIM_ADD } else { NIM_MODIFY };
        let _ = Shell_NotifyIconW(msg, &nid);
    }

    unsafe fn remove_tray_icon(hwnd: HWND) {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            ..Default::default()
        };
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }

    fn repaint_bar() {
        STATE.with(|cell| {
            if let Some(st) = cell.borrow().as_ref() {
                if let Some(bh) = st.bar_hwnd {
                    unsafe {
                        let _ = InvalidateRect(Some(bh), None, true);
                    }
                }
            }
        });
    }

    fn toggle_top_bar() {
        STATE.with(|cell| {
            if let Some(st) = cell.borrow_mut().as_mut() {
                st.bar_visible = !st.bar_visible;
                if let Some(bh) = st.bar_hwnd {
                    unsafe {
                        let _ = ShowWindow(
                            bh,
                            if st.bar_visible {
                                SW_SHOWNOACTIVATE
                            } else {
                                SW_HIDE
                            },
                        );
                    }
                }
            }
        });
    }

    fn build_expanded_buttons(st: &PortableState) -> Vec<IslandButton> {
        let cfg = st.session.config();
        let layout = st.session.active_layout_id();
        vec![
            // Row 1: Primary controls
            IslandButton {
                left: 204,
                top: 8,
                right: 292,
                bottom: 34,
                cmd: IDM_TOGGLE_BANGLA,
                label: if st.bangla_active { "Bangla ON" } else { "English" }.to_string(),
                active: st.bangla_active,
            },
            IslandButton {
                left: 298,
                top: 8,
                right: 408,
                bottom: 34,
                cmd: IDM_TOGGLE_AUTOHIDE,
                label: if st.auto_hide { "Auto-Hide: ON" } else { "Auto-Hide: OFF" }.to_string(),
                active: st.auto_hide,
            },
            IslandButton {
                left: 414,
                top: 8,
                right: 500,
                bottom: 34,
                cmd: IDM_TOGGLE_DARK,
                label: if st.dark_theme { "Dark UI" } else { "Light UI" }.to_string(),
                active: false,
            },
            IslandButton {
                left: 506,
                top: 8,
                right: 546,
                bottom: 34,
                cmd: IDM_TOGGLE_BAR,
                label: "–".to_string(),
                active: false,
            },
            // Row 2: All keyAmar Layouts + Bijoy ANSI
            IslandButton {
                left: 14,
                top: 42,
                right: 100,
                bottom: 70,
                cmd: IDM_LAYOUT_AVRO,
                label: "অভ্র Avro".to_string(),
                active: layout == "avro-phonetic" && !cfg.bijoy_ansi_output,
            },
            IslandButton {
                left: 106,
                top: 42,
                right: 192,
                bottom: 70,
                cmd: IDM_LAYOUT_BIJOY,
                label: "বিজয় Uni".to_string(),
                active: layout == "bijoy-classic" && !cfg.bijoy_ansi_output,
            },
            IslandButton {
                left: 198,
                top: 42,
                right: 292,
                bottom: 70,
                cmd: IDM_TOGGLE_BIJOY_ANSI,
                label: "বিজয় ANSI".to_string(),
                active: cfg.bijoy_ansi_output,
            },
            IslandButton {
                left: 298,
                top: 42,
                right: 382,
                bottom: 70,
                cmd: IDM_LAYOUT_UNIJOY,
                label: "ইউনিজয়".to_string(),
                active: layout == "unijoy" && !cfg.bijoy_ansi_output,
            },
            IslandButton {
                left: 388,
                top: 42,
                right: 464,
                bottom: 70,
                cmd: IDM_LAYOUT_PROBHAT,
                label: "প্রভাত".to_string(),
                active: layout == "probhat" && !cfg.bijoy_ansi_output,
            },
            IslandButton {
                left: 470,
                top: 42,
                right: 546,
                bottom: 70,
                cmd: IDM_LAYOUT_NATIONAL,
                label: "জাতীয়".to_string(),
                active: layout == "national-jatiya" && !cfg.bijoy_ansi_output,
            },
            // Row 3: keyAmar Toggles & Offline Tools
            IslandButton {
                left: 14,
                top: 78,
                right: 112,
                bottom: 106,
                cmd: IDM_TOGGLE_PREVIEW,
                label: if cfg.preview_enabled { "Preview: ON" } else { "Preview: OFF" }.to_string(),
                active: cfg.preview_enabled,
            },
            IslandButton {
                left: 118,
                top: 78,
                right: 222,
                bottom: 106,
                cmd: IDM_TOGGLE_AUTOCORRECT,
                label: if cfg.autocorrect_enabled { "Autocorrect" } else { "Auto: OFF" }.to_string(),
                active: cfg.autocorrect_enabled,
            },
            IslandButton {
                left: 228,
                top: 78,
                right: 312,
                bottom: 106,
                cmd: IDM_TOGGLE_ASCII_DIGITS,
                label: if cfg.ascii_digits { "Digits: 0-9" } else { "Digits: ০-৯" }.to_string(),
                active: cfg.ascii_digits,
            },
            IslandButton {
                left: 318,
                top: 78,
                right: 400,
                bottom: 106,
                cmd: IDM_CLIP_UNI_TO_BIJOY,
                label: "Uni→Bijoy".to_string(),
                active: false,
            },
            IslandButton {
                left: 406,
                top: 78,
                right: 486,
                bottom: 106,
                cmd: IDM_CLIP_BIJOY_TO_UNI,
                label: "Bijoy→Uni".to_string(),
                active: false,
            },
            IslandButton {
                left: 492,
                top: 78,
                right: 546,
                bottom: 106,
                cmd: IDM_CLIP_SPELLCHECK,
                label: "Spell".to_string(),
                active: false,
            },
        ]
    }

    unsafe fn step_island_animation(hwnd: HWND) {
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let screen_w = GetSystemMetrics(SM_CXSCREEN).max(640);
        let center_x = screen_w / 2;

        let mut changed = false;
        let mut new_rect = (0, 0, 0, 0, 22);

        STATE.with(|cell| {
            let mut borrow = cell.borrow_mut();
            let Some(st) = borrow.as_mut() else {
                return;
            };
            if !st.bar_visible {
                return;
            }

            let is_expanded_area = st.expand_progress > 0.15;
            let in_hover_zone = if is_expanded_area {
                pt.x >= center_x - EXPANDED_WIDTH / 2 - 18
                    && pt.x <= center_x + EXPANDED_WIDTH / 2 + 18
                    && pt.y >= 0
                    && pt.y <= 6 + EXPANDED_HEIGHT + 18
            } else if st.auto_hide {
                pt.x >= center_x - 170 && pt.x <= center_x + 170 && pt.y >= 0 && pt.y <= 22
            } else {
                pt.x >= center_x - COMPACT_WIDTH / 2 - 10
                    && pt.x <= center_x + COMPACT_WIDTH / 2 + 10
                    && pt.y >= 0
                    && pt.y <= 6 + COMPACT_HEIGHT + 10
            };

            if in_hover_zone {
                st.unhover_ticks = 0;
                st.target_expand = 1.0;
            } else if st.target_expand > 0.5 {
                st.unhover_ticks = st.unhover_ticks.saturating_add(1);
                if st.unhover_ticks > 18 {
                    st.target_expand = 0.0;
                }
            }

            let target_vis = if st.auto_hide && st.target_expand < 0.5 {
                0.0
            } else {
                1.0
            };

            let prev_exp = st.expand_progress;
            let prev_vis = st.visibility_progress;

            st.expand_progress += (st.target_expand - st.expand_progress) * 0.24;
            if (st.target_expand - st.expand_progress).abs() < 0.015 {
                st.expand_progress = st.target_expand;
            }

            st.visibility_progress += (target_vis - st.visibility_progress) * 0.24;
            if (target_vis - st.visibility_progress).abs() < 0.015 {
                st.visibility_progress = target_vis;
            }

            let base_w = PEEK_WIDTH as f32 + (COMPACT_WIDTH - PEEK_WIDTH) as f32 * st.visibility_progress;
            let base_h = PEEK_HEIGHT as f32 + (COMPACT_HEIGHT - PEEK_HEIGHT) as f32 * st.visibility_progress;
            let base_y = 6.0 * st.visibility_progress;

            let w = (base_w + (EXPANDED_WIDTH as f32 - base_w) * st.expand_progress).round() as i32;
            let h = (base_h + (EXPANDED_HEIGHT as f32 - base_h) * st.expand_progress).round() as i32;
            let y = (base_y + (6.0 - base_y) * st.expand_progress).round() as i32;
            let radius = (12.0 + 10.0 * st.visibility_progress + 4.0 * st.expand_progress).round() as i32;

            if w != st.cur_w
                || h != st.cur_h
                || y != st.cur_y
                || (st.expand_progress - prev_exp).abs() > 0.001
                || (st.visibility_progress - prev_vis).abs() > 0.001
            {
                st.cur_w = w;
                st.cur_h = h;
                st.cur_y = y;
                changed = true;
                new_rect = (center_x - w / 2, y, w, h, radius);
            }
        });

        if changed {
            let (x, y, w, h, radius) = new_rect;
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
            let rgn = CreateRoundRectRgn(0, 0, w + 1, h + 1, radius, radius);
            let _ = SetWindowRgn(hwnd, Some(rgn), true);
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
    }

    unsafe extern "system" fn bar_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_TIMER => {
                if wparam.0 == ISLAND_TIMER_ID {
                    step_island_animation(hwnd);
                }
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let clicked_cmd = STATE.with(|cell| {
                    let borrow = cell.borrow();
                    let st = borrow.as_ref()?;
                    if st.expand_progress > 0.7 {
                        for b in build_expanded_buttons(st) {
                            if x >= b.left && x <= b.right && y >= b.top && y <= b.bottom {
                                return Some(b.cmd);
                            }
                        }
                        None
                    } else {
                        Some(IDM_TOGGLE_BANGLA)
                    }
                });
                if let Some(cmd) = clicked_cmd {
                    let tray = STATE.with(|c| c.borrow().as_ref().and_then(|s| s.tray_hwnd));
                    if let Some(th) = tray {
                        handle_menu_command(th, cmd);
                    }
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => LRESULT(0),
            WM_RBUTTONUP => {
                let tray = STATE.with(|c| c.borrow().as_ref().and_then(|s| s.tray_hwnd));
                if let Some(th) = tray {
                    show_tray_menu(th);
                }
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let screen_hdc = BeginPaint(hwnd, &mut ps);
                STATE.with(|cell| {
                    let borrow = cell.borrow();
                    let Some(st) = borrow.as_ref() else {
                        return;
                    };
                    let w = st.cur_w.max(1);
                    let h = st.cur_h.max(1);

                    // Double-buffered GDI paint for zero flicker during 60 FPS animations.
                    let mem_dc = CreateCompatibleDC(Some(screen_hdc));
                    let mem_bmp = CreateCompatibleBitmap(screen_hdc, w, h);
                    let old_bmp = SelectObject(mem_dc, mem_bmp.into());

                    let (bg, border_col, card_bg, active_bg, fg, muted_fg, active_fg) =
                        if st.dark_theme {
                            (
                                COLORREF(0x001B_1510), // Deep obsidian dynamic island
                                COLORREF(0x0047_392D),
                                COLORREF(0x002B_241E),
                                COLORREF(0x004A_A316), // Emerald Bangla accent
                                COLORREF(0x00FA_F8F5),
                                COLORREF(0x00B8_ADA3),
                                COLORREF(0x00FF_FFFF),
                            )
                        } else {
                            (
                                COLORREF(0x00FA_F8F6),
                                COLORREF(0x00D6_CEC4),
                                COLORREF(0x00ED_E9E4),
                                COLORREF(0x002E_7D32),
                                COLORREF(0x001E_1B18),
                                COLORREF(0x0066_5F58),
                                COLORREF(0x00FF_FFFF),
                            )
                        };

                    let outer_rc = RECT {
                        left: 0,
                        top: 0,
                        right: w,
                        bottom: h,
                    };
                    let bg_brush = CreateSolidBrush(bg);
                    FillRect(mem_dc, &outer_rc, bg_brush);
                    let border_pen = CreatePen(PS_SOLID, 1, border_col);
                    let old_pen = SelectObject(mem_dc, border_pen.into());
                    let old_brush = SelectObject(mem_dc, bg_brush.into());
                    let _ = RoundRect(mem_dc, 0, 0, w, h, 24, 24);
                    SelectObject(mem_dc, old_brush);
                    SelectObject(mem_dc, old_pen);
                    let _ = DeleteObject(border_pen.into());
                    let _ = DeleteObject(bg_brush.into());

                    let font_bold: HFONT = CreateFontW(
                        15,
                        0,
                        0,
                        0,
                        FW_BOLD.0 as i32,
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET,
                        OUT_DEFAULT_PRECIS,
                        CLIP_DEFAULT_PRECIS,
                        CLEARTYPE_QUALITY,
                        (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
                        w!("Segoe UI"),
                    );
                    let font_sm: HFONT = CreateFontW(
                        13,
                        0,
                        0,
                        0,
                        FW_SEMIBOLD.0 as i32,
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET,
                        OUT_DEFAULT_PRECIS,
                        CLIP_DEFAULT_PRECIS,
                        CLEARTYPE_QUALITY,
                        (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
                        w!("Segoe UI"),
                    );
                    let old_font = SelectObject(mem_dc, font_bold.into());
                    SetBkMode(mem_dc, TRANSPARENT);

                    let draw_pill = |left: i32,
                                     top: i32,
                                     right: i32,
                                     bottom: i32,
                                     fill: COLORREF,
                                     txt_col: COLORREF,
                                     label: &str| {
                        let br = CreateSolidBrush(fill);
                        let pen = CreatePen(PS_SOLID, 1, border_col);
                        let p0 = SelectObject(mem_dc, pen.into());
                        let b0 = SelectObject(mem_dc, br.into());
                        let _ = RoundRect(mem_dc, left, top, right, bottom, 12, 12);
                        SelectObject(mem_dc, b0);
                        SelectObject(mem_dc, p0);
                        let _ = DeleteObject(pen.into());
                        let _ = DeleteObject(br.into());
                        let mut rc = RECT {
                            left: left + 3,
                            top,
                            right: right - 3,
                            bottom,
                        };
                        SetTextColor(mem_dc, txt_col);
                        let mut wtxt: Vec<u16> = label.encode_utf16().collect();
                        let _ = DrawTextW(
                            mem_dc,
                            &mut wtxt,
                            &mut rc,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                        );
                    };

                    if st.expand_progress > 0.65 {
                        // Expanded Interactive Dynamic Island
                        if !st.app_icon.is_invalid() {
                            let _ = DrawIconEx(
                                mem_dc,
                                14,
                                10,
                                st.app_icon,
                                22,
                                22,
                                0,
                                None,
                                DI_NORMAL,
                            );
                        }
                        SetTextColor(mem_dc, fg);
                        let mut title_rc = RECT {
                            left: 42,
                            top: 8,
                            right: 198,
                            bottom: 34,
                        };
                        let mut title_w: Vec<u16> =
                            "keyAmar • Bangla Vasha".encode_utf16().collect();
                        let _ = DrawTextW(
                            mem_dc,
                            &mut title_w,
                            &mut title_rc,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                        );

                        SelectObject(mem_dc, font_sm.into());
                        for btn in build_expanded_buttons(st) {
                            let fill = if btn.active { active_bg } else { card_bg };
                            let tcol = if btn.active { active_fg } else { fg };
                            draw_pill(
                                btn.left,
                                btn.top,
                                btn.right,
                                btn.bottom,
                                fill,
                                tcol,
                                &btn.label,
                            );
                        }

                        // Row 4: Live session stats & shortcuts
                        let stats = st.session.stats();
                        let status_line = format!(
                            "Words: {}  |  Bangla chars: {}  |  Autocorrects: {}   •   F12 / Ctrl+Alt+B • Ctrl+Alt+V ANSI",
                            stats.words_committed,
                            stats.bangla_chars_committed,
                            stats.autocorrects_applied
                        );
                        draw_pill(14, 114, 546, 142, card_bg, muted_fg, &status_line);
                    } else if st.visibility_progress > 0.5 && h >= 26 {
                        // Compact Pinned Dynamic Island Pill
                        if !st.app_icon.is_invalid() {
                            let _ = DrawIconEx(
                                mem_dc,
                                10,
                                (h - 22) / 2,
                                st.app_icon,
                                22,
                                22,
                                0,
                                None,
                                DI_NORMAL,
                            );
                        }
                        SetTextColor(mem_dc, fg);
                        let mut brand_rc = RECT {
                            left: 36,
                            top: 4,
                            right: 112,
                            bottom: h - 4,
                        };
                        let mut brand_w: Vec<u16> = "keyAmar".encode_utf16().collect();
                        let _ = DrawTextW(
                            mem_dc,
                            &mut brand_w,
                            &mut brand_rc,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                        );

                        let mode_label = if st.bangla_active {
                            if st.session.config().bijoy_ansi_output {
                                "বিজয় ANSI"
                            } else {
                                match st.session.active_layout_id() {
                                    "bijoy-classic" => "বিজয় • BN",
                                    "unijoy" => "ইউনিজয় • BN",
                                    "probhat" => "প্রভাত • BN",
                                    "national-jatiya" => "জাতীয় • BN",
                                    _ => "অভ্র • BN",
                                }
                            }
                        } else {
                            "English • EN"
                        };
                        SelectObject(mem_dc, font_sm.into());
                        let mode_fill = if st.bangla_active { active_bg } else { card_bg };
                        let mode_fg = if st.bangla_active { active_fg } else { fg };
                        draw_pill(116, 6, 236, h - 6, mode_fill, mode_fg, mode_label);
                        draw_pill(242, 6, w - 10, h - 6, card_bg, muted_fg, "Hover ▾");
                    } else {
                        // Auto-Hide Top Notch Indicator
                        let pill_col = if st.bangla_active { active_bg } else { border_col };
                        let dot_br = CreateSolidBrush(pill_col);
                        let dot_rc = RECT {
                            left: w / 2 - 28,
                            top: (h - 4).max(2) / 2,
                            right: w / 2 + 28,
                            bottom: (h + 4).min(h - 2),
                        };
                        FillRect(mem_dc, &dot_rc, dot_br);
                        let _ = DeleteObject(dot_br.into());
                    }

                    SelectObject(mem_dc, old_font);
                    let _ = DeleteObject(font_bold.into());
                    let _ = DeleteObject(font_sm.into());

                    let _ = BitBlt(screen_hdc, 0, 0, w, h, Some(mem_dc), 0, 0, SRCCOPY);
                    SelectObject(mem_dc, old_bmp);
                    let _ = DeleteObject(mem_bmp.into());
                    let _ = DeleteDC(mem_dc);
                });
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_TRAY_ICON => {
                let event = (lparam.0 as u32) & 0xFFFF;
                if event == WM_RBUTTONUP {
                    show_tray_menu(hwnd);
                } else if event == WM_LBUTTONDBLCLK {
                    toggle_top_bar();
                }
                LRESULT(0)
            }
            WM_COMMAND => {
                handle_menu_command(hwnd, wparam.0 & 0xFFFF);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe fn show_tray_menu(hwnd: HWND) {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        STATE.with(|cell| {
            let borrow = cell.borrow();
            let Some(st) = borrow.as_ref() else {
                return;
            };
            let cfg = st.session.config();
            let layout = st.session.active_layout_id();

            let check_flag =
                |on: bool| if on { MF_STRING | MF_CHECKED } else { MF_STRING | MF_UNCHECKED };
            let _ = AppendMenuW(
                menu,
                check_flag(st.bar_visible),
                IDM_TOGGLE_BAR,
                w!("Show Dynamic Island"),
            );
            let _ = AppendMenuW(
                menu,
                check_flag(st.auto_hide),
                IDM_TOGGLE_AUTOHIDE,
                w!("Auto-Hide Island (Top Hover)"),
            );
            let _ = AppendMenuW(
                menu,
                check_flag(st.bangla_active),
                IDM_TOGGLE_BANGLA,
                w!("Bangla Mode (F12 / Ctrl+Alt+B)"),
            );
            let _ = AppendMenuW(
                menu,
                check_flag(cfg.bijoy_ansi_output),
                IDM_TOGGLE_BIJOY_ANSI,
                w!("Bijoy Classic ANSI Output (Ctrl+Alt+V)"),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(
                menu,
                check_flag(layout == "avro-phonetic"),
                IDM_LAYOUT_AVRO,
                w!("Avro Phonetic"),
            );
            let _ = AppendMenuW(
                menu,
                check_flag(layout == "bijoy-classic"),
                IDM_LAYOUT_BIJOY,
                w!("Bijoy Classic"),
            );
            let _ = AppendMenuW(
                menu,
                check_flag(layout == "unijoy"),
                IDM_LAYOUT_UNIJOY,
                w!("Unijoy"),
            );
            let _ = AppendMenuW(
                menu,
                check_flag(layout == "probhat"),
                IDM_LAYOUT_PROBHAT,
                w!("Probhat"),
            );
            let _ = AppendMenuW(
                menu,
                check_flag(layout == "national-jatiya"),
                IDM_LAYOUT_NATIONAL,
                w!("National (Jatiya)"),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(
                menu,
                check_flag(cfg.preview_enabled),
                IDM_TOGGLE_PREVIEW,
                w!("Preview & Suggestions"),
            );
            let _ = AppendMenuW(
                menu,
                check_flag(cfg.autocorrect_enabled),
                IDM_TOGGLE_AUTOCORRECT,
                w!("Autocorrect & Emoticons"),
            );
            let _ = AppendMenuW(
                menu,
                check_flag(cfg.ascii_digits),
                IDM_TOGGLE_ASCII_DIGITS,
                w!("ASCII Digits (0-9)"),
            );
            let _ = AppendMenuW(
                menu,
                check_flag(st.dark_theme),
                IDM_TOGGLE_DARK,
                w!("Dark Theme (Aero7 Dark)"),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                IDM_CLIP_UNI_TO_BIJOY,
                w!("Clipboard: Unicode -> Bijoy ANSI"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                IDM_CLIP_BIJOY_TO_UNI,
                w!("Clipboard: Bijoy ANSI -> Unicode"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                IDM_CLIP_SPELLCHECK,
                w!("Clipboard: Offline Spell Check"),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, IDM_EXIT, w!("Exit keyAmar Portable"));
        });

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(
            menu,
            TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            None,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
    }

    fn toggle_bangla_mode() {
        STATE.with(|cell| {
            let mut borrow = cell.borrow_mut();
            let Some(st) = borrow.as_mut() else {
                return;
            };
            st.session.reset();
            st.displayed_utf16_len = 0;
            st.candidate_win.hide();
            st.bangla_active = !st.bangla_active;
            if let Some(hwnd) = st.tray_hwnd {
                unsafe {
                    add_or_update_tray_icon(
                        hwnd,
                        false,
                        st.session.active_layout_id(),
                        st.bangla_active,
                        st.app_icon,
                    );
                }
            }
        });
        repaint_bar();
    }

    fn toggle_bijoy_ansi_mode() {
        STATE.with(|cell| {
            let mut borrow = cell.borrow_mut();
            let Some(st) = borrow.as_mut() else {
                return;
            };
            let next = !st.session.config().bijoy_ansi_output;
            st.session.config_mut().bijoy_ansi_output = next;
            if next && st.session.active_layout_id() != "bijoy-classic" {
                let _ = st.session.switch_layout("bijoy-classic");
            }
            st.session.reset();
            st.displayed_utf16_len = 0;
            st.candidate_win.hide();
        });
        repaint_bar();
    }

    fn handle_menu_command(hwnd: HWND, cmd: usize) {
        match cmd {
            IDM_TOGGLE_BAR => toggle_top_bar(),
            IDM_TOGGLE_AUTOHIDE => {
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        st.auto_hide = !st.auto_hide;
                        st.unhover_ticks = 0;
                    }
                });
                repaint_bar();
            }
            IDM_TOGGLE_BANGLA => toggle_bangla_mode(),
            IDM_TOGGLE_BIJOY_ANSI => toggle_bijoy_ansi_mode(),
            IDM_LAYOUT_AVRO
            | IDM_LAYOUT_BIJOY
            | IDM_LAYOUT_UNIJOY
            | IDM_LAYOUT_PROBHAT
            | IDM_LAYOUT_NATIONAL => {
                let target = match cmd {
                    IDM_LAYOUT_BIJOY => "bijoy-classic",
                    IDM_LAYOUT_UNIJOY => "unijoy",
                    IDM_LAYOUT_PROBHAT => "probhat",
                    IDM_LAYOUT_NATIONAL => "national-jatiya",
                    _ => "avro-phonetic",
                };
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        let _ = st.session.switch_layout(target);
                        st.session.config_mut().bijoy_ansi_output = false;
                        st.displayed_utf16_len = 0;
                        st.candidate_win.hide();
                        if let Some(h) = st.tray_hwnd {
                            unsafe {
                                add_or_update_tray_icon(
                                    h,
                                    false,
                                    st.session.active_layout_id(),
                                    st.bangla_active,
                                    st.app_icon,
                                );
                            }
                        }
                    }
                });
                repaint_bar();
            }
            IDM_TOGGLE_PREVIEW => {
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        let next = !st.session.config().preview_enabled;
                        st.session.config_mut().preview_enabled = next;
                        st.session.config_mut().suggestions_enabled = next;
                        if !next {
                            st.candidate_win.hide();
                        }
                    }
                });
                repaint_bar();
            }
            IDM_TOGGLE_AUTOCORRECT => {
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        let next = !st.session.config().autocorrect_enabled;
                        st.session.config_mut().autocorrect_enabled = next;
                    }
                });
                repaint_bar();
            }
            IDM_TOGGLE_ASCII_DIGITS => {
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        let next = !st.session.config().ascii_digits;
                        st.session.config_mut().ascii_digits = next;
                    }
                });
                repaint_bar();
            }
            IDM_TOGGLE_DARK => {
                STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        st.dark_theme = !st.dark_theme;
                        st.candidate_win.set_dark_theme(st.dark_theme);
                    }
                });
                repaint_bar();
            }
            IDM_CLIP_UNI_TO_BIJOY => convert_clipboard(hwnd, true),
            IDM_CLIP_BIJOY_TO_UNI => convert_clipboard(hwnd, false),
            IDM_CLIP_SPELLCHECK => spellcheck_clipboard(hwnd),
            IDM_EXIT => unsafe {
                let _ = DestroyWindow(hwnd);
            },
            _ => {}
        }
    }

    fn convert_clipboard(hwnd: HWND, to_bijoy: bool) {
        let Some(text) = read_clipboard_text(hwnd) else {
            show_info_box(hwnd, "Clipboard does not contain Unicode text.");
            return;
        };
        let converted = if to_bijoy {
            unicode_to_bijoy(&text)
        } else {
            bijoy_to_unicode(&text)
        };
        if write_clipboard_text(hwnd, &converted) {
            let label = if to_bijoy {
                "Converted clipboard from Unicode Bangla to Bijoy ANSI."
            } else {
                "Converted clipboard from Bijoy ANSI to Unicode Bangla."
            };
            show_info_box(hwnd, label);
        }
    }

    fn spellcheck_clipboard(hwnd: HWND) {
        let Some(text) = read_clipboard_text(hwnd) else {
            show_info_box(hwnd, "Clipboard does not contain text to spell-check.");
            return;
        };
        let summary = STATE.with(|cell| {
            let borrow = cell.borrow();
            let Some(st) = borrow.as_ref() else {
                return "Engine unavailable.".to_string();
            };
            let checker = SpellChecker::new(st.session.suggestion_engine());
            let issues = checker.check_text(&text, 4);
            if issues.is_empty() {
                "No Bangla spelling issues found (100% offline check).".to_string()
            } else {
                issues
                    .into_iter()
                    .take(8)
                    .map(|iss| format!("• {} -> {}", iss.word, iss.suggestions.join(", ")))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        });
        show_info_box(hwnd, &summary);
    }

    fn show_info_box(hwnd: HWND, msg: &str) {
        let msg_w: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let _ = MessageBoxW(
                Some(hwnd),
                PCWSTR(msg_w.as_ptr()),
                w!("keyAmar Portable (Offline)"),
                MB_OK | MB_ICONINFORMATION,
            );
        }
    }

    fn read_clipboard_text(hwnd: HWND) -> Option<String> {
        unsafe {
            OpenClipboard(Some(hwnd)).ok()?;
            let result = (|| {
                let handle = GetClipboardData(CF_UNICODETEXT_ID).ok()?;
                let hglobal = HGLOBAL(handle.0);
                let byte_len = GlobalSize(hglobal);
                if byte_len < 2 {
                    return None;
                }
                let ptr = GlobalLock(hglobal) as *const u16;
                if ptr.is_null() {
                    return None;
                }
                let max_u16 = byte_len / 2;
                let slice = std::slice::from_raw_parts(ptr, max_u16);
                let nul_pos = slice.iter().position(|&u| u == 0).unwrap_or(max_u16);
                let text = String::from_utf16_lossy(&slice[..nul_pos]);
                let _ = GlobalUnlock(hglobal);
                Some(text)
            })();
            let _ = CloseClipboard();
            result
        }
    }

    fn write_clipboard_text(hwnd: HWND, text: &str) -> bool {
        let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let byte_len = utf16.len() * std::mem::size_of::<u16>();
        unsafe {
            if OpenClipboard(Some(hwnd)).is_err() {
                return false;
            }
            let ok = (|| {
                EmptyClipboard().ok()?;
                let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len).ok()?;
                let ptr = GlobalLock(hmem) as *mut u16;
                if ptr.is_null() {
                    return None;
                }
                std::ptr::copy_nonoverlapping(utf16.as_ptr(), ptr, utf16.len());
                let _ = GlobalUnlock(hmem);
                SetClipboardData(CF_UNICODETEXT_ID, Some(HANDLE(hmem.0))).ok()?;
                Some(())
            })()
            .is_some();
            let _ = CloseClipboard();
            ok
        }
    }

    unsafe extern "system" fn low_level_keyboard_proc(
        ncode: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if ncode < 0 {
            return CallNextHookEx(None, ncode, wparam, lparam);
        }
        let msg = wparam.0 as u32;
        if msg != WM_KEYDOWN && msg != WM_SYSKEYDOWN {
            return CallNextHookEx(None, ncode, wparam, lparam);
        }

        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        if kb.flags.contains(LLKHF_INJECTED) {
            return CallNextHookEx(None, ncode, wparam, lparam);
        }

        let vk = kb.vkCode;
        let ctrl_down = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
        let alt_down = (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
        if vk == VK_F12.0 as u32 || (ctrl_down && alt_down && vk == 'B' as u32) {
            toggle_bangla_mode();
            return LRESULT(1);
        }
        if ctrl_down && alt_down && vk == 'V' as u32 {
            toggle_bijoy_ansi_mode();
            return LRESULT(1);
        }

        let consumed = STATE.with(|cell| {
            let mut borrow = cell.borrow_mut();
            let Some(st) = borrow.as_mut() else {
                return false;
            };
            if !st.bangla_active {
                return false;
            }

            let mods = read_ll_modifiers();
            if mods.ctrl || (mods.alt && !mods.alt_gr) {
                if mods.alt && !mods.alt_gr && (0x31..=0x39).contains(&vk) {
                    let idx = (vk - 0x31) as usize;
                    if let Some(action) = st.session.select_candidate_at(idx) {
                        apply_portable_action(st, action);
                        return true;
                    }
                }
                return false;
            }

            if vk == VK_ESCAPE.0 as u32 {
                if st.displayed_utf16_len > 0 || !st.session.current_preedit().is_empty() {
                    replace_displayed_utf16(st.displayed_utf16_len, "");
                    st.displayed_utf16_len = 0;
                    st.session.reset();
                    st.candidate_win.hide();
                    return true;
                }
                return false;
            }

            if vk == VK_TAB.0 as u32 && !st.session.current_preedit().is_empty() {
                let action = st.session.move_selection(1);
                apply_portable_action(st, action);
                return true;
            }

            if vk == VK_RETURN.0 as u32 {
                if let Some(committed) = st.session.commit() {
                    replace_displayed_utf16(st.displayed_utf16_len, &committed);
                    st.displayed_utf16_len = 0;
                    st.candidate_win.hide();
                }
                return false;
            }

            let action = if vk == VK_BACK.0 as u32 {
                st.session.backspace()
            } else if vk == VK_SPACE.0 as u32 {
                st.session.process_key(" ", mods)
            } else if let Some(label) = translate_ll_vk(vk, kb.scanCode) {
                st.session.process_key(&label, mods)
            } else {
                return false;
            };

            if !action.consumed {
                return false;
            }

            apply_portable_action(st, action);
            true
        });

        if consumed {
            LRESULT(1)
        } else {
            CallNextHookEx(None, ncode, wparam, lparam)
        }
    }

    fn apply_portable_action(st: &mut PortableState, action: KeyAction) {
        if let Some(commit) = action.commit {
            replace_displayed_utf16(st.displayed_utf16_len, &commit);
            st.displayed_utf16_len = 0;
            st.candidate_win.hide();
            if let Some(bh) = st.bar_hwnd {
                unsafe {
                    let _ = InvalidateRect(Some(bh), None, false);
                }
            }
            return;
        }

        replace_displayed_utf16(st.displayed_utf16_len, &action.preedit);
        st.displayed_utf16_len = action.preedit.encode_utf16().count();

        if action.preedit.is_empty() || !st.session.config().preview_enabled {
            st.candidate_win.hide();
        } else {
            let labels: Vec<String> = if st.session.config().suggestions_enabled {
                action.suggestions.iter().map(|s| s.word.clone()).collect()
            } else {
                Vec::new()
            };
            st.candidate_win.update_preview(
                &action.auxiliary,
                st.session.active_layout_id(),
                &labels,
                action.selected_index,
            );
        }
    }

    fn read_ll_modifiers() -> KeyModifiers {
        unsafe {
            let shift = (GetKeyState(VK_SHIFT.0 as i32) & (0x8000u16 as i16)) != 0;
            let ctrl = (GetKeyState(VK_CONTROL.0 as i32) & (0x8000u16 as i16)) != 0;
            let alt = (GetKeyState(VK_MENU.0 as i32) & (0x8000u16 as i16)) != 0;
            KeyModifiers {
                shift,
                ctrl,
                alt,
                alt_gr: ctrl && alt,
            }
        }
    }

    fn translate_ll_vk(vk: u32, scan_code: u32) -> Option<String> {
        let mut kbd_state = [0u8; 256];
        unsafe {
            if (GetKeyState(VK_SHIFT.0 as i32) & (0x8000u16 as i16)) != 0 {
                kbd_state[VK_SHIFT.0 as usize] = 0x80;
            }
            if (GetKeyState(VK_CAPITAL.0 as i32) & 0x0001) != 0 {
                kbd_state[VK_CAPITAL.0 as usize] = 0x01;
            }
            let mut utf16 = [0u16; 4];
            let count = ToUnicode(vk, scan_code, Some(&kbd_state), &mut utf16, 0);
            if count == 1 {
                return Some(String::from_utf16_lossy(&utf16[..1]));
            }
        }
        None
    }

    fn replace_displayed_utf16(backspace_count: usize, replacement: &str) {
        let utf16: Vec<u16> = replacement.encode_utf16().collect();
        let mut inputs = Vec::with_capacity((backspace_count + utf16.len()) * 2);

        for _ in 0..backspace_count {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_BACK,
                        wScan: 0,
                        dwFlags: Default::default(),
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_BACK,
                        wScan: 0,
                        dwFlags: KEYEVENTF_KEYUP,
                        time: 0,
                        dwExtraInfo: 0,
                    },
                },
            });
        }

        for code_unit in utf16 {
            inputs.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VIRTUAL_KEY(0),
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
                        wVk: VIRTUAL_KEY(0),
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
}
