Unicode true
SetCompressor /SOLID lzma
!include "MUI2.nsh"
Name "Android Desktop"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\AndroidDesktop"
RequestExecutionLevel user
!define UN "Software\Microsoft\Windows\CurrentVersion\Uninstall\AndroidDesktop"
!define APK "Software\Classes\SystemFileAssociations\.apk\shell\AndroidDesktop"
!define MUI_FINISHPAGE_RUN "$INSTDIR\bin\Android Emulator.exe"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "license.txt"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Arabic"
!insertmacro MUI_LANGUAGE "English"
!include "FileFunc.nsh"
Function .onInit
  ReadRegStr $0 HKCU "${UN}" "UninstallString"
  StrCmp $0 "" done
  MessageBox MB_YESNO|MB_ICONQUESTION "توجد نسخة مثبتة. هل تريد استبدالها؟ بياناتك ستبقى." /SD IDYES IDYES replace
  Abort
  replace:
  ; "C:\path\uninstall.exe" -> C:\path (older builds keep the default folder)
  StrCpy $1 $0 1
  StrCmp $1 '"' 0 done
  StrCpy $0 $0 -1 1
  ${GetParent} $0 $INSTDIR
  done:
FunctionEnd
Section
  nsExec::Exec 'taskkill /F /IM "Android Manager.exe" /IM "Android Emulator.exe" /IM windowbridge-runtime.exe'
  Sleep 1000
  SetOutPath "$INSTDIR\bin"
  File "/oname=Android Manager.exe" "${BIN}/windowbridge.exe"
  File "/oname=Android Emulator.exe" "${BIN}/android-emulator.exe"
  File "${BIN}/windowbridge-runtime.exe"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  ; remove the extra shortcut made by earlier test builds
  Delete "$SMPROGRAMS\Android Desktop\Android First Setup.lnk"
  CreateDirectory "$SMPROGRAMS\Android Desktop"
  CreateShortcut "$SMPROGRAMS\Android Desktop\Android Emulator.lnk" "$INSTDIR\bin\Android Emulator.exe"
  CreateShortcut "$SMPROGRAMS\Android Desktop\Android Manager.lnk" "$INSTDIR\bin\Android Manager.exe"
  CreateShortcut "$DESKTOP\Android Emulator.lnk" "$INSTDIR\bin\Android Emulator.exe"
  CreateShortcut "$DESKTOP\Android Manager.lnk" "$INSTDIR\bin\Android Manager.exe"
  WriteRegStr HKCU "${UN}" "DisplayName" "Android Desktop"
  WriteRegStr HKCU "${UN}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UN}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${APK}" "" "Install with Android Manager"
  WriteRegStr HKCU "${APK}\command" "" '"$INSTDIR\bin\Android Manager.exe" "%1"'
SectionEnd
Section "Uninstall"
  Delete "$SMPROGRAMS\Android Desktop\Android Emulator.lnk"
  Delete "$SMPROGRAMS\Android Desktop\Android Manager.lnk"
  RMDir "$SMPROGRAMS\Android Desktop"
  Delete "$DESKTOP\Android Emulator.lnk"
  Delete "$DESKTOP\Android Manager.lnk"
  Delete "$INSTDIR\bin\Android Emulator.exe"
  Delete "$INSTDIR\bin\Android Manager.exe"
  Delete "$INSTDIR\bin\windowbridge-runtime.exe"
  RMDir "$INSTDIR\bin"
  RMDir /r "$INSTDIR\assets"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "${UN}"
  DeleteRegKey HKCU "${APK}"
SectionEnd
