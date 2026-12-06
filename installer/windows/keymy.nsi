; keyAmar Windows TSF IME Installer (NSIS)
; Zero telemetry, zero auto-update tasks, 100% offline.

!include "MUI2.nsh"

!define MUI_ICON "..\..\assets\keyamar-icon.ico"
!define MUI_UNICON "..\..\assets\keyamar-icon.ico"

Name "keyAmar — Bangla Vasha (Offline Bangla IME)"
OutFile "keyAmar-Setup-0.1.0-x64.exe"
InstallDir "$PROGRAMFILES64\keyAmar"
RequestExecutionLevel admin

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "..\..\LICENSE-MIT"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "keyAmar TSF IME" SecMain
    SetOutPath "$INSTDIR"
    File "..\..\target\release\keymy_windows.dll"
    File "..\..\target\release\keymy-portable.exe"
    File "..\..\PRIVACY.md"
    File "..\..\LICENSE-MIT"
    File "..\..\LICENSE-APACHE"

    ; Register COM InprocServer32 and Windows TSF keyboard profile
    ExecWait '"$SYSDIR\regsvr32.exe" /s "$INSTDIR\keymy_windows.dll"'

    WriteUninstaller "$INSTDIR\Uninstall.exe"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\keyAmar" "DisplayName" "keyAmar (Offline Bangla IME)"
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\keyAmar" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\keyAmar" "Publisher" "keyAmar Open Source"
SectionEnd

Section "Uninstall"
    ExecWait '"$SYSDIR\regsvr32.exe" /u /s "$INSTDIR\keymy_windows.dll"'
    Delete "$INSTDIR\keymy_windows.dll"
    Delete "$INSTDIR\keymy-portable.exe"
    Delete "$INSTDIR\PRIVACY.md"
    Delete "$INSTDIR\LICENSE-MIT"
    Delete "$INSTDIR\LICENSE-APACHE"
    Delete "$INSTDIR\Uninstall.exe"
    RMDir "$INSTDIR"
    DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\keyAmar"
SectionEnd
