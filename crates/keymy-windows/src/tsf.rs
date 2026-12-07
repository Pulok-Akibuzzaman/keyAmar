//! Text Services Framework (TSF) `ITfTextInputProcessor` and `ITfKeyEventSink`
//! implementation backed by `keymy_core::KeyMySession`.

use crate::candidate_window::CandidateWindow;
use keymy_core::{KeyMySession, KeyModifiers};
use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use windows::core::{implement, ComObjectInterface, Interface, Ref, Result, BOOL, GUID};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardState, ToUnicode, VK_BACK, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_F12, VK_MENU,
    VK_NEXT, VK_PRIOR, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::TextServices::{
    ITfComposition, ITfCompositionSink, ITfCompositionSink_Impl, ITfContext, ITfContextComposition,
    ITfEditSession, ITfEditSession_Impl, ITfInsertAtSelection, ITfKeyEventSink,
    ITfKeyEventSink_Impl, ITfKeystrokeMgr, ITfTextInputProcessor, ITfTextInputProcessor_Impl,
    ITfThreadMgr, INSERT_TEXT_AT_SELECTION_FLAGS, TF_AE_NONE, TF_ANCHOR_END, TF_ES_READWRITE,
    TF_ES_SYNC, TF_IAS_QUERYONLY, TF_SELECTION, TF_SELECTIONSTYLE,
};

/// Unique COM Class ID for KeyMy Text Input Processor.
pub const CLSID_KEYMY_TIP: GUID = GUID::from_u128(0x9b7e21d0_44a2_4b9c_89d1_7d0b1a4e1001);

/// Unique Language Profile GUID for Bangla (Bangladesh, LANGID 0x0845).
pub const GUID_KEYMY_PROFILE: GUID = GUID::from_u128(0x9b7e21d0_44a2_4b9c_89d1_7d0b1a4e1002);

struct TsfState {
    thread_mgr: Option<ITfThreadMgr>,
    client_id: u32,
    composition: Rc<RefCell<Option<ITfComposition>>>,
    session: KeyMySession,
    candidate_win: CandidateWindow,
}

/// COM Text Input Processor registered with Windows TSF.
#[implement(ITfTextInputProcessor, ITfKeyEventSink, ITfCompositionSink)]
pub struct KeyMyTextService {
    state: RefCell<TsfState>,
}

impl KeyMyTextService {
    pub fn new() -> Self {
        let session = KeyMySession::new().expect("bundled assets valid");
        Self {
            state: RefCell::new(TsfState {
                thread_mgr: None,
                client_id: 0,
                composition: Rc::new(RefCell::new(None)),
                session,
                candidate_win: CandidateWindow::new(),
            }),
        }
    }

    fn keystroke_mgr(thread_mgr: &ITfThreadMgr) -> Result<ITfKeystrokeMgr> {
        thread_mgr.cast()
    }
}

impl Default for KeyMyTextService {
    fn default() -> Self {
        Self::new()
    }
}

impl ITfTextInputProcessor_Impl for KeyMyTextService_Impl {
    fn Activate(&self, ptim: Ref<'_, ITfThreadMgr>, tid: u32) -> Result<()> {
        let Some(tm) = ptim.as_ref() else {
            return Ok(());
        };
        let sink = ComObjectInterface::<ITfKeyEventSink>::as_interface_ref(self).to_owned();
        let km = KeyMyTextService::keystroke_mgr(tm)?;
        unsafe {
            km.AdviseKeyEventSink(tid, &sink, true)?;
        }

        let mut st = self.state.borrow_mut();
        st.thread_mgr = Some(tm.clone());
        st.client_id = tid;
        hot_reload_windows_layouts(&mut st.session);
        Ok(())
    }

    fn Deactivate(&self) -> Result<()> {
        let mut st = self.state.borrow_mut();
        if let Some(tm) = st.thread_mgr.take() {
            if let Ok(km) = KeyMyTextService::keystroke_mgr(&tm) {
                unsafe {
                    let _ = km.UnadviseKeyEventSink(st.client_id);
                }
            }
        }
        *st.composition.borrow_mut() = None;
        st.session.reset();
        st.candidate_win.hide();
        st.client_id = 0;
        Ok(())
    }
}

impl ITfKeyEventSink_Impl for KeyMyTextService_Impl {
    fn OnSetFocus(&self, fforeground: BOOL) -> Result<()> {
        if !fforeground.as_bool() {
            let mut st = self.state.borrow_mut();
            st.session.reset();
            st.candidate_win.hide();
        }
        Ok(())
    }

    fn OnTestKeyDown(
        &self,
        _pic: Ref<'_, ITfContext>,
        wparam: WPARAM,
        _lparam: LPARAM,
    ) -> Result<BOOL> {
        let vk = wparam.0 as u32;
        if vk == VK_F12.0 as u32 {
            return Ok(true.into());
        }
        let st = self.state.borrow();
        if st.session.config().english_passthrough {
            return Ok(false.into());
        }
        let has_preedit = !st.session.current_preedit().is_empty();
        if has_preedit
            && (vk == VK_BACK.0 as u32
                || vk == VK_RETURN.0 as u32
                || vk == VK_ESCAPE.0 as u32
                || vk == VK_TAB.0 as u32
                || vk == VK_UP.0 as u32
                || vk == VK_DOWN.0 as u32
                || vk == VK_PRIOR.0 as u32
                || vk == VK_NEXT.0 as u32)
        {
            return Ok(true.into());
        }
        let (label, mods) = translate_vk(vk);
        let should_eat = !mods.ctrl
            && (!mods.alt || mods.alt_gr)
            && ((vk == VK_BACK.0 as u32 && has_preedit) || label.is_some());
        Ok(should_eat.into())
    }

    fn OnKeyDown(
        &self,
        pic: Ref<'_, ITfContext>,
        wparam: WPARAM,
        _lparam: LPARAM,
    ) -> Result<BOOL> {
        let Some(context) = pic.as_ref() else {
            return Ok(false.into());
        };

        let vk = wparam.0 as u32;
        if vk == VK_F12.0 as u32 {
            let mut st = self.state.borrow_mut();
            let _ = st.session.commit();
            st.session.toggle_english_passthrough();
            st.candidate_win.hide();
            return Ok(true.into());
        }

        let (label, mods) = translate_vk(vk);

        let action = {
            let mut st = self.state.borrow_mut();
            if vk == VK_ESCAPE.0 as u32 {
                if st.session.current_preedit().is_empty() {
                    return Ok(false.into());
                }
                st.session.reset();
                st.candidate_win.hide();
                keymy_core::KeyAction {
                    preedit: String::new(),
                    commit: Some(String::new()),
                    suggestions: Vec::new(),
                    selected_index: 0,
                    auxiliary: String::new(),
                    consumed: true,
                }
            } else if vk == VK_TAB.0 as u32 || vk == VK_DOWN.0 as u32 {
                st.session.move_selection(1)
            } else if vk == VK_UP.0 as u32 {
                st.session.move_selection(-1)
            } else if vk == VK_NEXT.0 as u32 {
                st.session.move_selection(5)
            } else if vk == VK_PRIOR.0 as u32 {
                st.session.move_selection(-5)
            } else if vk == VK_RETURN.0 as u32 {
                let Some(committed) = st.session.commit() else {
                    return Ok(false.into());
                };
                keymy_core::KeyAction {
                    preedit: String::new(),
                    commit: Some(committed),
                    suggestions: Vec::new(),
                    selected_index: 0,
                    auxiliary: String::new(),
                    consumed: true,
                }
            } else if vk == VK_BACK.0 as u32 {
                st.session.backspace()
            } else if vk == VK_SPACE.0 as u32 && !mods.ctrl && !mods.alt {
                st.session.process_key(" ", mods)
            } else if let Some(ch) = label {
                st.session.process_key(&ch, mods)
            } else {
                return Ok(false.into());
            }
        };

        if !action.consumed {
            return Ok(false.into());
        }

        let (client_id, composition_cell, layout_badge) = {
            let st = self.state.borrow();
            (
                st.client_id,
                Rc::clone(&st.composition),
                st.session.active_layout_id().to_string(),
            )
        };
        let sink: ITfCompositionSink =
            ComObjectInterface::<ITfCompositionSink>::as_interface_ref(self).to_owned();
        let edit_session: ITfEditSession = KeyMyEditSession {
            context: context.clone(),
            sink,
            composition: composition_cell,
            commit_text: action.commit.clone(),
            preedit_text: action.preedit.clone(),
        }
        .into();

        unsafe {
            let _ =
                context.RequestEditSession(client_id, &edit_session, TF_ES_SYNC | TF_ES_READWRITE);
        }

        let mut st = self.state.borrow_mut();
        if action.commit.is_some() || action.preedit.is_empty() {
            st.candidate_win.hide();
        } else {
            let labels: Vec<String> = action.suggestions.iter().map(|s| s.word.clone()).collect();
            let page_size = st.session.config().suggestion_limit;
            st.candidate_win.set_page_size(page_size);
            st.candidate_win.update_preview(
                &action.auxiliary,
                &layout_badge,
                &labels,
                action.selected_index,
            );
        }

        Ok(true.into())
    }

    fn OnTestKeyUp(
        &self,
        _pic: Ref<'_, ITfContext>,
        _wparam: WPARAM,
        _lparam: LPARAM,
    ) -> Result<BOOL> {
        Ok(false.into())
    }

    fn OnKeyUp(
        &self,
        _pic: Ref<'_, ITfContext>,
        _wparam: WPARAM,
        _lparam: LPARAM,
    ) -> Result<BOOL> {
        Ok(false.into())
    }

    fn OnPreservedKey(&self, _pic: Ref<'_, ITfContext>, _rguid: *const GUID) -> Result<BOOL> {
        Ok(false.into())
    }
}

impl ITfCompositionSink_Impl for KeyMyTextService_Impl {
    fn OnCompositionTerminated(
        &self,
        _ecwrite: u32,
        _pcomposition: Ref<'_, ITfComposition>,
    ) -> Result<()> {
        let mut st = self.state.borrow_mut();
        *st.composition.borrow_mut() = None;
        st.session.reset();
        st.candidate_win.hide();
        Ok(())
    }
}

#[implement(ITfEditSession)]
struct KeyMyEditSession {
    context: ITfContext,
    sink: ITfCompositionSink,
    composition: Rc<RefCell<Option<ITfComposition>>>,
    commit_text: Option<String>,
    preedit_text: String,
}

impl ITfEditSession_Impl for KeyMyEditSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        unsafe {
            let existing = self.composition.borrow().clone();
            if let Some(comp) = existing {
                let range = comp.GetRange()?;
                let text = self
                    .commit_text
                    .as_deref()
                    .unwrap_or(self.preedit_text.as_str());
                let utf16: Vec<u16> = text.encode_utf16().collect();
                range.SetText(ec, 0, &utf16)?;
                range.Collapse(ec, TF_ANCHOR_END)?;

                let mut sel = [TF_SELECTION {
                    range: ManuallyDrop::new(Some(range)),
                    style: TF_SELECTIONSTYLE {
                        ase: TF_AE_NONE,
                        fInterimChar: false.into(),
                    },
                }];
                let _ = self.context.SetSelection(ec, &sel);
                ManuallyDrop::drop(&mut sel[0].range);

                if self.commit_text.is_some() || self.preedit_text.is_empty() {
                    let _ = comp.EndComposition(ec);
                    *self.composition.borrow_mut() = None;
                }
            } else if let Some(commit) = &self.commit_text {
                if !commit.is_empty() {
                    let insert: ITfInsertAtSelection = self.context.cast()?;
                    let utf16: Vec<u16> = commit.encode_utf16().collect();
                    let range = insert.InsertTextAtSelection(
                        ec,
                        INSERT_TEXT_AT_SELECTION_FLAGS(0),
                        &utf16,
                    )?;
                    range.Collapse(ec, TF_ANCHOR_END)?;
                    let mut sel = [TF_SELECTION {
                        range: ManuallyDrop::new(Some(range)),
                        style: TF_SELECTIONSTYLE {
                            ase: TF_AE_NONE,
                            fInterimChar: false.into(),
                        },
                    }];
                    let _ = self.context.SetSelection(ec, &sel);
                    ManuallyDrop::drop(&mut sel[0].range);
                }
            } else if !self.preedit_text.is_empty() {
                let insert: ITfInsertAtSelection = self.context.cast()?;
                let range = insert.InsertTextAtSelection(ec, TF_IAS_QUERYONLY, &[])?;
                let ctx_comp: ITfContextComposition = self.context.cast()?;
                let comp = ctx_comp.StartComposition(ec, &range, &self.sink)?;
                let utf16: Vec<u16> = self.preedit_text.encode_utf16().collect();
                range.SetText(ec, 0, &utf16)?;
                range.Collapse(ec, TF_ANCHOR_END)?;
                let mut sel = [TF_SELECTION {
                    range: ManuallyDrop::new(Some(range)),
                    style: TF_SELECTIONSTYLE {
                        ase: TF_AE_NONE,
                        fInterimChar: false.into(),
                    },
                }];
                let _ = self.context.SetSelection(ec, &sel);
                ManuallyDrop::drop(&mut sel[0].range);
                *self.composition.borrow_mut() = Some(comp);
            }
        }
        Ok(())
    }
}

fn translate_vk(vk: u32) -> (Option<String>, KeyModifiers) {
    let mut kbd_state = [0u8; 256];
    unsafe {
        let _ = GetKeyboardState(&mut kbd_state);
    }
    let shift = (kbd_state[VK_SHIFT.0 as usize] & 0x80) != 0;
    let ctrl = (kbd_state[VK_CONTROL.0 as usize] & 0x80) != 0;
    let alt = (kbd_state[VK_MENU.0 as usize] & 0x80) != 0;
    let mods = KeyModifiers {
        shift,
        ctrl,
        alt,
        alt_gr: ctrl && alt,
    };

    let mut utf16 = [0u16; 4];
    let count = unsafe { ToUnicode(vk, 0, Some(&kbd_state), &mut utf16, 0) };
    if count == 1 {
        let s = String::from_utf16_lossy(&utf16[..1]);
        return (Some(s), mods);
    }
    (None, mods)
}

fn hot_reload_windows_layouts(session: &mut KeyMySession) {
    let mut dirs = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.trim().is_empty() {
            dirs.push(std::path::PathBuf::from(appdata).join("keymy").join("layouts"));
        }
    }
    dirs.push(std::path::PathBuf::from("layouts"));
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
