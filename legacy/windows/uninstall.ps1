# 卸载 TunnelMend (Windows)

$ErrorActionPreference = "SilentlyContinue"

$VpnDir   = "C:\ProgramData\tunnelmend"
$TaskName = "TunnelMendCLI"

# 需管理员
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    Write-Host "Please run as Administrator."
    exit 1
}

Write-Host "Stopping VPN..."
Stop-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false -ErrorAction SilentlyContinue
Get-Process -Name "fortirustvpn" -ErrorAction SilentlyContinue | Stop-Process -Force

Write-Host "Removing $VpnDir ..."
Remove-Item -Path $VpnDir -Recurse -Force -ErrorAction SilentlyContinue

Write-Host "Done."
