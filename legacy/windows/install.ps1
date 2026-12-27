# TunnelMend Windows 一键安装
# Usage: 右键 install.bat -> 以管理员身份运行
#    或: 管理员 PowerShell: .\install.ps1

param(
    [switch]$SkipBuild,
    [switch]$NoStart
)

$ErrorActionPreference = "Stop"
$SourceDir = $PSScriptRoot
$SetupScript = Join-Path $SourceDir "setup.ps1"

if (-not (Test-Path $SetupScript)) {
    Write-Host "ERROR: setup.ps1 not found next to install.ps1"
    exit 1
}

$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    Write-Host "ERROR: Please run as Administrator."
    Write-Host "Tip: Right-click install.bat -> Run as administrator"
    exit 1
}

& $SetupScript -SourceDir $SourceDir -SkipBuild:$SkipBuild -NoStart:$NoStart
