!macro MakoRemoveOldInstall
  !if "${PRODUCTNAME}" == "Mako Launcher"
    Push $0
    Push $1
    Push $2
    ReadRegStr $2 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mako Client" "DisplayName"
    ${If} $2 == "Mako Client"
      ReadRegStr $1 HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mako Client" "InstallLocation"
      ${If} $1 == ""
        ReadRegStr $1 HKCU "Software\Mako Client\Mako Client" ""
      ${EndIf}
      StrCpy $0 $1 1
      ${If} $0 == '"'
        StrLen $0 $1
        IntOp $0 $0 - 2
        StrCpy $1 $1 $0 1
      ${EndIf}
      ${If} $1 != ""
      ${AndIf} $1 != $INSTDIR
        ${If} ${FileExists} "$1\uninstall.exe"
          ExecWait '"$1\uninstall.exe" /S _?=$1'
          Delete "$1\uninstall.exe"
        ${EndIf}
        ${If} ${FileExists} "$1\mako-launcher.exe"
          RMDir /r "$1"
        ${Else}
          RMDir "$1"
        ${EndIf}
      ${EndIf}
      Delete "$SMPROGRAMS\Mako Client.lnk"
      Delete "$DESKTOP\Mako Client.lnk"
      DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Mako Client"
      DeleteRegKey HKCU "Software\Mako Client\Mako Client"
      DeleteRegKey /ifempty HKCU "Software\Mako Client"
    ${EndIf}
    Pop $2
    Pop $1
    Pop $0
  !endif
!macroend

!macro NSIS_HOOK_POSTINSTALL
  !insertmacro MakoRemoveOldInstall
!macroend
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $UpdateMode <> 1
    DeleteRegKey HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"
  ${EndIf}
!macroend
