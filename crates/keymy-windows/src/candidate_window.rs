//! Win32 floating candidate popup window for word suggestions.
//! Uses GDI only — zero webviews, zero network, zero telemetry.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOWNOACTIVATE};

/// Lightweight candidate popup window rendered directly via Win32 GDI.
pub struct CandidateWindow {
    hwnd: Option<HWND>,
    candidates: Vec<String>,
    dark_theme: bool,
}

impl CandidateWindow {
    pub fn new() -> Self {
        Self {
            hwnd: None,
            candidates: Vec::new(),
            dark_theme: false,
        }
    }

    pub fn set_dark_theme(&mut self, dark: bool) {
        self.dark_theme = dark;
    }

    pub fn update_candidates(&mut self, items: &[String]) {
        self.candidates = items.to_vec();
        if let Some(hwnd) = self.hwnd {
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }

    pub fn hide(&mut self) {
        self.candidates.clear();
        if let Some(hwnd) = self.hwnd {
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
}

impl Default for CandidateWindow {
    fn default() -> Self {
        Self::new()
    }
}
