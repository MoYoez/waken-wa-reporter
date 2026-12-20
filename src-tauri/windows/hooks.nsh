; Optional background service: the bundled mint watchdog runs as a Windows
; service and keeps the client running in the user session.

!macro NSIS_HOOK_POSTINSTALL
  MessageBox MB_YESNO|MB_ICONQUESTION "以后台服务方式运行 ${PRODUCTNAME}？$\r$\n崩溃或被结束后会自动重启。$\r$\n$\r$\nRun ${PRODUCTNAME} as a background service?$\r$\nIt restarts automatically after a crash." /SD IDNO IDNO mint_skip_install
  FileOpen $0 "$INSTDIR\mint.yaml" w
  FileWrite $0 "# mint run config, written by the installer$\r$\n"
  FileWrite $0 "name: waken-wa-reporter$\r$\n"
  FileWrite $0 "command: '$INSTDIR\${MAINBINARYNAME}.exe'$\r$\n"
  FileWrite $0 "args:$\r$\n"
  FileWrite $0 "  - --from-autostart$\r$\n"
  FileWrite $0 "restart_delay_ms: 3000$\r$\n"
  FileClose $0
  ExecShellWait "runas" "$INSTDIR\resources\mint\mint.exe" 'install --config "$INSTDIR\mint.yaml"' SW_HIDE
  mint_skip_install:
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  IfFileExists "$INSTDIR\mint.yaml" 0 +3
    ExecShellWait "runas" "$INSTDIR\resources\mint\mint.exe" 'uninstall --config "$INSTDIR\mint.yaml"' SW_HIDE
    Delete "$INSTDIR\mint.yaml"
  IfFileExists "$APPDATA\${BUNDLEID}\mint.yaml" 0 +3
    ExecShellWait "runas" "$INSTDIR\resources\mint\mint.exe" 'uninstall --config "$APPDATA\${BUNDLEID}\mint.yaml"' SW_HIDE
    Delete "$APPDATA\${BUNDLEID}\mint.yaml"
!macroend
