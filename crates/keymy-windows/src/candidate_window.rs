//! Win32 floating candidate & Roman preview popup window.
//!
//! Uses pure Win32 GDI only — zero WebView2, zero Electron, zero network,
//! ultra-low RAM (~100 KB) and event-driven rendering.

use keymy_core::ThemeTokens;
use std::cell::RefCell;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, InvalidateRect, SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DT_LEFT, DT_NOPREFIX, DT_SINGLELINE,
    DT_VCENTER, FF_SWISS, FW_NORMAL, FW_SEMIBOLD, HFONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
    TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetForegroundWindow, GetGUIThreadInfo,
    GetSystemMetrics, GetWindowThreadProcessId, RegisterClassExW, SetWindowPos, ShowWindow,
    GUITHREADINFO, HWND_TOPMOST, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SW_HIDE, WM_PAINT, WNDCLASSEXW, WS_BORDER, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_POPUP,
};

const POPUP_CLASS_NAME: PCWSTR = w!("KeyMyCandidatePopup");
const ROW_HEIGHT: i32 = 24;
const HEADER_HEIGHT: i32 = 24;
const POPUP_WIDTH: i32 = 270;

#[derive(Default, Clone)]
struct RenderSnapshot {
    auxiliary: String,
    layout_badge: String,
    candidates: Vec<String>,
    selected_index: usize,
    page_size: usize,
    theme: ThemeTokens,
}

thread_local! {
    static SNAPSHOT: RefCell<RenderSnapshot> = RefCell::new(RenderSnapshot::default());
}

/// Lightweight candidate & preview popup window rendered directly via Win32 GDI.
pub struct CandidateWindow {
    hwnd: Option<HWND>,
    page_size: usize,
    theme: ThemeTokens,
}

impl CandidateWindow {
    pub fn new() -> Self {
        Self {
            hwnd: None,
            page_size: 5,
            theme: ThemeTokens::light(),
        }
    }

    #[allow(dead_code)]
    pub fn set_page_size(&mut self, page_size: usize) {
        self.page_size = page_size.clamp(1, 9);
    }

    pub fn set_theme_tokens(&mut self, tokens: ThemeTokens) {
        self.theme = tokens.clone();
        SNAPSHOT.with(|s| s.borrow_mut().theme = tokens);
        if let Some(hwnd) = self.hwnd {
            unsafe {
                let _ = InvalidateRect(Some(hwnd), None, true);
            }
        }
    }

    pub fn set_dark_theme(&mut self, dark: bool) {
        self.set_theme_tokens(if dark {
            ThemeTokens::dark()
        } else {
            ThemeTokens::light()
        });
    }

    /// Updates candidates with optional Roman preview & active layout badge and displays near caret.
    pub fn update_preview(
        &mut self,
        auxiliary: &str,
        layout_badge: &str,
        items: &[String],
        selected_index: usize,
    ) {
        if items.is_empty() && auxiliary.is_empty() {
            self.hide();
            return;
        }

        let page_size = self.page_size.max(1);
        SNAPSHOT.with(|s| {
            let mut st = s.borrow_mut();
            st.auxiliary = auxiliary.to_string();
            st.layout_badge = layout_badge.to_string();
            st.candidates = items.to_vec();
            st.selected_index = selected_index;
            st.page_size = page_size;
            st.theme = self.theme.clone();
        });

        self.ensure_window();
        if let Some(hwnd) = self.hwnd {
            let visible_rows = if items.is_empty() {
                1
            } else {
                let page_start = (selected_index / page_size) * page_size;
                items.len().saturating_sub(page_start).min(page_size).max(1)
            } as i32;
            let height = HEADER_HEIGHT + visible_rows * ROW_HEIGHT + 8;
            let (x, y) = find_caret_screen_position(POPUP_WIDTH, height);
            unsafe {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    x,
                    y,
                    POPUP_WIDTH,
                    height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                let _ = InvalidateRect(Some(hwnd), None, true);
            }
        }
    }

    /// Convenience helper when only candidate strings are provided (e.g. TSF fallback).
    #[allow(dead_code)]
    pub fn update_candidates(&mut self, items: &[String]) {
        self.update_preview("", "keyAmar", items, 0);
    }

    pub fn hide(&mut self) {
        SNAPSHOT.with(|s| {
            let mut st = s.borrow_mut();
            st.auxiliary.clear();
            st.candidates.clear();
            st.selected_index = 0;
        });
        if let Some(hwnd) = self.hwnd {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }

    fn ensure_window(&mut self) {
        if self.hwnd.is_some() {
            return;
        }
        unsafe {
            let hinstance = GetModuleHandleW(None).unwrap_or_default();
            let wc = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(candidate_wnd_proc),
                hInstance: hinstance.into(),
                lpszClassName: POPUP_CLASS_NAME,
                ..Default::default()
            };
            let _ = RegisterClassExW(&wc);

            if let Ok(hwnd) = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                POPUP_CLASS_NAME,
                w!("keyAmar Candidates"),
                WS_POPUP | WS_BORDER,
                100,
                100,
                POPUP_WIDTH,
                120,
                None,
                None,
                Some(hinstance.into()),
                None,
            ) {
                self.hwnd = Some(hwnd);
            }
        }
    }
}

impl Drop for CandidateWindow {
    fn drop(&mut self) {
        if let Some(hwnd) = self.hwnd.take() {
            unsafe {
                let _ = DestroyWindow(hwnd);
            }
        }
    }
}

impl Default for CandidateWindow {
    fn default() -> Self {
        Self::new()
    }
}

fn find_caret_screen_position(popup_w: i32, popup_h: i32) -> (i32, i32) {
    unsafe {
        let fg = GetForegroundWindow();
        let mut x = 120;
        let mut y = 120;
        if !fg.0.is_null() {
            let tid = GetWindowThreadProcessId(fg, None);
            let mut info = GUITHREADINFO {
                cbSize: std::mem::size_of::<GUITHREADINFO>() as u32,
                ..Default::default()
            };
            if GetGUIThreadInfo(tid, &mut info).is_ok() && !info.hwndCaret.0.is_null() {
                let mut pt = POINT {
                    x: info.rcCaret.left,
                    y: info.rcCaret.bottom + 4,
                };
                if ClientToScreen(info.hwndCaret, &mut pt).as_bool() {
                    x = pt.x;
                    y = pt.y;
                }
            } else {
                let mut rect = RECT::default();
                if windows::Win32::UI::WindowsAndMessaging::GetWindowRect(fg, &mut rect).is_ok() {
                    x = rect.left + 40;
                    y = rect.top + 80;
                }
            }
        }

        let screen_w = GetSystemMetrics(SM_CXSCREEN).max(640);
        let screen_h = GetSystemMetrics(SM_CYSCREEN).max(480);
        if x + popup_w > screen_w - 8 {
            x = (screen_w - popup_w - 8).max(0);
        }
        if y + popup_h > screen_h - 40 {
            y = (y - popup_h - 28).max(0);
        }
        (x, y)
    }
}

fn hex_to_colorref(hex: &str, fallback: u32) -> COLORREF {
    let cleaned = hex.trim().trim_start_matches('#');
    if cleaned.len() != 6 {
        return COLORREF(fallback);
    }
    let Ok(rgb) = u32::from_str_radix(cleaned, 16) else {
        return COLORREF(fallback);
    };
    let r = (rgb >> 16) & 0xFF;
    let g = (rgb >> 8) & 0xFF;
    let b = rgb & 0xFF;
    COLORREF((b << 16) | (g << 8) | r)
}

unsafe extern "system" fn candidate_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_PAINT {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        SNAPSHOT.with(|s| {
            let st = s.borrow();
            let bg = hex_to_colorref(&st.theme.background_hex, 0x00FF_FFFF);
            let header_bg = hex_to_colorref(&st.theme.header_bg_hex, 0x00F5_F2EE);
            let hi_bg = hex_to_colorref(&st.theme.highlight_bg_hex, 0x00DA_6909);
            let fg = hex_to_colorref(&st.theme.foreground_hex, 0x0024_1E17);
            let muted = hex_to_colorref(&st.theme.muted_hex, 0x0069_5547);
            let hi_fg = hex_to_colorref(&st.theme.highlight_fg_hex, 0x00FF_FFFF);

            let bg_brush = CreateSolidBrush(bg);
            FillRect(hdc, &ps.rcPaint, bg_brush);
            let _ = DeleteObject(bg_brush.into());

            let header_rect = RECT {
                left: 0,
                top: 0,
                right: POPUP_WIDTH,
                bottom: HEADER_HEIGHT,
            };
            let hdr_brush = CreateSolidBrush(header_bg);
            FillRect(hdc, &header_rect, hdr_brush);
            let _ = DeleteObject(hdr_brush.into());

            let font: HFONT = CreateFontW(
                16,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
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
            let bold_font: HFONT = CreateFontW(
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

            let old_font = SelectObject(hdc, bold_font.into());
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, muted);

            let page_size = st.page_size.max(1);
            let total_pages = st.candidates.len().max(1).div_ceil(page_size);
            let current_page = st.selected_index / page_size;
            let page_start = current_page * page_size;
            let page_end = (page_start + page_size).min(st.candidates.len());

            let header_label = if st.auxiliary.is_empty() {
                format!("keyAmar • {}", st.layout_badge)
            } else if total_pages > 1 {
                format!(
                    "{}  [{}] ({}/{})",
                    st.auxiliary,
                    st.layout_badge,
                    current_page + 1,
                    total_pages
                )
            } else {
                format!("{}  [{}]", st.auxiliary, st.layout_badge)
            };
            let mut hdr_w: Vec<u16> = header_label.encode_utf16().collect();
            let mut hdr_rc = RECT {
                left: 8,
                top: 2,
                right: POPUP_WIDTH - 8,
                bottom: HEADER_HEIGHT,
            };
            let _ = DrawTextW(
                hdc,
                &mut hdr_w,
                &mut hdr_rc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            SelectObject(hdc, font.into());
            for (row_idx, (abs_idx, word)) in st.candidates[page_start..page_end]
                .iter()
                .enumerate()
                .map(|(r, w)| (page_start + r, w))
                .enumerate()
            {
                let top = HEADER_HEIGHT + 4 + (row_idx as i32) * ROW_HEIGHT;
                let mut row_rc = RECT {
                    left: 4,
                    top,
                    right: POPUP_WIDTH - 4,
                    bottom: top + ROW_HEIGHT,
                };
                if abs_idx == st.selected_index {
                    let hi_brush = CreateSolidBrush(hi_bg);
                    FillRect(hdc, &row_rc, hi_brush);
                    let _ = DeleteObject(hi_brush.into());
                    SetTextColor(hdc, hi_fg);
                } else {
                    SetTextColor(hdc, fg);
                }
                row_rc.left += 6;
                let line = format!("{}. {}", row_idx + 1, word);
                let mut line_w: Vec<u16> = line.encode_utf16().collect();
                let _ = DrawTextW(
                    hdc,
                    &mut line_w,
                    &mut row_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
            }

            SelectObject(hdc, old_font);
            let _ = DeleteObject(font.into());
            let _ = DeleteObject(bold_font.into());
        });
        let _ = EndPaint(hwnd, &ps);
        return LRESULT(0);
    }

    DefWindowProcW(hwnd, msg, wparam, lparam)
}
