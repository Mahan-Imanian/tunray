; Installs the VPN-mode service (tunray-svc.exe) after the files are copied and removes it before
; they are deleted. The installer is per-machine, so these run as administrator.

!macro NSIS_HOOK_PREINSTALL
  ; An upgrade must stop the old service first, or tunray-svc.exe stays locked.
  ${If} ${FileExists} "$INSTDIR\tunray-svc.exe"
    nsExec::ExecToLog '"$INSTDIR\tunray-svc.exe" uninstall'
    Pop $0
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  nsExec::ExecToLog '"$INSTDIR\tunray-svc.exe" install'
  Pop $0
  ${If} $0 != 0
    DetailPrint "The VPN-mode service could not be installed (exit code $0). App ports and Whole PC still work."
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ${If} ${FileExists} "$INSTDIR\tunray-svc.exe"
    nsExec::ExecToLog '"$INSTDIR\tunray-svc.exe" uninstall'
    Pop $0
  ${EndIf}
!macroend
