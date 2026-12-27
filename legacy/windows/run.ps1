# 通用启动器：绕过 ExecutionPolicy 运行其他 .ps1
# Usage: run.ps1 status | start | stop | uninstall | setup | install

param(
    [Parameter(Mandatory = $true, Position = 0)]
    [ValidateSet("install", "setup", "status", "start", "stop", "uninstall")]
    [string]$Action
)

$Root = $PSScriptRoot
$VpnDir = "C:\ProgramData\tunnelmend"

$scriptMap = @{
    install   = Join-Path $Root "install.ps1"
    setup     = Join-Path $Root "setup.ps1"
    status    = Join-Path $VpnDir "status.ps1"
    start     = Join-Path $VpnDir "start.ps1"
    stop      = Join-Path $VpnDir "stop.ps1"
    uninstall = Join-Path $VpnDir "uninstall.ps1"
}

$target = $scriptMap[$Action]
if (-not (Test-Path $target)) {
    Write-Host "Script not found: $target"
    if ($Action -in @("status", "start", "stop", "uninstall")) {
        Write-Host "Run install.bat first."
    }
    exit 1
}

& $target @args
