; Installs the VPN-mode service after the files are copied and removes it before they are deleted (runs as admin).

; Stops a running TunRay before files change: asks the engine to shut down (restoring the Windows proxy), then kills what is left.
; The encoded command writes {"type":"shutdown"} to the engine's pipe for this user.
!macro TUNRAY_STOP_APP
  nsExec::Exec 'powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand JABwAD0AWwBJAE8ALgBQAGkAcABlAHMALgBOAGEAbQBlAGQAUABpAHAAZQBDAGwAaQBlAG4AdABTAHQAcgBlAGEAbQBdADoAOgBuAGUAdwAoACIALgAiACwAIgB0AHUAbgByAGEAeQAuACIAKwAoACQAZQBuAHYAOgBVAFMARQBSAE4AQQBNAEUAIAAtAHIAZQBwAGwAYQBjAGUAIAAiAFsAXgBBAC0AWgBhAC0AegAwAC0AOQBdACIALAAiAF8AIgApACwAMwApADsAdAByAHkAewAkAHAALgBDAG8AbgBuAGUAYwB0ACgAMQA1ADAAMAApADsAJAB3AD0AWwBJAE8ALgBTAHQAcgBlAGEAbQBXAHIAaQB0AGUAcgBdADoAOgBuAGUAdwAoACQAcAApADsAJAB3AC4AQQB1AHQAbwBGAGwAdQBzAGgAPQAxADsAJAB3AC4AVwByAGkAdABlAEwAaQBuAGUAKAAiAHsAIgAiAGkAZAAiACIAOgAxACwAIgAiAHIAZQBxACIAIgA6AHsAIgAiAHQAeQBwAGUAIgAiADoAIgAiAHMAaAB1AHQAZABvAHcAbgAiACIAfQB9ACIAKQA7AHMAbABlAGUAcAAgADIALgA1AH0AYwBhAHQAYwBoAHsAfQA='
  Pop $0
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
  nsExec::Exec 'powershell.exe -NoProfile -NonInteractive -Command "Stop-Service -Name TunRaySvc -Force -ErrorAction SilentlyContinue"'
  Pop $0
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
  ; Sysnative reaches the 64-bit tool from this 32-bit installer.
  nsExec::Exec '"$WINDIR\Sysnative\ie4uinit.exe" -ClearIconCache'
  Pop $0
  nsExec::Exec '"$WINDIR\Sysnative\ie4uinit.exe" -show'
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
