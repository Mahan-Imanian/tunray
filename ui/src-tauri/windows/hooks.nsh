; Installs the VPN-mode service after the files are copied and removes it before they are deleted (runs as admin).

; hooks-x86.nsh and hooks-arm64.nsh set this for their installers.
!ifndef TUNRAY_ARCH
  !define TUNRAY_ARCH "x64"
!endif

; The processor a program is built for, from its header: 0x8664 is x64, 0xAA64 is ARM64. 0 without the file.
!macro TUNRAY_MACHINE FILE OUT
  StrCpy ${OUT} 0
  ClearErrors
  FileOpen $R7 "${FILE}" r
  ${IfNot} ${Errors}
    FileSeek $R7 60
    FileReadWord $R7 ${OUT}
    IntOp ${OUT} ${OUT} + 4
    FileSeek $R7 ${OUT}
    FileReadWord $R7 ${OUT}
    FileClose $R7
  ${EndIf}
!macroend

; Each installer is for one kind of processor, and says which file to take on another one.
; An update never stops here: a copy already on this PC keeps the kind it was installed as.
!macro TUNRAY_CHECK_PC
  ${GetParameters} $R8
  ClearErrors
  ${GetOptions} $R8 "/UPDATE" $R9
  ${If} ${Errors}
    ${If} ${IsNativeARM64}
      StrCpy $R9 "arm64"
    ${ElseIf} ${RunningX64}
      StrCpy $R9 "x64"
    ${Else}
      StrCpy $R9 "x86"
    ${EndIf}
    !if "${TUNRAY_ARCH}" == "x64"
      ; winget updates with /S alone, so the x64 copy an ARM PC already has can be updated that way too.
      ${If} ${Silent}
      ${AndIf} $R9 == "arm64"
        !insertmacro TUNRAY_MACHINE "$INSTDIR\tunrayd.exe" $R8
        ${If} $R8 = 0x8664
          StrCpy $R9 "x64"
        ${EndIf}
      ${EndIf}
    !endif
    ${If} $R9 != "${TUNRAY_ARCH}"
      MessageBox MB_ICONSTOP|MB_OK "This TunRay installer is for ${TUNRAY_ARCH} Windows, and this PC runs $R9 Windows.$\r$\n$\r$\nDownload the file ending in $R9-setup.exe instead." /SD IDOK
      SetErrorLevel 3
      Quit
    ${EndIf}
  ${EndIf}
  ClearErrors
!macroend

; Before the first page. A silent install has no pages, so the same check is also its first section.
!define MUI_CUSTOMFUNCTION_GUIINIT TunRayCheckPc
Function TunRayCheckPc
  !insertmacro TUNRAY_CHECK_PC
FunctionEnd

Section "-TunRayCheckPc"
  ${If} ${Silent}
    !insertmacro TUNRAY_CHECK_PC
  ${EndIf}
SectionEnd

; $0 is 1 when no program with that name runs, and 0 when one does. A process check that can't even find a part of Windows
; that always runs doesn't work here, so its answer counts as running.
!macro TUNRAY_IS_RUNNING NAME
  nsis_tauri_utils::FindProcess "csrss.exe"
  Pop $0
  ${If} $0 = 0
    nsis_tauri_utils::FindProcess "${NAME}"
    Pop $0
  ${Else}
    StrCpy $0 0
  ${EndIf}
!macroend

; Stops the install before any file changes when FILE is still in use. A silent install would skip the locked file and
; call that a success, with half of the old version left.
!macro TUNRAY_NOT_IN_USE FILE
  !define UniqueID ${__COUNTER__}
  ${If} ${FileExists} "${FILE}"
    StrCpy $R8 0
    try_${UniqueID}:
      ClearErrors
      FileOpen $R9 "${FILE}" a
      ${IfNot} ${Errors}
        FileClose $R9
        Goto free_${UniqueID}
      ${EndIf}
      IntOp $R8 $R8 + 1
      ${If} $R8 < 20
        Sleep 500
        Goto try_${UniqueID}
      ${EndIf}
      MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "Part of TunRay is still running, so it can't be replaced:$\r$\n${FILE}$\r$\n$\r$\nNo files have been replaced yet. Close TunRay and try again, or restart Windows first." /SD IDCANCEL IDRETRY again_${UniqueID}
      SetErrorLevel 4
      Quit
    again_${UniqueID}:
      StrCpy $R8 0
      Goto try_${UniqueID}
    free_${UniqueID}:
  ${EndIf}
  ClearErrors
  !undef UniqueID
!macroend

; Stops a running TunRay before files change: asks the engine to shut down (restoring the Windows proxy), then kills what is left.
; The encoded command writes {"type":"shutdown"} to the engine's pipe for this user. PowerShell can take minutes to start
; on a busy PC, so it runs only for a running engine and gets a minute.
!macro TUNRAY_STOP_APP
  !insertmacro TUNRAY_IS_RUNNING "tunrayd.exe"
  ${If} $0 = 0
    DetailPrint "Making sure TunRay is closed..."
    nsExec::Exec /TIMEOUT=60000 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand JABwAD0AWwBJAE8ALgBQAGkAcABlAHMALgBOAGEAbQBlAGQAUABpAHAAZQBDAGwAaQBlAG4AdABTAHQAcgBlAGEAbQBdADoAOgBuAGUAdwAoACIALgAiACwAIgB0AHUAbgByAGEAeQAuACIAKwAoACQAZQBuAHYAOgBVAFMARQBSAE4AQQBNAEUAIAAtAHIAZQBwAGwAYQBjAGUAIAAiAFsAXgBBAC0AWgBhAC0AegAwAC0AOQBdACIALAAiAF8AIgApACwAMwApADsAdAByAHkAewAkAHAALgBDAG8AbgBuAGUAYwB0ACgAMQA1ADAAMAApADsAJAB3AD0AWwBJAE8ALgBTAHQAcgBlAGEAbQBXAHIAaQB0AGUAcgBdADoAOgBuAGUAdwAoACQAcAApADsAJAB3AC4AQQB1AHQAbwBGAGwAdQBzAGgAPQAxADsAJAB3AC4AVwByAGkAdABlAEwAaQBuAGUAKAAiAHsAIgAiAGkAZAAiACIAOgAxACwAIgAiAHIAZQBxACIAIgA6AHsAIgAiAHQAeQBwAGUAIgAiADoAIgAiAHMAaAB1AHQAZABvAHcAbgAiACIAfQB9ACIAKQA7AHMAbABlAGUAcAAgADIALgA1AH0AYwBhAHQAYwBoAHsAfQA='
    Pop $0
  ${EndIf}
  nsExec::Exec 'taskkill.exe /F /T /IM TunRay.exe'
  Pop $0
  nsExec::Exec 'taskkill.exe /F /T /IM tunrayd.exe'
  Pop $0
  Sleep 500
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro TUNRAY_STOP_APP
  ; Stop, not uninstall: tunray-svc.exe is unlocked, but the service survives an update cancelled halfway.
  ; POSTINSTALL reconfigures it; the engine starts it when VPN mode is used. Stopping also restores VPN-mode network settings.
  !insertmacro TUNRAY_IS_RUNNING "tunray-svc.exe"
  ${If} $0 = 0
    DetailPrint "Making sure the VPN-mode service is stopped..."
    nsExec::Exec /TIMEOUT=60000 'powershell.exe -NoProfile -NonInteractive -Command "Stop-Service -Name TunRaySvc -Force -ErrorAction SilentlyContinue"'
    Pop $0
  ${EndIf}
  !insertmacro TUNRAY_NOT_IN_USE "$INSTDIR\tunray-svc.exe"
  !insertmacro TUNRAY_NOT_IN_USE "$INSTDIR\tunrayd.exe"
  !insertmacro TUNRAY_NOT_IN_USE "$INSTDIR\TunRay.exe"
  FindFirst $R6 $R7 "$INSTDIR\cores\*.*"
  ${DoWhile} $R7 != ""
    !insertmacro TUNRAY_NOT_IN_USE "$INSTDIR\cores\$R7\xray.exe"
    FindNext $R6 $R7
  ${Loop}
  FindClose $R6
  ClearErrors
  !if "${TUNRAY_ARCH}" == "arm64"
    ; An x64 copy this one replaces had these under other names.
    Delete "$INSTDIR\cores\openvpn-2.6.23\libcrypto-3-x64.dll"
    Delete "$INSTDIR\cores\openvpn-2.6.23\libssl-3-x64.dll"
  !endif
!macroend

!macro NSIS_HOOK_POSTINSTALL
  nsExec::ExecToLog '"$INSTDIR\tunray-svc.exe" install'
  Pop $0
  ${If} $0 != 0
    DetailPrint "The VPN-mode service could not be installed (exit code $0). App ports and Whole PC still work."
    IfSilent +2
    MessageBox MB_ICONEXCLAMATION|MB_OK "TunRay is installed, but its VPN-mode service couldn't be set up (error $0).$\r$\n$\r$\nApp ports and Whole PC work. VPN mode needs TunRay in Program Files: run the installer again and keep the folder it suggests."
  ${EndIf}
  ; Windows keeps showing a shortcut's old icon until its icon cache is refreshed.
  ; Sysnative reaches the 64-bit tool from this 32-bit installer. 32-bit Windows doesn't have it.
  StrCpy $1 "$WINDIR\Sysnative"
  ${IfNot} ${RunningX64}
    StrCpy $1 "$SYSDIR"
  ${EndIf}
  nsExec::Exec '"$1\ie4uinit.exe" -ClearIconCache'
  Pop $0
  nsExec::Exec '"$1\ie4uinit.exe" -show'
  Pop $0
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro TUNRAY_STOP_APP
  ${If} ${FileExists} "$INSTDIR\tunray-svc.exe"
    nsExec::ExecToLog '"$INSTDIR\tunray-svc.exe" uninstall'
    Pop $0
  ${EndIf}
!macroend
