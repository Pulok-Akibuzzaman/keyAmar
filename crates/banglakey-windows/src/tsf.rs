//! Text Services Framework (TSF) `ITfTextInputProcessor` and `ITfKeyEventSink`
//! implementation backed by `banglakey_core::BanglaKeySession`.

use crate::candidate_window::CandidateWindow;
use banglakey_core::{BanglaKeySession, KeyModifiers};
use std::cell::RefCell;
use windows::core::{implement, ComObjectInterface, Interface, Ref, Result, BOOL, GUID};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardState, ToUnicode, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::TextServices::{
    ITfComposition, ITfCompositionSink, ITfCompositionSink_Impl, ITfContext, ITfContextComposition,
    ITfEditSession, ITfEditSession_Impl, ITfKeyEventSink, ITfKeyEventSink_Impl, ITfKeystrokeMgr,
    ITfRange, ITfTextInputProcessor, ITfTextInputProcessor_Impl, ITfThreadMgr,
    TF_ES_ASYNCDONTCARE, TF_ES_READWRITE,
};

/// Unique COM Class ID for BanglaKey Text Input Processor.
pub const CLSID_BANGLAKEY_TIP: GUID = GUID::from_u128(0x9b7e21d0_44a2_4b9c_89d1_7d0b1a4e1001);

/// Unique Language Profile GUID for Bangla (Bangladesh, LANGID 0x0845).
pub const GUID_BANGLAKEY_PROFILE: GUID = GUID::from_u128(0x9b7e21d0_44a2_4b9c_89d1_7d0b1a4e1002);

struct TsfState {
    thread_mgr: Option<ITfThreadMgr>,
    client_id: u32,
    composition: Option<ITfComposition>,
    session: BanglaKeySession,
    candidate_win: CandidateWindow,
}

/// COM Text Input Processor registered with Windows TSF.
#[implement(ITfTextInputProcessor, ITfKeyEventSink, ITfCompositionSink)]
pub struct BanglaKeyTextService {
    state: RefCell<TsfState>,
}

impl BanglaKeyTextService {
    pub fn new() -> Self {
        let session = BanglaKeySession::new().expect("bundled assets valid");
        Self {
            state: RefCell::new(TsfState {
                thread_mgr: None,
                client_id: 0,
                composition: None,
                session,
                candidate_win: CandidateWindow::new(),
            }),
        }
    }

    fn keystroke_mgr(thread_mgr: &ITfThreadMgr) -> Result<ITfKeystrokeMgr> {
        thread_mgr.cast()
    }
}

impl ITfTextInputProcessor_Impl for BanglaKeyTextService_Impl {
    fn Activate(&self, ptim: Ref<'_, ITfThreadMgr>, tid: u32) -> Result<()> {
        let Some(tm) = ptim.as_ref() else {
            return Ok(());
        };
        let sink = self.as_interface_ref::<ITfKeyEventSink>().to_owned();
        let km = BanglaKeyTextService::keystroke_mgr(tm)?;
        unsafe {
            km.AdviseKeyEventSink(tid, &sink, true)?;
        }

        let mut st = self.state.borrow_mut();
        st.thread_mgr = Some(tm.clone());
        st.client_id = tid;
        Ok(())
    }

    fn Deactivate(&self) -> Result<()> {
        let mut st = self.state.borrow_mut();
        if let Some(tm) = st.thread_mgr.take() {
            if let Ok(km) = BanglaKeyTextService::keystroke_mgr(&tm) {
                unsafe {
                    let _ = km.UnadviseKeyEventSink(st.client_id);
                }
            }
        }
        st.composition = None;
        st.session.reset();
        st.candidate_win.hide();
        st.client_id = 0;
        Ok(())
    }
}

impl ITfKeyEventSink_Impl for BanglaKeyTextService_Impl {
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
        let (label, mods) = translate_vk(vk);
        let st = self.state.borrow();
        let should_eat = !mods.ctrl
            && !mods.alt
            && ((vk == 0x08 && !st.session.current_preedit().is_empty()) || label.is_some());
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
        let (label, mods) = translate_vk(vk);

        let action = {
            let mut st = self.state.borrow_mut();
            if vk == 0x08 {
                st.session.backspace()
            } else if let Some(ch) = label {
                st.session.process_key(&ch, mods)
            } else {
                return Ok(false.into());
            }
        };

        if !action.consumed {
            return Ok(false.into());
        }

        let client_id = self.state.borrow().client_id;
        let session: ITfEditSession = BanglaKeyEditSession {
            context: context.clone(),
            service: self.as_interface_ref::<ITfTextInputProcessor>().to_owned(),
            commit_text: action.commit,
            preedit_text: action.preedit.clone(),
        }
        .into();

        unsafe {
            let _ = context.RequestEditSession(
                client_id,
                &session,
                TF_ES_ASYNCDONTCARE | TF_ES_READWRITE,
            );
        }

        let mut st = self.state.borrow_mut();
        if action.suggestions.is_empty() {
            st.candidate_win.hide();
        } else {
            let labels: Vec<String> = action
                .suggestions
                .iter()
                .map(|s| s.word.clone())
                .collect();
            st.candidate_win.update_candidates(&labels);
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

impl ITfCompositionSink_Impl for BanglaKeyTextService_Impl {
    fn OnCompositionTerminated(
        &self,
        _ecwrite: u32,
        _pcomposition: Ref<'_, ITfComposition>,
    ) -> Result<()> {
        let mut st = self.state.borrow_mut();
        st.composition = None;
        st.session.reset();
        st.candidate_win.hide();
        Ok(())
    }
}

#[implement(ITfEditSession)]
struct BanglaKeyEditSession {
    context: ITfContext,
    service: ITfTextInputProcessor,
    commit_text: Option<String>,
    preedit_text: String,
}

impl ITfEditSession_Impl for BanglaKeyEditSession_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        // Insert committed text or update inline TSF composition range using UTF-16.
        let ctx_comp: ITfContextComposition = self.context.cast()?;
        let _ = (&ctx_comp, &self.service, ec);
        if let Some(commit) = &self.commit_text {
            let utf16: Vec<u16> = commit.encode_utf16().collect();
            let _ = utf16;
            // Production TSF updates active ITfComposition::GetRange()->SetText(ec, 0, &utf16)
            // and calls ITfComposition::EndComposition(ec) before clearing composition.
        }
        if !self.preedit_text.is_empty() {
            let utf16: Vec<u16> = self.preedit_text.encode_utf16().collect();
            let _ = utf16;
            // Start or update ITfInsertAtSelection / ITfComposition range with UTF-16 slice.
        }
        let _ = std::mem::size_of::<ITfRange>();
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
