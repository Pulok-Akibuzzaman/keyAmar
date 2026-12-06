//! COM & Windows TSF profile registration (`regsvr32 keymy_windows.dll`).
//! Writes ONLY standard COM InprocServer32 and TSF profile keys — zero telemetry
//! keys, zero WER hooks, and zero scheduled update tasks.

use crate::tsf::{CLSID_KEYMY_TIP, GUID_KEYMY_PROFILE};
use windows::core::Result;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, ITfCategoryMgr,
    ITfInputProcessorProfileMgr, GUID_TFCAT_TIP_KEYBOARD,
};

const BANGLA_BD_LANGID: u16 = 0x0845;
const PROFILE_DISPLAY_NAME: &str = "keyAmar (Offline Bangla IME)";

pub fn register_ime(hmodule: HMODULE) -> Result<()> {
    let mut buf = [0u16; 260];
    let len = unsafe { GetModuleFileNameW(Some(hmodule), &mut buf) };
    let icon_utf16: Vec<u16> = buf[..len as usize].to_vec();

    unsafe {
        let profile_mgr: ITfInputProcessorProfileMgr =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        let desc: Vec<u16> = PROFILE_DISPLAY_NAME.encode_utf16().collect();

        profile_mgr.RegisterProfile(
            &CLSID_KEYMY_TIP,
            BANGLA_BD_LANGID,
            &GUID_KEYMY_PROFILE,
            &desc,
            &icon_utf16,
            0,
            HKL::default(),
            0,
            true,
            0,
        )?;

        let cat_mgr: ITfCategoryMgr =
            CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)?;
        cat_mgr.RegisterCategory(
            &CLSID_KEYMY_TIP,
            &GUID_TFCAT_TIP_KEYBOARD,
            &CLSID_KEYMY_TIP,
        )?;
    }

    Ok(())
}

pub fn unregister_ime() -> Result<()> {
    unsafe {
        let profile_mgr: ITfInputProcessorProfileMgr =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        profile_mgr.UnregisterProfile(
            &CLSID_KEYMY_TIP,
            BANGLA_BD_LANGID,
            &GUID_KEYMY_PROFILE,
            0,
        )?;
    }
    Ok(())
}
