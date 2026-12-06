# Windows IME Guide (`banglakey-windows`)

## Architecture

Windows modern applications (Notepad, Edge, Office, UWP, browsers) interact with IMEs through the **Text Services Framework (TSF)** rather than legacy IMM32 hooks. `banglakey-windows` implements:

1. **COM In-Process Server (`banglakey_windows.dll`)**
   - Exports `DllGetClassObject`, `DllCanUnloadNow`, `DllRegisterServer`, and `DllUnregisterServer` via `banglakey.def`.
   - Uses `windows` crate `#[implement(ITfTextInputProcessor, ITfKeyEventSink, ITfCompositionSink)]`.
2. **Edit Sessions (`ITfEditSession`)**
   - All text mutations in TSF occur asynchronously or synchronously inside `DoEditSession(ec)` using UTF-16 code units (`str::encode_utf16()`).
3. **Candidate Popup (`candidate_window.rs`)**
   - Uses lightweight Win32 GDI windows (`WS_POPUP | WS_EX_NOACTIVATE`) — zero embedded browser views, zero network access.
4. **Portable Edition (`banglakey-portable.exe`)**
   - Runs directly from a USB drive without `regsvr32` or administrator privileges.

## Privacy Verification on Windows

```powershell
cargo build --release -p banglakey-windows
dumpbin /IMPORTS target\release\banglakey_windows.dll | findstr /I "ws2_32 winhttp wininet"
# Must produce zero matches.
```

## Installer & Portable Packaging

- **NSIS**: `makensis installer\windows\banglakey.nsi`
- **WiX v4**: `wix build installer\windows\banglakey.wxs -o BanglaKey-0.1.0-x64.msi`
- **Portable Zip**: `pwsh -File installer\windows\build-portable.ps1`
