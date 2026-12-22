; RessLess NSIS Installer Hooks
; 1) Refresh Windows Explorer icon cache after install/update so Desktop/Start Menu shortcuts immediately show the current logo.
; 2) Clean Uninstall with explicit user confirmation before removing local investigations, SQLite data, cache, and logs.

!macro NSIS_HOOK_POSTINSTALL
  Delete "$INSTDIR\desktop.exe"
  System::Call 'Shell32::SHChangeNotify(i 0x8000000, i 0, i 0, i 0)'
  nsExec::ExecToStack 'ie4uinit.exe -ClearIconCache'
  Pop $0
  Pop $1
  nsExec::ExecToStack 'ie4uinit.exe -show'
  Pop $0
  Pop $1
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  SetShellVarContext current
  MessageBox MB_YESNO|MB_ICONEXCLAMATION|MB_DEFBUTTON2 \
    "Do you also want to permanently delete all local RessLess investigations, SQLite database, cache, request logs, and backups stored in $LOCALAPPDATA\com.ressless.desktop?$\r$\n$\r$\nSelect NO to keep your local data." \
    IDYES remove_ressless_data IDNO keep_ressless_data
  remove_ressless_data:
    nsExec::ExecToStack 'taskkill /F /IM desktop.exe'
    Pop $0
    Pop $1
    nsExec::ExecToStack 'taskkill /F /IM RessLess.exe'
    Pop $0
    Pop $1
    nsExec::ExecToStack 'taskkill /F /IM Ressless.exe'
    Pop $0
    Pop $1
    Sleep 400
    Delete "$LOCALAPPDATA\com.ressless.desktop\ressless.sqlite"
    Delete "$LOCALAPPDATA\com.ressless.desktop\ressless.sqlite-wal"
    Delete "$LOCALAPPDATA\com.ressless.desktop\ressless.sqlite-shm"
    RMDir /r "$LOCALAPPDATA\com.ressless.desktop"
    RMDir /r /REBOOTOK "$LOCALAPPDATA\com.ressless.desktop"
    RMDir /r "$APPDATA\com.ressless.desktop"
  keep_ressless_data:
!macroend
