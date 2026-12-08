Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
Name "Ambienti Codex"
OutFile "dist\Ambienti-Codex-Setup-x64.exe"
InstallDir "$LOCALAPPDATA\Programs\CodexTray"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define ARP "Software\Microsoft\Windows\CurrentVersion\Uninstall\AmbientiCodex"
!define MUI_ICON "ambienti.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\codex-tray.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Avvia Ambienti Codex"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Italian"

!macro CheckClosed name
retry_${name}:
  System::Call 'kernel32::OpenMutexW(i 0x100000, i 0, w "${name}") p.r0'
  ${If} $0 P<> 0
    System::Call 'kernel32::CloseHandle(p r0)'
    MessageBox MB_RETRYCANCEL|MB_ICONINFORMATION "Chiudi la finestra Impostazioni e scegli Esci dal menu di Ambienti Codex prima di continuare." /SD IDCANCEL IDRETRY retry_${name}
    SetErrorLevel 1
    Abort
  ${EndIf}
!macroend

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "Serve Windows a 64 bit." /SD IDOK
    Abort
  ${EndIf}
  !insertmacro CheckClosed CodexAmbientiTray
  !insertmacro CheckClosed CodexAmbientiSettings
FunctionEnd

Function un.onInit
  !insertmacro CheckClosed CodexAmbientiTray
  !insertmacro CheckClosed CodexAmbientiSettings
FunctionEnd

Section
  SetOutPath "$INSTDIR"
  File /oname=codex-tray.exe "${TRAY_EXE}"
  File /oname=vcruntime140.dll "${CRT_DLL}"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateDirectory "$SMPROGRAMS\Ambienti Codex"
  CreateShortcut "$SMPROGRAMS\Ambienti Codex\Ambienti Codex.lnk" "$INSTDIR\codex-tray.exe"
  CreateShortcut "$SMPROGRAMS\Ambienti Codex\Impostazioni proxy.lnk" "$INSTDIR\codex-tray.exe" "--settings"
  WriteRegStr HKCU "${ARP}" "DisplayName" "Ambienti Codex"
  WriteRegStr HKCU "${ARP}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${ARP}" "DisplayIcon" "$INSTDIR\codex-tray.exe"
  WriteRegStr HKCU "${ARP}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd

Section "Uninstall"
  ClearErrors
  ExecWait '"$INSTDIR\codex-tray.exe" --restore' $0
  ${If} ${Errors}
  ${OrIf} $0 != 0
    SetErrorLevel 1
    Abort "Ripristino del profilo Codex non riuscito."
  ${EndIf}
  Delete "$LOCALAPPDATA\AmbientiCodex\settings.dat"
  RMDir "$LOCALAPPDATA\AmbientiCodex"
  Delete "$SMPROGRAMS\Ambienti Codex\Ambienti Codex.lnk"
  Delete "$SMPROGRAMS\Ambienti Codex\Impostazioni proxy.lnk"
  RMDir "$SMPROGRAMS\Ambienti Codex"
  Delete "$INSTDIR\vcruntime140.dll"
  Delete "$INSTDIR\codex-tray.exe"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${ARP}"
SectionEnd

