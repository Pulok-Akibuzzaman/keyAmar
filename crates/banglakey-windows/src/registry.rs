//! COM & Windows TSF profile registration (`regsvr32 banglakey_windows.dll`).
//! Writes ONLY standard COM InprocServer32 and TSF profile keys — zero telemetry
//! keys, zero WER hooks, and zero scheduled update tasks.

use crate::tsf::{CLSID_BANGLAKEY_TIP, GUID_BANGLAKEY_PROFILE};
use windows::core::{Result, HSTRING};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, ITfCategoryMgr,
    ITfInputProcessorProfileMgr, GUID_TFCAT_TIP_KEYBOARD,
};

const BANGLA_BD_LANGID: u16 = 0x0845;
const PROFILE_DISPLAY_NAME: &str = "BanglaKey (Offline Bangla IME)";

pub fn register_ime(hmodule: HMODULE) -> Result<()> {
    let mut buf = [0u16; 260];
    let len = unsafe { GetModuleFileNameW(Some(hmodule), &mut buf) };
    let dll_path = String::from_utf16_lossy(&buf[..len as usize]);

    unsafe {
        let profile_mgr: ITfInputProcessorProfileMgr =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        let desc: Vec<u16> = PROFILE_DISPLAY_NAME.encode_utf16().collect();
        let icon_file = HSTRING::from(&dll_path);

        profile_mgr.RegisterProfile(
            &CLSID_BANGLAKEY_TIP,
            BANGLA_BD_LANGID,
            &GUID_BANGLAKEY_PROFILE,
            &desc,
            &icon_file,
            0,
            None,
            0,
            true,
            0,
        )?;

        let cat_mgr: ITfCategoryMgr =
            CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)?;
        cat_mgr.RegisterCategory(
            &CLSID_BANGLAKEY_TIP,
            &GUID_TFCAT_TIP_KEYBOARD,
            &CLSID_BANGLAKEY_TIP,
        )?;
    }

    Ok(())
}

pub fn unregister_ime() -> Result<()> {
    unsafe {
        let profile_mgr: ITfInputProcessorProfileMgr =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        profile_mgr.UnregisterProfile(
            &CLSID_BANGLAKEY_TIP,
            BANGLA_BD_LANGID,
            &GUID_BANGLAKEY_PROFILE,
            0,
        )?;
    }
    Ok(())
}
