Unicode true
RequestExecutionLevel user
!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"
!include "nsDialogs.nsh"
!include "x64.nsh"
!define PRODUCT "R&A Studio Velocity"
!ifndef PACKAGE_VERSION
!define PACKAGE_VERSION "1.0.0-beta"
!endif
!define VERSION "v${PACKAGE_VERSION}"
!define UNKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\RA-Studio-Velocity"
!define RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"
Name "${PRODUCT}"
Caption "${PRODUCT} ${VERSION}"
!ifdef VERIFY
OutFile "..\target\verify-setup.exe"
!else
!ifdef ANIMATED
OutFile "..\target\RA-Studio-Velocity-${PACKAGE_VERSION}-Installer.exe"
!else
OutFile "..\target\RA-Studio-Velocity-${PACKAGE_VERSION}-Setup.exe"
!endif
!endif
InstallDir "$LOCALAPPDATA\RA-Studio-Velocity"
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show
VIProductVersion "1.0.0.10"
VIAddVersionKey "ProductName" "${PRODUCT}"
VIAddVersionKey "FileDescription" "${PRODUCT} Setup"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Copyright 2026 R&A Network Dev Studio"
!define MUI_ICON "..\assets\velocity-dark.ico"
!define MUI_UNICON "..\assets\velocity-dark.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\RA-Studio.exe"
!define MUI_FINISHPAGE_RUN_TEXT "הפעלת הסטודיו"
Var desktopChoice
Var startupChoice
Var desktopBox
Var startupBox
Var health
Var appMutex
!ifndef ANIMATED
!insertmacro MUI_PAGE_WELCOME
!endif
!insertmacro MUI_PAGE_LICENSE "..\assets\LICENSE.txt"
Page custom Dependencies
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE CheckDestination
!insertmacro MUI_PAGE_DIRECTORY
Page custom Preferences SaveChoices
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Hebrew"

Function .onInit
  ${IfNot} ${RunningX64}
    MessageBox MB_ICONSTOP "נדרשת מערכת Windows בגרסת 64 סיביות." /SD IDOK
    Abort
  ${EndIf}
  System::Call 'kernel32::CreateMutexW(p 0,i 0,w "Local\RAStudioVelocity.Setup.1")p.r0 ?e'
  Pop $1
  StrCpy $appMutex $0
  ${If} $1 = 183
    MessageBox MB_ICONSTOP "ההתקנה כבר פועלת." /SD IDOK
    Abort
  ${EndIf}
  StrCpy $desktopChoice ${BST_CHECKED}
  StrCpy $startupChoice ${BST_UNCHECKED}
  SetShellVarContext current
  SetRegView 64
!ifdef ANIMATED
  InitPluginsDir
  SetOutPath "$PLUGINSDIR"
  File /oname=RA-Studio.exe "..\target\release\ra-studio.exe"
  File "..\target\runtime\vcruntime140.dll"
  File "..\target\runtime\vcruntime140_1.dll"
  ClearErrors
  ExecWait '"$PLUGINSDIR\RA-Studio.exe" --installer-intro' $0
  IfErrors stop
  StrCmp $0 42 approved
  stop:
    SetErrorLevel 1
    Abort
  approved:
!endif
FunctionEnd

Function OpenTailscale
  ExecShell "open" "https://tailscale.com/download/windows"
FunctionEnd


Function Dependencies
  !insertmacro MUI_HEADER_TEXT "בדיקת רכיבים" "אפשר להמשיך לעבוד מקומית גם בלי חיבור לרשת."
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  StrCpy $2 "$PROGRAMFILES64\Tailscale\tailscale.exe"
  IfFileExists "$2" found
  StrCpy $2 "$LOCALAPPDATA\Tailscale\tailscale.exe"
  IfFileExists "$2" found
  Goto missing
  found:
    nsExec::ExecToStack /TIMEOUT=4000 '"$2" version --short'
    Pop $0
    Pop $3
    nsExec::ExecToStack /TIMEOUT=5000 '"$2" ip -4'
    Pop $0
    Pop $4
    StrCpy $health "Tailscale מותקן אך לא מחובר"
    ${If} $0 == 0
    ${AndIf} $4 != ""
      StrCpy $health "Tailscale  $3   IPv4  $4"
    ${EndIf}
    Goto ready
  missing:
    StrCpy $health "לא זוהתה התקנת Tailscale. סנכרון ישיר דורש חיבור של שני המחשבים."
  ready:
  ${NSD_CreateLabel} 0 50u 100% 43u "$health"
  Pop $0
  ${NSD_CreateLink} 0 100u 100% 15u "הורדה או עדכון של Tailscale"
  Pop $0
  ${NSD_OnClick} $0 OpenTailscale
  nsDialogs::Show
FunctionEnd

Function Preferences
  !insertmacro MUI_HEADER_TEXT "אפשרויות התקנה" "ההתקנה חלה על המשתמש הנוכחי בלבד."
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  ${NSD_CreateCheckbox} 0 8u 100% 18u "יצירת קיצור דרך בשולחן העבודה"
  Pop $desktopBox
  ${NSD_SetState} $desktopBox $desktopChoice
  ${NSD_CreateCheckbox} 0 38u 100% 18u "הפעלת הסטודיו בכניסה ל־Windows"
  Pop $startupBox
  ${NSD_SetState} $startupBox $startupChoice
  ${NSD_CreateLabel} 0 76u 100% 50u "$INSTDIR"
  Pop $0
  nsDialogs::Show
FunctionEnd
Function SaveChoices
  ${NSD_GetState} $desktopBox $desktopChoice
  ${NSD_GetState} $startupBox $startupChoice
FunctionEnd

!macro Validate prefix
Function ${prefix}CheckDestination
  StrCpy $0 $INSTDIR 2 1
  StrCmp $0 ":\" 0 bad
  ; NSIS GetFullPathName fails for new folders on some distributions.
  System::Call 'kernel32::GetFullPathNameW(w "$INSTDIR", i ${NSIS_MAX_STRLEN}, w .r0, p 0)i.r1'
  IntCmp $1 0 bad bad +1
  IntCmp $1 ${NSIS_MAX_STRLEN} bad +1 bad
  StrLen $1 $0
  IntCmp $1 3 bad bad +1
  StrCpy $INSTDIR $0
  loop:
    System::Call 'kernel32::GetFileAttributesW(w r0)i.r1'
    ${If} $1 != -1
      IntOp $2 $1 & 0x400
      IntCmp $2 0 +1 bad bad
    ${EndIf}
    ${GetParent} "$0" $0
    StrLen $1 $0
    IntCmp $1 3 done done loop
  bad:
    MessageBox MB_ICONSTOP "יש לבחור תיקיית יישום מקומית שאינה שורש כונן או קישור." /SD IDOK
    SetErrorLevel 2
    Abort
  done:
FunctionEnd
!macroend
!insertmacro Validate ""
!insertmacro Validate "un."

!macro CheckFile name
  StrCpy $0 "$INSTDIR\${name}"
  System::Call 'kernel32::GetFileAttributesW(w r0)i.r1'
  IntCmp $1 -1 +3
    IntOp $2 $1 & 0x400
    IntCmp $2 0 +1 collision collision
!macroend

Section "Studio"
  Call CheckDestination
  IfFileExists "$INSTDIR\RA-Studio.exe" existing
  IfFileExists "$INSTDIR\RA-Studio.exe.sha256" collision
  IfFileExists "$INSTDIR\Uninstall.exe" collision
  IfFileExists "$INSTDIR\Heebo-LICENSE.txt" collision
  IfFileExists "$INSTDIR\Lucide-LICENSE.txt" collision
  IfFileExists "$INSTDIR\Media-LICENSE.txt" collision
  IfFileExists "$INSTDIR\RA-Studio-License.txt" collision
  IfFileExists "$INSTDIR\vcruntime140.dll" collision
  IfFileExists "$INSTDIR\vcruntime140_1.dll" collision
  Goto install
  existing:
    ReadRegStr $0 HKCU "${UNKEY}" "InstallLocation"
    StrCmp $0 "$INSTDIR" install
  collision:
    MessageBox MB_ICONSTOP "בתיקייה קיימים קבצים מהתקנה אחרת. יש לבחור תיקייה חדשה." /SD IDOK
    SetErrorLevel 3
    Abort
  install:
  !insertmacro CheckFile "RA-Studio.exe"
  !insertmacro CheckFile "RA-Studio.exe.sha256"
  !insertmacro CheckFile "Uninstall.exe"
  !insertmacro CheckFile "Heebo-LICENSE.txt"
  !insertmacro CheckFile "Lucide-LICENSE.txt"
  !insertmacro CheckFile "Media-LICENSE.txt"
  !insertmacro CheckFile "RA-Studio-License.txt"
  !insertmacro CheckFile "vcruntime140.dll"
  !insertmacro CheckFile "vcruntime140_1.dll"
  SetOutPath "$INSTDIR"
  SetOverwrite on
  DetailPrint "התקנת הסטודיו והמשאבים"
  File /oname=RA-Studio.exe.sha256 "..\target\release\ra-studio.exe.sha256"
!ifdef ANIMATED
  ClearErrors
  CopyFiles /SILENT /FILESONLY "$PLUGINSDIR\RA-Studio.exe" "$INSTDIR"
  IfErrors 0 +3
    SetErrorLevel 4
    Abort
!else
  File /oname=RA-Studio.exe "..\target\release\ra-studio.exe"
!endif
  File /oname=RA-Studio-License.txt "..\assets\LICENSE.txt"
  File "..\assets\Heebo-LICENSE.txt"
  File "..\assets\Lucide-LICENSE.txt"
  File "..\assets\Media-LICENSE.txt"
!ifdef ANIMATED
  ClearErrors
  CopyFiles /SILENT /FILESONLY "$PLUGINSDIR\vcruntime140*.dll" "$INSTDIR"
  IfErrors 0 +3
    SetErrorLevel 4
    Abort
!else
  File "..\target\runtime\vcruntime140.dll"
  File "..\target\runtime\vcruntime140_1.dll"
!endif
  WriteUninstaller "$INSTDIR\Uninstall.exe"
!ifndef VERIFY
  CreateDirectory "$SMPROGRAMS\RA-Studio-Velocity"
  CreateShortcut "$SMPROGRAMS\RA-Studio-Velocity\R&A Studio Velocity.lnk" "$INSTDIR\RA-Studio.exe" "" "$INSTDIR\RA-Studio.exe" 0
  ExecWait '"$INSTDIR\RA-Studio.exe" --stamp-velocity-link "$SMPROGRAMS\RA-Studio-Velocity\R&A Studio Velocity.lnk"' $0
  ${If} $0 != 0
    DetailPrint "Velocity shortcut identity unavailable"
  ${EndIf}
  ${If} $desktopChoice == ${BST_CHECKED}
    CreateShortcut "$DESKTOP\R&A Studio Velocity.lnk" "$INSTDIR\RA-Studio.exe" "" "$INSTDIR\RA-Studio.exe" 0
  ExecWait '"$INSTDIR\RA-Studio.exe" --stamp-velocity-link "$DESKTOP\R&A Studio Velocity.lnk"' $0
  ${If} $0 != 0
    DetailPrint "Velocity shortcut identity unavailable"
  ${EndIf}
    WriteRegDWORD HKCU "${UNKEY}" "Desktop" 1
  ${EndIf}
  ${If} $startupChoice == ${BST_CHECKED}
    WriteRegStr HKCU "${RUNKEY}" "RAStudioVelocity" '"$INSTDIR\RA-Studio.exe"'
  ${Else}
    DeleteRegValue HKCU "${RUNKEY}" "RAStudioVelocity"
  ${EndIf}
  WriteRegStr HKCU "${UNKEY}" "DisplayName" "${PRODUCT}"
  WriteRegStr HKCU "${UNKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNKEY}" "Publisher" "R&A Network Dev Studio"
  WriteRegStr HKCU "${UNKEY}" "DisplayIcon" "$INSTDIR\RA-Studio.exe"
  WriteRegStr HKCU "${UNKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNKEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegDWORD HKCU "${UNKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNKEY}" "NoRepair" 1
!endif
SectionEnd

Section "Uninstall"
  SetShellVarContext current
  SetRegView 64
  Call un.CheckDestination
  ClearErrors
  Delete "$INSTDIR\RA-Studio.exe"
  Delete "$INSTDIR\RA-Studio.exe.sha256"
  IfErrors 0 removed
    MessageBox MB_ICONSTOP "יש לסגור את הסטודיו ממגש המערכת ולנסות שוב." /SD IDOK
    SetErrorLevel 4
    Abort
  removed:
  Delete "$INSTDIR\vcruntime140_1.dll"
  Delete "$INSTDIR\vcruntime140.dll"
  Delete "$INSTDIR\Heebo-LICENSE.txt"
  Delete "$INSTDIR\Lucide-LICENSE.txt"
  Delete "$INSTDIR\Media-LICENSE.txt"
  Delete "$INSTDIR\RA-Studio-License.txt"
!ifndef VERIFY
  ReadRegStr $0 HKCU "${UNKEY}" "InstallLocation"
  ${If} $0 == "$INSTDIR"
    Delete "$SMPROGRAMS\RA-Studio-Velocity\R&A Studio Velocity.lnk"
    RMDir "$SMPROGRAMS\RA-Studio-Velocity"
    ReadRegDWORD $1 HKCU "${UNKEY}" "Desktop"
    ${If} $1 == 1
      Delete "$DESKTOP\R&A Studio Velocity.lnk"
    ${EndIf}
    ReadRegStr $1 HKCU "${RUNKEY}" "RAStudioVelocity"
    ${If} $1 == '"$INSTDIR\RA-Studio.exe"'
      DeleteRegValue HKCU "${RUNKEY}" "RAStudioVelocity"
    ${EndIf}
    DeleteRegKey HKCU "${UNKEY}"
  ${EndIf}
!endif
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
SectionEnd
