; Installeur Windows de BanaNats.
;   makensis -DVERSION=1.2.3 -DSOURCE=bananats.exe -DOUTPUT=installeur.exe bananats.nsi
; Les chemins partent du dossier de ce fichier.

Unicode true
SetCompressor /SOLID lzma

!ifndef VERSION
  !define VERSION "0.0.0"
!endif
!ifndef SOURCE
  !define SOURCE "..\target\release\bananats.exe"
!endif
!ifndef OUTPUT
  !define OUTPUT "bananats-installer.exe"
!endif

!define REGISTRE "Software\Microsoft\Windows\CurrentVersion\Uninstall\BanaNats"

!include "MUI2.nsh"
!include "FileFunc.nsh"

Name "BanaNats"
OutFile "${OUTPUT}"
; pour l'utilisateur courant : aucun droit d'administrateur à demander
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\BanaNats"
InstallDirRegKey HKCU "${REGISTRE}" "InstallLocation"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "BanaNats"
VIAddVersionKey "FileDescription" "Installeur de BanaNats"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Domaine public"

!define MUI_ICON "..\crates\app\assets\icon.ico"
!define MUI_UNICON "..\crates\app\assets\icon.ico"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\bananats.exe"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "French"

Section "BanaNats"
  SetOutPath "$INSTDIR"
  ClearErrors
  File "/oname=bananats.exe" "${SOURCE}"
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONSTOP "BanaNats est ouvert. Fermez-le, puis relancez l'installation." /SD IDOK
    Abort
  ${EndIf}
  WriteUninstaller "$INSTDIR\desinstaller.exe"

  CreateShortcut "$SMPROGRAMS\BanaNats.lnk" "$INSTDIR\bananats.exe"
  CreateShortcut "$DESKTOP\BanaNats.lnk" "$INSTDIR\bananats.exe"

  WriteRegStr HKCU "${REGISTRE}" "DisplayName" "BanaNats"
  WriteRegStr HKCU "${REGISTRE}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${REGISTRE}" "DisplayIcon" "$INSTDIR\bananats.exe"
  WriteRegStr HKCU "${REGISTRE}" "Publisher" "BanaNats"
  WriteRegStr HKCU "${REGISTRE}" "URLInfoAbout" "https://github.com/clmvlt/BanaNats"
  WriteRegStr HKCU "${REGISTRE}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${REGISTRE}" "UninstallString" '"$INSTDIR\desinstaller.exe"'
  WriteRegStr HKCU "${REGISTRE}" "QuietUninstallString" '"$INSTDIR\desinstaller.exe" /S'
  WriteRegDWORD HKCU "${REGISTRE}" "NoModify" 1
  WriteRegDWORD HKCU "${REGISTRE}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${REGISTRE}" "EstimatedSize" "$0"
SectionEnd

; les connexions enregistrées, dans %LOCALAPPDATA%\bananats, sont gardées
Section "Uninstall"
  ClearErrors
  Delete "$INSTDIR\bananats.exe"
  ${If} ${Errors}
    MessageBox MB_OK|MB_ICONSTOP "BanaNats est ouvert. Fermez-le, puis recommencez." /SD IDOK
    Abort
  ${EndIf}
  Delete "$INSTDIR\desinstaller.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\BanaNats.lnk"
  Delete "$DESKTOP\BanaNats.lnk"
  DeleteRegKey HKCU "${REGISTRE}"
SectionEnd
