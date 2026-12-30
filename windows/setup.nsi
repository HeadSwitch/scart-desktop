; Installation fuer Windows: nur fuer den eigenen Benutzer, deshalb ohne Frage nach dem Administrator.
; Aufruf ueber build-windows.sh, das VERSION, FILES und OUT mitgibt.
Unicode true
!include MUI2.nsh
!include FileFunc.nsh
Name "Scart"
OutFile "${OUT}"
InstallDir "$LOCALAPPDATA\Programs\Scart"
RequestExecutionLevel user
ManifestDPIAware true
SetCompressor /SOLID lzma
BrandingText "Scart ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Scart"
VIAddVersionKey "FileDescription" "Scart Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "GPL-3.0"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\Scart"
!define MUI_ICON "..\assets\scart.ico"
!define MUI_UNICON "..\assets\scart.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "side.bmp"
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "side.bmp"
!define MUI_WELCOMEPAGE_TITLE "$(HELLO)"
!define MUI_WELCOMEPAGE_TEXT "$(INTRO)"
!define MUI_FINISHPAGE_TITLE "$(DONE)"
!define MUI_FINISHPAGE_TEXT "$(OUTRO)"
!define MUI_FINISHPAGE_RUN_TEXT "$(OPEN)"
!define MUI_FINISHPAGE_RUN "$INSTDIR\scart.exe"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "German"
LangString HELLO ${LANG_ENGLISH} "Scart ${VERSION}"
LangString HELLO ${LANG_GERMAN} "Scart ${VERSION}"
LangString INTRO ${LANG_ENGLISH} "Movies, series and live TV in one calm place.$\r$\n$\r$\nScart is installed just for you, so you don't need to be an administrator."
LangString INTRO ${LANG_GERMAN} "Filme, Serien und Live-TV an einem ruhigen Ort.$\r$\n$\r$\nScart wird nur für dich installiert, dafür brauchst du kein Administrator zu sein."
LangString DONE ${LANG_ENGLISH} "Ready"
LangString DONE ${LANG_GERMAN} "Fertig"
LangString OUTRO ${LANG_ENGLISH} "You find Scart in the Start menu."
LangString OUTRO ${LANG_GERMAN} "Du findest Scart im Startmenü."
LangString OPEN ${LANG_ENGLISH} "Open Scart now"
LangString OPEN ${LANG_GERMAN} "Scart jetzt öffnen"
LangString RUNNING ${LANG_ENGLISH} "Scart is still running. Please close it and try again."
LangString RUNNING ${LANG_GERMAN} "Scart läuft noch. Bitte schließen und noch einmal versuchen."
LangString NEED64 ${LANG_ENGLISH} "Scart needs a 64-bit version of Windows 10 or later."
LangString NEED64 ${LANG_GERMAN} "Scart braucht Windows 10 oder neuer in der 64-Bit-Fassung."

; Laeuft Scart, laesst sich seine Datei nicht zum Schreiben oeffnen.
!macro CLOSED
  ${Do}
    ${IfNot} ${FileExists} "$INSTDIR\scart.exe"
      ${ExitDo}
    ${EndIf}
    ClearErrors
    FileOpen $0 "$INSTDIR\scart.exe" a
    ${IfNot} ${Errors}
      FileClose $0
      ${ExitDo}
    ${EndIf}
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(RUNNING)" /SD IDCANCEL IDRETRY +2
    Abort
  ${Loop}
!macroend

!include LogicLib.nsh
!include x64.nsh
!include WinVer.nsh
Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_OK|MB_ICONSTOP "$(NEED64)" /SD IDOK
    Abort
  ${EndIf}
FunctionEnd

Section
  !insertmacro CLOSED
  SetOutPath "$INSTDIR"
  File "${FILES}\scart.exe"
  File "${FILES}\libmpv-2.dll"
  File "${FILES}\LICENSES.txt"
  SetOutPath "$INSTDIR\novulkan"
  File "${FILES}\novulkan\vulkan-1.dll"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Scart.lnk" "$INSTDIR\scart.exe"
  ; Damit Scart unter "Oeffnen mit" steht. Zum Standard macht es sich nicht.
  WriteRegStr HKCU "Software\Classes\Applications\scart.exe\shell\open\command" "" '"$INSTDIR\scart.exe" "%1"'
  !macro TYPE EXT
    WriteRegStr HKCU "Software\Classes\Applications\scart.exe\SupportedTypes" "${EXT}" ""
  !macroend
  !insertmacro TYPE ".mkv"
  !insertmacro TYPE ".mp4"
  !insertmacro TYPE ".m4v"
  !insertmacro TYPE ".mov"
  !insertmacro TYPE ".avi"
  !insertmacro TYPE ".webm"
  !insertmacro TYPE ".ts"
  !insertmacro TYPE ".m2ts"
  !insertmacro TYPE ".mpg"
  !insertmacro TYPE ".mpeg"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "Scart"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\scart.exe"
  WriteRegStr HKCU "${UNINSTALL}" "Publisher" "HeadSwitch"
  WriteRegStr HKCU "${UNINSTALL}" "URLInfoAbout" "https://headswitch.github.io/scart-desktop/"
  WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" $0
SectionEnd

; Verlauf und Zugaenge bleiben, falls jemand Scart wieder installiert.
Section Uninstall
  !insertmacro CLOSED
  Delete "$INSTDIR\scart.exe"
  Delete "$INSTDIR\libmpv-2.dll"
  Delete "$INSTDIR\LICENSES.txt"
  Delete "$INSTDIR\novulkan\vulkan-1.dll"
  RMDir "$INSTDIR\novulkan"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Scart.lnk"
  DeleteRegKey HKCU "Software\Classes\Applications\scart.exe"
  DeleteRegKey HKCU "${UNINSTALL}"
SectionEnd
