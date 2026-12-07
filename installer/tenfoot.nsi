; Tenfoot installer (plan-amendments "Installer"). One per-user installer for the
; launcher and the daemon; no admin rights needed. Build with installer\build.ps1,
; which signs when a certificate is configured and says so when it is not.
;
;   makensis /DSTAGE=<folder> /DVERSION=<x.y.z> /DOUTFILE=<exe> [/DSIGN_SCRIPT=<cmd>] tenfoot.nsi
;
; STAGE holds what `npm run dist` prepares (see installer\README.md):
;   tenfoot.exe      the launcher window (Tauri)
;   launcherd.exe    the daemon, which starts the launcher window
;   launcherctl.exe  the command-line tool
;   setup\           scripts\setup\*.ps1 and SetupCommon.psm1 (component installers)
;
; Install:   %LOCALAPPDATA%\Programs\Tenfoot, an uninstall entry under HKCU, a Start
;            menu shortcut; WebView2 is installed first if missing (the setup wizard
;            draws with it); at the end the setup wizard starts.
; Uninstall: first `launcherctl shell off` and `launcherctl autolaunch off`, then a
;            safety net that removes any Winlogon Shell value, Run entry or scheduled
;            task still pointing into the install folder, then the files. Settings in
;            %APPDATA%\tv-launcher are kept unless the person asks to remove them.

Unicode true
ManifestDPIAware true
SetCompressor /SOLID lzma

!ifndef VERSION
  !define VERSION "0.1.0"
!endif
!ifndef STAGE
  !define STAGE "..\dist\tenfoot"
!endif
!ifndef OUTFILE
  !define OUTFILE "..\dist\Tenfoot-Setup-${VERSION}.exe"
!endif

!define APP "Tenfoot"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Tenfoot"
!define WINLOGON_KEY "Software\Microsoft\Windows NT\CurrentVersion\Winlogon"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define WEBVIEW2_GUID "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
!define UNINSTALLER "Uninstall Tenfoot.exe"

; Signing (installer\build.ps1 passes SIGN_SCRIPT only when a certificate is set).
; %1 is the file to sign; the uninstaller is signed before it is packed (NSIS 3.08+).
!ifdef SIGN_SCRIPT
  !finalize '"${SIGN_SCRIPT}" "%1"' = 0
  !uninstfinalize '"${SIGN_SCRIPT}" "%1"' = 0
!endif

Name "${APP}"
OutFile "${OUTFILE}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Tenfoot"
InstallDirRegKey HKCU "Software\Tenfoot" "InstallDir"
BrandingText "${APP} ${VERSION}"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APP}"
VIAddVersionKey "FileDescription" "${APP} installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "${APP}"

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "StrFunc.nsh"
${UnStrStr}

!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Start Tenfoot setup now"
!define MUI_FINISHPAGE_RUN_FUNCTION StartSetupWizard

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

; ---------------------------------------------------------------- install

Function StopRunning
  ; An update replaces running files: stop this user's copies first.
  nsExec::ExecToLog 'taskkill /F /IM launcherd.exe'
  Pop $0
  nsExec::ExecToLog 'taskkill /F /IM tenfoot.exe'
  Pop $0
FunctionEnd

Function EnsureWebView2
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_GUID}" "pv"
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    ReadRegStr $0 HKCU "Software\Microsoft\EdgeUpdate\Clients\${WEBVIEW2_GUID}" "pv"
  ${EndIf}
  ${If} $0 == ""
  ${OrIf} $0 == "0.0.0.0"
    DetailPrint "Installing the WebView2 Runtime (Tenfoot draws its screen with it)..."
    nsExec::ExecToLog 'powershell.exe -NoProfile -ExecutionPolicy Bypass -File "$INSTDIR\setup\Install-WebView2.ps1"'
    Pop $0
    ${If} $0 != "0"
      MessageBox MB_ICONEXCLAMATION|MB_OK "Tenfoot needs the Microsoft Edge WebView2 Runtime, and it could not be installed (code $0).$\r$\n$\r$\nOn another computer, download the Evergreen Standalone Installer from developer.microsoft.com/microsoft-edge/webview2 and run it here." /SD IDOK
    ${EndIf}
  ${EndIf}
FunctionEnd

Function StartSetupWizard
  ; The daemon starts the launcher window, which opens the setup wizard.
  Exec '"$INSTDIR\launcherd.exe" --setup'
FunctionEnd

Section "Tenfoot" SecMain
  SectionIn RO
  Call StopRunning

  SetOutPath "$INSTDIR"
  File "${STAGE}\tenfoot.exe"
  File "${STAGE}\launcherd.exe"
  File "${STAGE}\launcherctl.exe"
  SetOutPath "$INSTDIR\setup"
  File "${STAGE}\setup\*.ps1"
  File "${STAGE}\setup\*.psm1"
  SetOutPath "$INSTDIR\resources\icons"
  File "${STAGE}\resources\icons\*.svg"
  SetOutPath "$INSTDIR"

  WriteUninstaller "$INSTDIR\${UNINSTALLER}"
  WriteRegStr HKCU "Software\Tenfoot" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${APP}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\tenfoot.exe"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\${UNINSTALLER}"'
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\${UNINSTALLER}" /S'
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1

  CreateShortCut "$SMPROGRAMS\${APP}.lnk" "$INSTDIR\launcherd.exe" "" "$INSTDIR\tenfoot.exe" 0

  Call EnsureWebView2
SectionEnd

; -------------------------------------------------------------- uninstall

; Removes every value of the Run key whose command points into the install folder.
Function un.RemoveRunEntries
  StrCpy $R0 0
  loop:
    EnumRegValue $R1 HKCU "${RUN_KEY}" $R0
    StrCmp $R1 "" done
    ReadRegStr $R2 HKCU "${RUN_KEY}" $R1
    ${UnStrStr} $R3 $R2 "$INSTDIR"
    ${If} $R3 != ""
      DetailPrint "Removing start-up entry $R1"
      DeleteRegValue HKCU "${RUN_KEY}" $R1
    ${Else}
      IntOp $R0 $R0 + 1
    ${EndIf}
    Goto loop
  done:
FunctionEnd

Section "Uninstall"
  ; Refuse to delete a folder that is not Tenfoot's (e.g. after /D=C:\).
  StrCpy $0 "$INSTDIR" "" -7
  ${If} $0 != "Tenfoot"
    MessageBox MB_ICONSTOP|MB_OK "This uninstaller is not in a Tenfoot folder ($INSTDIR). Nothing was removed." /SD IDOK
    Abort
  ${EndIf}

  ; 1. Give the desktop back and stop starting Tenfoot at sign-in (acceptance test T22).
  DetailPrint "Turning shell mode off..."
  nsExec::ExecToLog '"$INSTDIR\launcherctl.exe" shell off'
  Pop $1
  DetailPrint "Turning start at sign-in off..."
  nsExec::ExecToLog '"$INSTDIR\launcherctl.exe" autolaunch off'
  Pop $2

  ; 2. Safety net, in case launcherctl failed or the daemon was broken: remove
  ;    anything of this user's that still starts the launcher from this folder.
  ReadRegStr $3 HKCU "${WINLOGON_KEY}" "Shell"
  ${UnStrStr} $4 $3 "$INSTDIR"
  ${If} $4 != ""
    DetailPrint "Removing the Tenfoot shell setting (Explorer comes back at the next sign-in)"
    DeleteRegValue HKCU "${WINLOGON_KEY}" "Shell"
  ${EndIf}
  Call un.RemoveRunEntries
  nsExec::ExecToLog `powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "Get-ScheduledTask -ErrorAction SilentlyContinue | Where-Object { @($$_.Actions | Where-Object { $$_.Execute -like '$INSTDIR\*' }).Count -gt 0 } | Unregister-ScheduledTask -Confirm:$$false"`
  Pop $5
  ${If} $1 != "0"
  ${OrIf} $2 != "0"
    ; Shell Launcher (some Windows editions) can only be undone with admin rights.
    MessageBox MB_ICONEXCLAMATION|MB_OK "Tenfoot could not confirm that shell mode and start at sign-in are off (codes $1, $2). The per-user settings were removed anyway.$\r$\n$\r$\nIf this computer used Shell Launcher, an administrator must turn it off for this account." /SD IDOK
  ${EndIf}

  ; 3. Stop it and remove the files.
  nsExec::ExecToLog 'taskkill /F /IM launcherd.exe'
  Pop $0
  nsExec::ExecToLog 'taskkill /F /IM tenfoot.exe'
  Pop $0
  Delete "$SMPROGRAMS\${APP}.lnk"
  RMDir /r "$INSTDIR"
  DeleteRegKey HKCU "${UNINST_KEY}"
  DeleteRegKey HKCU "Software\Tenfoot"

  ; 4. Settings, tiles, icons and browser sign-ins are kept unless asked (never in silent mode).
  MessageBox MB_YESNO|MB_ICONQUESTION "Also delete Tenfoot's settings, apps and sign-ins?$\r$\n$\r$\nChoose No to keep them for a later reinstall." /SD IDNO IDNO keep
    RMDir /r "$APPDATA\tv-launcher"
  keep:
SectionEnd
