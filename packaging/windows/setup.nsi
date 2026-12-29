; Installer for Windows. Made with: makensis packaging/windows/setup.nsi
;
; One window in Afifi's identity: a black band with the logo on the left, and on the right one
; thing to do at a time: install, wait, open. In Arabic the whole window turns around.
Unicode true
ManifestDPIAware true
ManifestSupportedOS all
!include "nsDialogs.nsh"
!include "WinMessages.nsh"
!include "LogicLib.nsh"
!define NAME "Afifi's Packaging Suite"
!define VERSION "0.8.0"
!define EXE "PackagingSuite.exe"
!define KINDS "Software\Classes"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall"
Name "${NAME}"
Caption "${NAME}"
OutFile "..\..\dist\windows\Afifis-Packaging-Suite-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Icon "app.ico"
UninstallIcon "app.ico"
XPStyle on
BrandingText " "
SubCaption 3 " "
ShowInstDetails nevershow
ShowUninstDetails nevershow
AutoCloseWindow true
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${NAME}"
VIAddVersionKey "FileDescription" "${NAME}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Afifi"

LoadLanguageFile "${NSISDIR}\Contrib\Language files\English.nlf"
LoadLanguageFile "${NSISDIR}\Contrib\Language files\Arabic.nlf"
LangString Install ${LANG_ENGLISH} "Install"
LangString Install ${LANG_ARABIC} "تثبيت"
LangString Folder ${LANG_ENGLISH} "Change the folder"
LangString Folder ${LANG_ARABIC} "تغيير المجلد"
LangString Open ${LANG_ENGLISH} "Open"
LangString Open ${LANG_ARABIC} "افتح البرنامج"
LangString Running ${LANG_ENGLISH} "The program is open. Close it, then press Retry."
LangString Running ${LANG_ARABIC} "البرنامج مفتوح. أغلقه، ثم اختر إعادة المحاولة."
LangString Remove ${LANG_ENGLISH} "Remove ${NAME}? Your projects and settings stay."
LangString Remove ${LANG_ARABIC} "هل تريد إزالة ${NAME}؟ ستبقى مشاريعك وإعداداتك."

Page custom first
Page instfiles "" working
Page custom last
UninstPage instfiles

Var Back
Var Lang
Var Scale
Var W
Var H

; ---- The window --------------------------------------------------------------------------------
; Every page is one picture (pages.py draws them), with places to click on top.

Function .onInit
  SetShellVarContext current
  ; The language of Windows: Arabic for every Arabic country.
  IntOp $0 $LANGUAGE & 0x3FF
  ${If} $0 = 1
    StrCpy $LANGUAGE ${LANG_ARABIC}
    StrCpy $Lang "ar"
  ${Else}
    StrCpy $LANGUAGE ${LANG_ENGLISH}
    StrCpy $Lang "en"
  ${EndIf}
  InitPluginsDir
  SetOutPath $PLUGINSDIR
  File "pages\*.bmp"
FunctionEnd

; A size of the design at the scale of this screen.
!macro scaled OUT V
  IntOp ${OUT} ${V} * $Scale
  IntOp ${OUT} ${OUT} / 100
!macroend

Function .onGUIInit
  System::Call 'user32::GetDC(p 0) p .r0'
  System::Call 'gdi32::GetDeviceCaps(p r0, i 88) i .r1'
  System::Call 'user32::ReleaseDC(p 0, p r0)'
  IntOp $Scale $1 * 100
  IntOp $Scale $Scale / 96
  !insertmacro scaled $W 560
  !insertmacro scaled $H 340
  ; The pictures are turned around for Arabic already, so Windows must not do it again.
  System::Call 'user32::GetWindowLong(p $HWNDPARENT, i -20) i .r0'
  IntOp $0 $0 & 0xFFBFFFFF
  System::Call 'user32::SetWindowLong(p $HWNDPARENT, i -20, i r0)'
  ; Room for the edge and the title bar.
  System::Call '*(i 0, i 0, i $W, i $H) p .r2'
  System::Call 'user32::GetWindowLong(p $HWNDPARENT, i -16) i .r3'
  System::Call 'user32::AdjustWindowRect(p r2, i r3, i 0)'
  System::Call '*$2(i .r4, i .r5, i .r6, i .r7)'
  System::Free $2
  IntOp $6 $6 - $4
  IntOp $7 $7 - $5
  System::Call 'user32::GetSystemMetrics(i 0) i .r4'
  System::Call 'user32::GetSystemMetrics(i 1) i .r5'
  IntOp $4 $4 - $6
  IntOp $4 $4 / 2
  IntOp $5 $5 - $7
  IntOp $5 $5 / 2
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i r4, i r5, i r6, i r7, i 0x14)'
  ; What NSIS has in its window is moved out of sight. It shows its buttons again on every page,
  ; so hiding them would not last.
  System::Call 'user32::GetWindow(p $HWNDPARENT, i 5) p .r0'
  ${While} $0 P<> 0
    System::Call 'user32::MoveWindow(p r0, i -2000, i -2000, i 1, i 1, i 1)'
    System::Call 'user32::GetWindow(p r0, i 2) p .r0'
  ${EndWhile}
  GetDlgItem $0 $HWNDPARENT 1018
  System::Call 'user32::MoveWindow(p r0, i 0, i 0, i $W, i $H, i 1)'
  ; Behind the pages: seen while the files are written.
  System::Call 'user32::CreateWindowEx(i 0, t "STATIC", t "", i 0x5000000E, i 0, i 0, i $W, i $H, p $HWNDPARENT, p 0, p 0, p 0) p .s'
  Pop $Back
  Push $Back
  Push "busy"
  Call show
FunctionEnd

; Puts the picture of a page on a control: push the control, then the name of the page.
Function show
  Pop $1
  Pop $0
  StrCpy $2 200
  ${If} $Scale <= 175
    StrCpy $2 175
  ${EndIf}
  ${If} $Scale <= 150
    StrCpy $2 150
  ${EndIf}
  ${If} $Scale <= 125
    StrCpy $2 125
  ${EndIf}
  ${If} $Scale <= 100
    StrCpy $2 100
  ${EndIf}
  System::Call 'user32::LoadImage(p 0, t "$PLUGINSDIR\$Lang-$1-$2.bmp", i 0, i $W, i $H, i 0x10) p .r3'
  SendMessage $0 ${STM_SETIMAGE} 0 $3
FunctionEnd

; ---- Install ----------------------------------------------------------------------------------

; A page that is all picture.
!macro page NAME
  nsDialogs::Create 1018
  Pop $0
  nsDialogs::CreateControl STATIC ${WS_CHILD}|${WS_VISIBLE}|0xE 0 0 0 $W $H ""
  Pop $0
  Push $0
  Push "${NAME}"
  Call show
!macroend

; A place to click. Its words are for people who listen to the screen; they have the colour of
; what is behind them, so nobody sees them twice.
!macro place TOP HIGH WORDS COLOR ACT
  !insertmacro scaled $1 36
  ${If} $Lang == "en"
    !insertmacro scaled $1 256
  ${EndIf}
  !insertmacro scaled $2 268
  !insertmacro scaled $3 ${TOP}
  !insertmacro scaled $4 ${HIGH}
  nsDialogs::CreateControl STATIC ${WS_CHILD}|${WS_VISIBLE}|0x100 ${WS_EX_TRANSPARENT} $1 $3 $2 $4 "${WORDS}"
  Pop $0
  SetCtlColors $0 ${COLOR} transparent
  ${NSD_OnClick} $0 ${ACT}
!macroend

Function first
  !insertmacro page "start"
  !insertmacro place 232 44 "$(Install)" 111111 install
  !insertmacro place 284 32 "$(Folder)" FFFFFF folder
  nsDialogs::Show
FunctionEnd

Function install
  Pop $0
  SendMessage $HWNDPARENT ${WM_COMMAND} 1 0
FunctionEnd

Function folder
  Pop $0
  nsDialogs::SelectFolderDialog "$(Folder)" "$INSTDIR"
  Pop $0
  ${If} $0 != error
  ${AndIf} $0 != ""
    StrCpy $INSTDIR "$0"
    ; A folder of its own, so that removing the program never touches anything else.
    StrLen $1 "${NAME}"
    StrCpy $2 "$0" "" -$1
    ${If} $2 != "${NAME}"
      StrCpy $INSTDIR "$0\${NAME}"
    ${EndIf}
  ${EndIf}
FunctionEnd

; The page of NSIS itself goes out of sight, and the picture behind it is seen.
Function working
  FindWindow $1 "#32770" "" $HWNDPARENT
  System::Call 'user32::MoveWindow(p r1, i -2000, i -2000, i 1, i 1, i 1)'
FunctionEnd

Section
  SetDetailsPrint none
  SetOutPath "$INSTDIR"
  ; Windows doesn't let go of a program that is running. Without "try", NSIS shows a message of its own first.
  SetOverwrite try
  try:
  ClearErrors
  File /oname=${EXE} "..\..\target\x86_64-pc-windows-gnu\release\tayya.exe"
  IfErrors 0 +3
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(Running)" IDRETRY try
    Quit
  SetOverwrite on
  File "project.ico"
  File "..\licenses.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortCut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${EXE}"
  CreateShortCut "$DESKTOP\${NAME}.lnk" "$INSTDIR\${EXE}"
  ; Project files open with a double click, those from before version 0.4 too.
  WriteRegStr HKCU "${KINDS}\.afbox" "" "PackagingSuite.Project"
  WriteRegStr HKCU "${KINDS}\.tayya" "" "PackagingSuite.Project"
  WriteRegStr HKCU "${KINDS}\PackagingSuite.Project" "" "${NAME} project"
  WriteRegStr HKCU "${KINDS}\PackagingSuite.Project\DefaultIcon" "" "$INSTDIR\project.ico"
  WriteRegStr HKCU "${KINDS}\PackagingSuite.Project\shell\open\command" "" '"$INSTDIR\${EXE}" "%1"'
  WriteRegStr HKCU "${UNINSTALL}\PackagingSuite" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL}\PackagingSuite" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL}\PackagingSuite" "Publisher" "Afifi"
  WriteRegStr HKCU "${UNINSTALL}\PackagingSuite" "DisplayIcon" "$INSTDIR\${EXE}"
  WriteRegStr HKCU "${UNINSTALL}\PackagingSuite" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL}\PackagingSuite" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL}\PackagingSuite" "NoRepair" 1
  ; The same program under its old name. Its settings stay; the new one copies them.
  Delete "$LOCALAPPDATA\Programs\Tayya\Tayya.exe"
  Delete "$LOCALAPPDATA\Programs\Tayya\Uninstall.exe"
  RMDir "$LOCALAPPDATA\Programs\Tayya"
  Delete "$SMPROGRAMS\Tayya.lnk"
  Delete "$DESKTOP\Tayya.lnk"
  DeleteRegKey HKCU "${KINDS}\Tayya.Project"
  DeleteRegKey HKCU "${UNINSTALL}\Tayya"
  ; Tells Windows to draw the icons of the files again.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

; ---- Done -------------------------------------------------------------------------------------

Function last
  !insertmacro page "done"
  !insertmacro place 232 44 "$(Open)" 111111 open
  nsDialogs::Show
FunctionEnd

Function open
  Pop $0
  Exec '"$INSTDIR\${EXE}"'
  SendMessage $HWNDPARENT ${WM_CLOSE} 0 0
FunctionEnd

; ---- Remove -----------------------------------------------------------------------------------

Function un.onInit
  IntOp $0 $LANGUAGE & 0x3FF
  ${If} $0 = 1
    StrCpy $LANGUAGE ${LANG_ARABIC}
  ${Else}
    StrCpy $LANGUAGE ${LANG_ENGLISH}
  ${EndIf}
  MessageBox MB_OKCANCEL|MB_ICONQUESTION "$(Remove)" /SD IDOK IDOK +2
  Quit
FunctionEnd

Section "Uninstall"
  Delete "$INSTDIR\${EXE}"
  Delete "$INSTDIR\project.ico"
  Delete "$INSTDIR\licenses.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$DESKTOP\${NAME}.lnk"
  DeleteRegKey HKCU "${KINDS}\.afbox"
  DeleteRegKey HKCU "${KINDS}\.tayya"
  DeleteRegKey HKCU "${KINDS}\PackagingSuite.Project"
  DeleteRegKey HKCU "${UNINSTALL}\PackagingSuite"
  ; Tells Windows to draw the icons of the files again.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
