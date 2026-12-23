; Until 0.3.64 the app was called "aIwalk System Setup". Windows takes a new name for a new app and would keep both, so
; the copy under the old name goes first: the one this kind of installer made, then one from an .msi (found by the
; upgrade code both names share, tauri.conf.json). Sign-ins stay: they are in Credential Manager, not in the folder.
!macro NSIS_HOOK_PREINSTALL
  ReadRegStr $R0 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\aIwalk System Setup" "UninstallString"
  ${If} $R0 != ""
  ${AndIf} ${FileExists} "$LOCALAPPDATA\aIwalk System Setup\uninstall.exe"
    ExecWait '"$LOCALAPPDATA\aIwalk System Setup\uninstall.exe" /S _?=$LOCALAPPDATA\aIwalk System Setup'
    Delete "$LOCALAPPDATA\aIwalk System Setup\uninstall.exe"
    RMDir "$LOCALAPPDATA\aIwalk System Setup"
  ${EndIf}
  System::Call 'msi::MsiEnumRelatedProducts(t "{C3934D06-CE6B-50DE-8537-D415F627C8B5}", i 0, i 0, t .R1) i .R2'
  ${If} $R2 = 0
    ExecWait 'msiexec.exe /x $R1 /passive /norestart'
  ${EndIf}
!macroend
