; Permission cleanup is optional, scoped by the installed binary, and consent/UAC gated.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode != 1
    IfSilent windrop_cleanup_skip
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --remove-network-permission'
    windrop_cleanup_skip:
  ${EndIf}
!macroend
!macro NSIS_HOOK_POSTINSTALL
  ${If} $UpdateMode != 1
  ${AndIf} $PassiveMode != 1
    IfSilent windrop_network_notice_skip
    MessageBox MB_OK|MB_ICONINFORMATION "WinDrop Direct needs local network access. On first use, WinDrop checks Windows Firewall. If permission is needed, review the private network scope in WinDrop before approving the Windows administrator prompt."
    windrop_network_notice_skip:
  ${EndIf}
!macroend
