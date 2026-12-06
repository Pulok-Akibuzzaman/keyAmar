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
        BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
        InvalidateRect, SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY,
        CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_NOPREFIX,
        DT_SINGLELINE, DT_VCENTER, FF_SWISS, FW_SEMIBOLD, HFONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
        TRANSPARENT,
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
        AppendMenuW, CallNextHookEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
        DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics,
        GetWindowRect, LoadIconW, MessageBoxW, PostQuitMessage, RegisterClassExW,
        SetForegroundWindow, SetWindowPos, SetWindowsHookExW, ShowWindow, TrackPopupMenu,
        TranslateMessage, UnhookWindowsHookEx, HHOOK, HWND_TOPMOST, IDI_APPLICATION,
        KBDLLHOOKSTRUCT, LLKHF_INJECTED, MA_NOACTIVATE, MB_ICONINFORMATION, MB_OK, MF_CHECKED,
        MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, SM_CXSCREEN, SWP_NOACTIVATE, SWP_NOSIZE,
        SW_HIDE, SW_SHOWNOACTIVATE, TPM_BOTTOMALIGN, TPM_RIGHTBUTTON, WH_KEYBOARD_LL, WM_COMMAND,
        WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
        WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_USER, WNDCLASSEXW, WS_BORDER,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    const TRAY_CLASS: PCWSTR = w!("KeyMyPortableTrayWindow");
    const BAR_CLASS: PCWSTR = w!("KeyMyPortableTopBar");
    const WM_TRAY_ICON: u32 = WM_USER + 42;
    const TRAY_ICON_ID: u32 = 1;
    const CF_UNICODETEXT_ID: u32 = 13;

    const BAR_WIDTH: i32 = 436;
    const BAR_HEIGHT: i32 = 34;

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
    const IDM_CLIP_UNI_TO_BIJOY: usize = 1020;
    const IDM_CLIP_BIJOY_TO_UNI: usize = 1021;
    const IDM_CLIP_SPELLCHECK: usize = 1022;
    const IDM_EXIT: usize = 1099;

    struct PortableState {
        session: KeyMySession,
        bangla_active: bool,
        dark_theme: bool,
        bar_visible: bool,
        dragging: bool,
        drag_offset_x: i32,
        drag_offset_y: i32,
        displayed_utf16_len: usize,
        candidate_win: CandidateWindow,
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

            let screen_w = GetSystemMetrics(SM_CXSCREEN).max(640);
            let bar_x = (screen_w - BAR_WIDTH) / 2;
            let bar_hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                BAR_CLASS,
                w!("keyAmar Top Bar"),
                WS_POPUP | WS_BORDER,
                bar_x,
                10,
                BAR_WIDTH,
                BAR_HEIGHT,
                None,
                None,
                Some(hinstance.into()),
                None,
            )
            .ok();

            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), None, 0).ok();

            let session = KeyMySession::new().expect("bundled keyAmar core valid");
            STATE.with(|cell| {
                *cell.borrow_mut() = Some(PortableState {
                    session,
                    bangla_active: true,
                    dark_theme: false,
                    bar_visible: bar_hwnd.is_some(),
                    dragging: false,
                    drag_offset_x: 0,
                    drag_offset_y: 0,
                    displayed_utf16_len: 0,
                    candidate_win: CandidateWindow::new(),
                    tray_hwnd: Some(tray_hwnd),
                    bar_hwnd,
                    hook,
                });
            });

            if let Some(bh) = bar_hwnd {
                let _ = ShowWindow(bh, SW_SHOWNOACTIVATE);
                let _ = InvalidateRect(Some(bh), None, true);
            }
            add_or_update_tray_icon(tray_hwnd, true, "avro-phonetic", true);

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
                        let _ = DestroyWindow(bh);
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
    ) {
        let icon = LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: TRAY_ICON_ID,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAY_ICON,
            hIcon: icon,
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

    unsafe extern "system" fn bar_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_LBUTTONDOWN => {
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                if (96..226).contains(&x) {
                    toggle_bangla_mode();
                } else if (230..312).contains(&x) {
                    let tray = STATE.with(|c| c.borrow().as_ref().and_then(|s| s.tray_hwnd));
                    if let Some(th) = tray {
                        show_tray_menu(th);
                    }
                } else if (316..396).contains(&x) {
                    let tray = STATE.with(|c| c.borrow().as_ref().and_then(|s| s.tray_hwnd));
                    if let Some(th) = tray {
                        convert_clipboard(th, true);
                    }
                } else if x >= 400 {
                    toggle_top_bar();
                } else {
                    let mut pt = POINT::default();
                    let mut rc = RECT::default();
                    let _ = GetCursorPos(&mut pt);
                    let _ = GetWindowRect(hwnd, &mut rc);
                    STATE.with(|c| {
                        if let Some(st) = c.borrow_mut().as_mut() {
                            st.dragging = true;
                            st.drag_offset_x = pt.x - rc.left;
                            st.drag_offset_y = pt.y - rc.top;
                        }
                    });
                    let _ = y;
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let dragging_info = STATE.with(|c| {
                    c.borrow()
                        .as_ref()
                        .filter(|s| s.dragging)
                        .map(|s| (s.drag_offset_x, s.drag_offset_y))
                });
                if let Some((ox, oy)) = dragging_info {
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    let _ = SetWindowPos(
                        hwnd,
                        Some(HWND_TOPMOST),
                        pt.x - ox,
                        pt.y - oy,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                STATE.with(|c| {
                    if let Some(st) = c.borrow_mut().as_mut() {
                        st.dragging = false;
                    }
                });
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                let tray = STATE.with(|c| c.borrow().as_ref().and_then(|s| s.tray_hwnd));
                if let Some(th) = tray {
                    show_tray_menu(th);
                }
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                STATE.with(|cell| {
                    let borrow = cell.borrow();
                    let Some(st) = borrow.as_ref() else {
                        return;
                    };
                    let (bg, btn_bg, active_bg, fg, active_fg) = if st.dark_theme {
                        (
                            COLORREF(0x002B_1E14),
                            COLORREF(0x0045_3222),
                            COLORREF(0x00C8_641E),
                            COLORREF(0x00F8_FAF8),
                            COLORREF(0x00FF_FFFF),
                        )
                    } else {
                        (
                            COLORREF(0x00F5_F2EE),
                            COLORREF(0x00FF_FFFF),
                            COLORREF(0x002E_7D32),
                            COLORREF(0x0024_1E17),
                            COLORREF(0x00FF_FFFF),
                        )
                    };

                    let bg_brush = CreateSolidBrush(bg);
                    FillRect(hdc, &ps.rcPaint, bg_brush);
                    let _ = DeleteObject(bg_brush.into());

                    let font: HFONT = CreateFontW(
                        15,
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
                    let old_font = SelectObject(hdc, font.into());
                    SetBkMode(hdc, TRANSPARENT);

                    let draw_chip = |left: i32, right: i32, fill: COLORREF, text_col: COLORREF, label: &str| {
                        let mut rc = RECT {
                            left,
                            top: 4,
                            right,
                            bottom: BAR_HEIGHT - 4,
                        };
                        let br = CreateSolidBrush(fill);
                        FillRect(hdc, &rc, br);
                        let _ = DeleteObject(br.into());
                        SetTextColor(hdc, text_col);
                        let mut wtxt: Vec<u16> = label.encode_utf16().collect();
                        let _ = DrawTextW(
                            hdc,
                            &mut wtxt,
                            &mut rc,
                            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                        );
                    };

                    SetTextColor(hdc, fg);
                    let mut brand_rc = RECT {
                        left: 6,
                        top: 4,
                        right: 92,
                        bottom: BAR_HEIGHT - 4,
                    };
                    let mut brand_w: Vec<u16> = "⋮ keyAmar".encode_utf16().collect();
                    let _ = DrawTextW(
                        hdc,
                        &mut brand_w,
                        &mut brand_rc,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                    );

                    let mode_label = if st.bangla_active {
                        if st.session.config().bijoy_ansi_output {
                            "বিজয় ANSI"
                        } else {
                            match st.session.active_layout_id() {
                                "bijoy-classic" => "বিজয় (F12)",
                                "unijoy" => "ইউনিজয় (F12)",
                                "probhat" => "প্রভাত (F12)",
                                "national-jatiya" => "জাতীয় (F12)",
                                _ => "অভ্র (F12)",
                            }
                        }
                    } else {
                        "EN (F12)"
                    };
                    let mode_fill = if st.bangla_active { active_bg } else { btn_bg };
                    let mode_fg = if st.bangla_active { active_fg } else { fg };
                    draw_chip(96, 226, mode_fill, mode_fg, mode_label);
                    draw_chip(230, 312, btn_bg, fg, "Menu ▾");
                    draw_chip(316, 396, btn_bg, fg, "Uni→Bijoy");
                    draw_chip(400, 430, btn_bg, fg, "–");

                    SelectObject(hdc, old_font);
                    let _ = DeleteObject(font.into());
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
                w!("Show Floating Top Bar"),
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
                        st.displayed_utf16_len = 0;
                        st.candidate_win.hide();
                        if let Some(h) = st.tray_hwnd {
                            unsafe {
                                add_or_update_tray_icon(
                                    h,
                                    false,
                                    st.session.active_layout_id(),
                                    st.bangla_active,
                                );
                            }
                        }
                    }
                });
                repaint_bar();
            }
            IDM_TOGGLE_PREVIEW => STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let next = !st.session.config().preview_enabled;
                    st.session.config_mut().preview_enabled = next;
                    st.session.config_mut().suggestions_enabled = next;
                    if !next {
                        st.candidate_win.hide();
                    }
                }
            }),
            IDM_TOGGLE_AUTOCORRECT => STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let next = !st.session.config().autocorrect_enabled;
                    st.session.config_mut().autocorrect_enabled = next;
                }
            }),
            IDM_TOGGLE_ASCII_DIGITS => STATE.with(|cell| {
                if let Some(st) = cell.borrow_mut().as_mut() {
                    let next = !st.session.config().ascii_digits;
                    st.session.config_mut().ascii_digits = next;
                }
            }),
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
