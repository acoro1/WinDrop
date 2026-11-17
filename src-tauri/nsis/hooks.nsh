; Permission cleanup is optional, scoped by the installed binary, and consent/UAC gated.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode != 1
    IfSilent windrop_cleanup_skip
    ExecWait '"$INSTDIR\${MAINBINARYNAME}.exe" --remove-network-permission'
    windrop_cleanup_skip:
  ${EndIf}
!macroend
