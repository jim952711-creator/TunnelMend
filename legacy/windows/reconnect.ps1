# VPN 自动重连守护（任务计划程序以 SYSTEM 运行）
# 安装位置: C:\ProgramData\tunnelmend\reconnect.ps1

$ErrorActionPreference = "Continue"

$VpnDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$Bin    = Join-Path $VpnDir "bin\fortirustvpn.exe"
$Config = Join-Path $VpnDir "config.toml"
$LogDir = Join-Path $VpnDir "logs"
$Log    = Join-Path $LogDir "vpn.log"
$RetrySec = 5

function Write-Log([string]$Message) {
    $line = "[$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')] $Message"
    try {
        Add-Content -Path $Log -Value $line -Encoding UTF8
    } catch {
        # 日志写入失败时不阻断重连
    }
    Write-Host $line
}

New-Item -ItemType Directory -Force -Path $LogDir | Out-Null

$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    Write-Log "ERROR: Must run as Administrator"
    exit 1
}

Write-Log "=== VPN reconnect daemon started ==="

if (-not (Test-Path $Bin)) {
    Write-Log "ERROR: fortirustvpn.exe not found at $Bin — run install.bat first"
    exit 127
}

if (-not (Test-Path $Config)) {
    Write-Log "ERROR: config not found: $Config"
    exit 1
}

if (Select-String -Quiet -Path $Config -Pattern "vpn[.]example[.]org|YOUR_PASSWORD_HERE") {
    Write-Log "Configure your gateway and credentials before connecting."
    exit 1
}

while ($true) {
    Write-Log "Connecting..."
    try {
        & $Bin --config $Config 2>&1 | ForEach-Object { Write-Log "$_" }
    } catch {
        Write-Log "Exception: $_"
    }
    $exitCode = $LASTEXITCODE
    Write-Log "VPN exited (code=$exitCode), retrying in ${RetrySec}s..."
    Start-Sleep -Seconds $RetrySec
}
