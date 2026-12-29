Unicode true
!include "MUI2.nsh"
!include "x64.nsh"
Name "TunnelMend"
OutFile "../dist/TunnelMend-Windows-x64-Setup-0.1.3.exe"
RequestExecutionLevel admin
VIProductVersion "0.1.3.0"
VIAddVersionKey "FileVersion" "0.1.3"
VIAddVersionKey "ProductVersion" "0.1.3"
VIAddVersionKey "FileDescription" "TunnelMend Windows x64 Setup"
VIAddVersionKey "ProductName" "TunnelMend"
VIAddVersionKey "LegalCopyright" "Copyright Jim"
InstallDir "$PROGRAMFILES64\TunnelMend"
SetCompressor /SOLID lzma
!define MUI_ICON "../assets/app.ico"
!define MUI_UNICON "../assets/app.ico"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"

!macro CheckStopped
  nsExec::ExecToStack '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NonInteractive -NoProfile -Command "if ((Get-Process TunnelMend -ErrorAction SilentlyContinue) -or ((Get-ScheduledTask -TaskName TunnelMendDesktop -ErrorAction SilentlyContinue).State -in 2,4)) { exit 1 } else { exit 0 }"'
  Pop $0
  Pop $1
  ${If} $0 != 0
    MessageBox MB_OK "请先断开 VPN 并退出程序。若应用已隐藏，请右键点击托盘图标，选择“断开 VPN 并退出”。"
    Abort
  ${EndIf}
!macroend
Section
  ${IfNot} ${RunningX64}
    MessageBox MB_OK "需要 64 位 Windows 系统。"
    Abort
  ${EndIf}
  SetRegView 64
  SetShellVarContext all
  !insertmacro CheckStopped
  StrCpy $INSTDIR "$PROGRAMFILES64\TunnelMend"
  SetOutPath "$INSTDIR"
  DetailPrint "正在从 wintun.net 下载并验证 Wintun 0.14.1..."
  File "install-wintun.ps1"
  nsExec::ExecToStack '"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NonInteractive -NoProfile -ExecutionPolicy Bypass -File "$INSTDIR\install-wintun.ps1"'
  Pop $0
  Pop $1
  Delete "$INSTDIR\install-wintun.ps1"
  ${If} $0 != 0
    MessageBox MB_OK|MB_ICONSTOP "Wintun 下载或校验失败。请检查能否访问 www.wintun.net，并确认系统允许执行安装脚本。"
    Abort
  ${EndIf}
  File "../.build/package/TunnelMend.exe"
  File "../.build/package/fortirustvpn.exe"
  File "/oname=FortiRustVPN-LICENSE.txt" "../.build/fortirustvpn/LICENSE"
  File "/oname=LICENSE.txt" "../../LICENSE"
  File "worker.ps1"
  CreateDirectory "$INSTDIR\data"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\TunnelMend.lnk" "$INSTDIR\TunnelMend.exe"
  CreateShortcut "$DESKTOP\TunnelMend.lnk" "$INSTDIR\TunnelMend.exe"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\TunnelMendDesktop" "DisplayName" "TunnelMend"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\TunnelMendDesktop" "DisplayVersion" "0.1.3"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\TunnelMendDesktop" "DisplayIcon" "$INSTDIR\TunnelMend.exe"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\TunnelMendDesktop" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd

Section "Uninstall"
  SetRegView 64
  SetShellVarContext all
  !insertmacro CheckStopped
  nsExec::ExecToLog '"$SYSDIR\schtasks.exe" /Delete /TN TunnelMendDesktop /F'
  Pop $0
  Delete "$SMPROGRAMS\TunnelMend.lnk"
  Delete "$DESKTOP\TunnelMend.lnk"
  Delete "$INSTDIR\TunnelMend.exe"
  Delete "$INSTDIR\fortirustvpn.exe"
  Delete "$INSTDIR\wintun.dll"
  Delete "$INSTDIR\FortiRustVPN-LICENSE.txt"
  Delete "$INSTDIR\Wintun-LICENSE.txt"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\worker.ps1"
  Delete "$INSTDIR\data\stop"
  Delete "$INSTDIR\data\vpn.log"
  Delete "$INSTDIR\data\vpn.log.old"
  Delete "$INSTDIR\data\desktop.toml"
  Delete "$INSTDIR\data\traffic-v1\*.tsv"
  RMDir "$INSTDIR\data\traffic-v1"
  RMDir "$INSTDIR\data"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\TunnelMendDesktop"
SectionEnd
