//! Windows Text Services Framework (TSF) IME DLL entry points.
//!
//! Zero telemetry, zero Windows Error Reporting hooks, zero auto-update pings,
//! and zero WinHTTP/WinINet/WinSock imports.

#[cfg(windows)]
pub mod candidate_window;
#[cfg(windows)]
pub mod registry;
#[cfg(windows)]
pub mod tsf;

use banglakey_core::PrivacyGuard;

/// Compile-time assertion that offline privacy policy is active.
const _PRIVACY_TOKEN: banglakey_core::PrivacyAssertion = PrivacyGuard::assert_offline_build();

#[cfg(not(windows))]
pub fn host_target_note() -> &'static str {
    "banglakey-windows TSF COM/Win32 backend compiles on x86_64/aarch64 Windows targets."
}

#[cfg(windows)]
mod win_entry {
    use crate::registry;
    use crate::tsf::{BanglaKeyTextService, CLSID_BANGLAKEY_TIP};
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};
    use windows::core::{implement, Interface, Ref, GUID, HRESULT};
    use windows::Win32::Foundation::{CLASS_E_CLASSNOTAVAILABLE, E_POINTER, HMODULE, S_FALSE, S_OK};
    use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};

    static DLL_REF_COUNT: AtomicU32 = AtomicU32::new(0);
    static DLL_HINSTANCE: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

    pub fn increment_ref() {
        DLL_REF_COUNT.fetch_add(1, Ordering::Relaxed);
    }

    pub fn decrement_ref() {
        DLL_REF_COUNT.fetch_sub(1, Ordering::Relaxed);
    }

    pub fn module_handle() -> HMODULE {
        HMODULE(DLL_HINSTANCE.load(Ordering::Acquire))
    }

    #[implement(IClassFactory)]
    struct BanglaKeyClassFactory;

    impl IClassFactory_Impl for BanglaKeyClassFactory_Impl {
        fn CreateInstance(
            &self,
            punkouter: Ref<'_, windows::core::IUnknown>,
            riid: *const GUID,
            ppvobject: *mut *mut c_void,
        ) -> windows::core::Result<()> {
            if ppvobject.is_null() || riid.is_null() {
                return Err(E_POINTER.into());
            }
            if !punkouter.is_null() {
                return Err(windows::Win32::Foundation::CLASS_E_NOAGGREGATION.into());
            }
            let tip: windows::Win32::UI::TextServices::ITfTextInputProcessor =
                BanglaKeyTextService::new().into();
            unsafe { tip.query(riid, ppvobject).ok() }
        }

        fn LockServer(&self, flock: windows::core::BOOL) -> windows::core::Result<()> {
            if flock.as_bool() {
                increment_ref();
            } else {
                decrement_ref();
            }
            Ok(())
        }
    }

    #[no_mangle]
    pub extern "system" fn DllMain(
        hinst: HMODULE,
        reason: u32,
        _reserved: *mut c_void,
    ) -> windows::core::BOOL {
        const DLL_PROCESS_ATTACH: u32 = 1;
        if reason == DLL_PROCESS_ATTACH {
            DLL_HINSTANCE.store(hinst.0, Ordering::Release);
        }
        true.into()
    }

    #[no_mangle]
    pub unsafe extern "system" fn DllGetClassObject(
        rclsid: *const GUID,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> HRESULT {
        if rclsid.is_null() || riid.is_null() || ppv.is_null() {
            return E_POINTER;
        }
        if *rclsid != CLSID_BANGLAKEY_TIP {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
        let factory: IClassFactory = BanglaKeyClassFactory.into();
        factory.query(riid, ppv)
    }

    #[no_mangle]
    pub extern "system" fn DllCanUnloadNow() -> HRESULT {
        if DLL_REF_COUNT.load(Ordering::Relaxed) == 0 {
            S_OK
        } else {
            S_FALSE
        }
    }

    #[no_mangle]
    pub extern "system" fn DllRegisterServer() -> HRESULT {
        match registry::register_ime(module_handle()) {
            Ok(()) => S_OK,
            Err(err) => err.code(),
        }
    }

    #[no_mangle]
    pub extern "system" fn DllUnregisterServer() -> HRESULT {
        match registry::unregister_ime() {
            Ok(()) => S_OK,
            Err(err) => err.code(),
        }
    }
}
