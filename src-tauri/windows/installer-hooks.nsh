Var Y2InstallLock

!macro Y2_ACQUIRE_INSTALL_LOCK
  ; Keep the same exclusive handle as the app while setup changes its files.
  ; GENERIC_WRITE, no sharing, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL.
  System::Call 'kernel32::CreateFileW(w "$LOCALAPPDATA\${BUNDLEID}.install.lock", i 0x40000000, i 0, p 0, i 4, i 0x80, p 0) p .s'
  Pop $Y2InstallLock
  ${If} $Y2InstallLock = -1
    MessageBox MB_OK|MB_ICONEXCLAMATION "Setup could not lock the updater. If your Y2 is being written, leave it plugged in and wait for the installation to finish before trying again." /SD IDOK
    SetErrorLevel 2
    Abort
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro Y2_ACQUIRE_INSTALL_LOCK
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro Y2_ACQUIRE_INSTALL_LOCK
!macroend

!macro NSIS_HOOK_POSTINSTALL
  System::Call 'kernel32::CloseHandle(p $Y2InstallLock)'
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  System::Call 'kernel32::CloseHandle(p $Y2InstallLock)'
!macroend
