Target amd64-unicode
!include MUI2.nsh
!define NAME "Assistente OSSK"
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\AssistenteOSSK"
Name "${NAME} (experimental)"
OutFile "${OUT}"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\Assistente OSSK"
SetCompressor /SOLID lzma
ManifestDPIAware true
BrandingText "Experimental, sem assinatura digital"
!define MUI_ICON "assistente.ico"
!define MUI_UNICON "assistente.ico"
!define MUI_WELCOMEPAGE_TEXT "Este programa é experimental e mexe de verdade no mouse e no teclado.$\r$\n$\r$\nEsc duas vezes para tudo.$\r$\n$\r$\nEle instala só para o seu usuário e não precisa de administrador."
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\assistente.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir o assistente agora"
!define MUI_FINISHPAGE_SHOWREADME "$INSTDIR\LEIA-ME.txt"
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Ler como usar"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "PortugueseBR"

!macro CloseRunning
  FindWindow $0 "OsskJanela" "Assistente OSSK (experimental)"
  ${If} $0 <> 0
    ; 111 ends this version. The first one ended with WM_CLOSE.
    SendMessage $0 ${WM_COMMAND} 111 0 /TIMEOUT=3000
    Sleep 700
    SendMessage $0 ${WM_CLOSE} 0 0 /TIMEOUT=3000
    Sleep 1200
  ${EndIf}
!macroend

; With the extension on, Chrome keeps the program running as a relay. A program that runs
; cannot be written over, but it can take another name; the new one erases it later.
!macro StepAside
  Delete "$INSTDIR\assistente-antigo-*.exe"
  ${If} ${FileExists} "$INSTDIR\assistente.exe"
    System::Call 'kernel32::GetTickCount()i.r1'
    ClearErrors
    Delete "$INSTDIR\assistente.exe"
    ${If} ${FileExists} "$INSTDIR\assistente.exe"
      Rename "$INSTDIR\assistente.exe" "$INSTDIR\assistente-antigo-$1.exe"
    ${EndIf}
    ClearErrors
  ${EndIf}
!macroend

Section
  !insertmacro CloseRunning
  !insertmacro StepAside
  SetOutPath "$INSTDIR\voz"
  Delete "$INSTDIR\voz\whisper-cli.exe"
  File "${FILES}\voz\*"
  SetOutPath "$INSTDIR"
  File "${FILES}\assistente.exe" "${FILES}\LICENCAS.txt" "${FILES}\LEIA-ME.txt"
  SetOutPath "$INSTDIR\extensao"
  File "${FILES}\extensao\*"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\desinstalar.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\assistente.exe"
  CreateShortcut "$DESKTOP\${NAME}.lnk" "$INSTDIR\assistente.exe"
  WriteRegStr HKCU "${KEY}" "DisplayName" "${NAME} (experimental)"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "1.4.0"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\assistente.exe"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\desinstalar.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\desinstalar.exe" /S'
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  !insertmacro CloseRunning
  Delete "$INSTDIR\voz\*"
  RMDir "$INSTDIR\voz"
  Delete "$INSTDIR\extensao\*"
  RMDir "$INSTDIR\extensao"
  DeleteRegKey HKCU "Software\Google\Chrome\NativeMessagingHosts\br.ossk.assistente"
  !insertmacro StepAside
  FindFirst $2 $3 "$INSTDIR\assistente-antigo-*.exe"
  ${DoWhile} $3 != ""
    Rename "$INSTDIR\$3" "$TEMP\$3"
    FindNext $2 $3
  ${Loop}
  FindClose $2
  Delete "$INSTDIR\LICENCAS.txt"
  Delete "$INSTDIR\LEIA-ME.txt"
  Delete "$INSTDIR\desinstalar.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$DESKTOP\${NAME}.lnk"
  ; The voice model and the preferences, which only this program uses.
  RMDir /r "$LOCALAPPDATA\OSSK Assistente"
  DeleteRegKey HKCU "${KEY}"
SectionEnd
