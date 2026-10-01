!macro NSIS_HOOK_PREINSTALL
  DetailPrint "Checking for running VelocityRL processes..."
  nsExec::ExecToStack 'cmd /c "tasklist /FI \"IMAGENAME eq VelocityRL.exe\" /NH | findstr /I /C:\"VelocityRL.exe\""'
  Pop $0
  Pop $1
  ${If} $0 == 0
    MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "VelocityRL is currently running. Click OK to close it and continue installation, or Cancel to abort." IDOK vrl_kill_proc IDCANCEL vrl_abort_install
  ${EndIf}

  nsExec::ExecToStack 'cmd /c "tasklist /FI \"IMAGENAME eq velocity-rl.exe\" /NH | findstr /I /C:\"velocity-rl.exe\""'
  Pop $0
  Pop $1
  ${If} $0 == 0
    MessageBox MB_OKCANCEL|MB_ICONEXCLAMATION "VelocityRL is currently running. Click OK to close it and continue installation, or Cancel to abort." IDOK vrl_kill_proc IDCANCEL vrl_abort_install
    Goto vrl_done_proc
  ${EndIf}
  Goto vrl_done_proc

vrl_kill_proc:
  DetailPrint "Stopping running VelocityRL processes..."
  nsExec::Exec 'taskkill /F /IM velocity-rl.exe /T'
  nsExec::Exec 'taskkill /F /IM VelocityRL.exe /T'
  Sleep 1000
  Goto vrl_done_proc

vrl_abort_install:
  Abort

vrl_done_proc:
!macroend

; VelocityRL Safe: the safe build installs no certificate, no hosts entry, no proxy.
; After install and before uninstall it removes whatever an upstream VelocityRL build left behind
; (root CA + leaf certs, hosts redirections, PAC proxy, disabled revocation checks).
!macro VRL_SAFE_CLEANUP
  DetailPrint "Removing upstream VelocityRL certificates, hosts entries and proxy settings..."
  ${If} ${FileExists} "$INSTDIR\cleanup-legacy.ps1"
    nsExec::Exec 'powershell -NoProfile -NonInteractive -ExecutionPolicy Bypass -File "$INSTDIR\cleanup-legacy.ps1"'
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro VRL_SAFE_CLEANUP
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro VRL_SAFE_CLEANUP
  RMDir /r "$APPDATA\com.velocityrl.safe"
  RMDir /r "$LOCALAPPDATA\com.velocityrl.safe"
!macroend
