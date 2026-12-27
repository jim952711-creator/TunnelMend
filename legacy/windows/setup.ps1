# TunnelMend Windows 安装逻辑
# 安装到 C:\ProgramData\tunnelmend

param(
    [string]$SourceDir = $PSScriptRoot,
    [switch]$SkipBuild,
    [switch]$NoStart
)

$ErrorActionPreference = "Stop"

$VpnDir     = "C:\ProgramData\tunnelmend"
$BinDir     = Join-Path $VpnDir "bin"
$LogDir     = Join-Path $VpnDir "logs"
$ConfigFile = Join-Path $VpnDir "config.toml"
$BuildDir   = Join-Path $env:TEMP "fortirustvpn-build"
$TaskName   = "TunnelMendCLI"
$FortiRepo  = "https://github.com/radrichard/fortirustvpn.git"
$WintunUrl  = "https://www.wintun.net/builds/wintun-0.14.1.zip"

function Write-Step([string]$Msg) {
    Write-Host ""
    Write-Host "==> $Msg" -ForegroundColor Cyan
}

function Test-Command([string]$Name) {
    return [bool](Get-Command $Name -ErrorAction SilentlyContinue)
}

function Ensure-Command([string]$Name, [string]$WingetId, [string]$Hint) {
    if (Test-Command $Name) {
        Write-Host "    $Name already installed"
        return
    }
    Write-Host "    Installing $Name ..."
    if (Test-Command winget) {
        winget install --id $WingetId -e --accept-package-agreements --accept-source-agreements
        # Refresh PATH for current session
        $env:Path = [System.Environment]::GetEnvironmentVariable("Path", "Machine") + ";" +
                    [System.Environment]::GetEnvironmentVariable("Path", "User")
    }
    if (-not (Test-Command $Name)) {
        Write-Host "    ERROR: $Name not found. $Hint"
        exit 1
    }
}

function Protect-Config([string]$Path) {
    if (-not (Test-Path $Path)) { return }
    icacls $Path /inheritance:r /grant:r "SYSTEM:(F)" "Administrators:(F)" | Out-Null
    $user = [System.Security.Principal.WindowsIdentity]::GetCurrent().Name
    icacls $Path /grant:r "${user}:(R)" | Out-Null
}

# --- [0] Admin check ---
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    throw "Administrator privileges required"
}

Write-Step "[1/7] Prepare install directory: $VpnDir"
New-Item -ItemType Directory -Force -Path $BinDir, $LogDir | Out-Null

Write-Step "[2/7] Copy scripts and config"
$scripts = @(
    "reconnect.ps1",
    "start.ps1",
    "stop.ps1",
    "status.ps1",
    "uninstall.ps1",
    "start.bat",
    "stop.bat",
    "status.bat"
)
foreach ($f in $scripts) {
    Copy-Item (Join-Path $SourceDir $f) (Join-Path $VpnDir $f) -Force
    Write-Host "    $f"
}

if (-not (Test-Path $ConfigFile)) {
    Copy-Item (Join-Path $SourceDir "config.toml.example") $ConfigFile -Force
    Write-Host "    config.toml created from example — EDIT GATEWAY AND CREDENTIALS before connecting"
} else {
    Write-Host "    config.toml exists, kept unchanged"
}
Protect-Config $ConfigFile

Write-Step "[3/7] Install dependencies (Git, Rust)"
Ensure-Command "git"  "Git.Git"           "Install Git from https://git-scm.com/download/win"
Ensure-Command "cargo" "Rustlang.Rustup"  "Install Rust from https://rustup.rs then reopen PowerShell"

Write-Step "[4/7] Build FortiRustVPN"
$ExeDest = Join-Path $BinDir "fortirustvpn.exe"

if ($SkipBuild -and (Test-Path $ExeDest)) {
    Write-Host "    SkipBuild: using existing $ExeDest"
} else {
    if (Test-Path $BuildDir) {
        Remove-Item $BuildDir -Recurse -Force
    }
    Write-Host "    Cloning $FortiRepo ..."
    git clone --depth 1 $FortiRepo $BuildDir

    Push-Location $BuildDir
    try {
        Write-Host "    cargo build --release (may take several minutes) ..."
        cargo build --release
        if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    } finally {
        Pop-Location
    }

    $ExeSrc = Join-Path $BuildDir "target\release\fortirustvpn.exe"
    if (-not (Test-Path $ExeSrc)) {
        throw "Build output not found: $ExeSrc"
    }
    Copy-Item $ExeSrc $ExeDest -Force
    Write-Host "    Installed: $ExeDest"
}

Write-Step "[5/7] Download wintun.dll"
$Arch = if ($Env:PROCESSOR_ARCHITECTURE -eq "ARM64") { "arm64" } else { "amd64" }
$WintunZip = Join-Path $env:TEMP "wintun-0.14.1.zip"
$WintunExtract = Join-Path $env:TEMP "wintun-extract"

Write-Host "    Downloading from $WintunUrl ..."
Invoke-WebRequest -Uri $WintunUrl -OutFile $WintunZip -UseBasicParsing

if ((Get-FileHash -Algorithm SHA256 $WintunZip).Hash -ne "07c256185d6ee3652e09fa55c0b673e2624b565e02c4b9091c79ca7d2f24ef51") {
    throw "Wintun checksum mismatch"
}
if (Test-Path $WintunExtract) { Remove-Item $WintunExtract -Recurse -Force }
Expand-Archive -Path $WintunZip -DestinationPath $WintunExtract -Force

$WintunSrc = Join-Path $WintunExtract "wintun\bin\$Arch\wintun.dll"
if (-not (Test-Path $WintunSrc)) {
    throw "wintun.dll not found for arch $Arch at $WintunSrc"
}
Copy-Item $WintunSrc (Join-Path $BinDir "wintun.dll") -Force
Write-Host "    Installed: $BinDir\wintun.dll ($Arch)"

Remove-Item $WintunZip -Force -ErrorAction SilentlyContinue
Remove-Item $WintunExtract -Recurse -Force -ErrorAction SilentlyContinue

Write-Step "[6/7] Register scheduled task (auto-reconnect on logon)"
$ReconnectScript = Join-Path $VpnDir "reconnect.ps1"

Unregister-ScheduledTask -TaskName $TaskName -Confirm:$false -ErrorAction SilentlyContinue

$action = New-ScheduledTaskAction `
    -Execute "powershell.exe" `
    -Argument "-NoProfile -NonInteractive -ExecutionPolicy Bypass -File `"$ReconnectScript`""

$trigger = New-ScheduledTaskTrigger -AtLogOn

$settings = New-ScheduledTaskSettingsSet `
    -AllowStartIfOnBatteries `
    -DontStopIfGoingOnBatteries `
    -RestartCount 999 `
    -RestartInterval (New-TimeSpan -Minutes 1) `
    -ExecutionTimeLimit ([TimeSpan]::Zero)

$principal = New-ScheduledTaskPrincipal `
    -UserId "SYSTEM" `
    -LogonType ServiceAccount `
    -RunLevel Highest

Register-ScheduledTask `
    -TaskName $TaskName `
    -Action $action `
    -Trigger $trigger `
    -Settings $settings `
    -Principal $principal `
    -Force | Out-Null

Write-Host "    Task registered: $TaskName (SYSTEM, highest privileges)"

Write-Step "[7/7] Finish"
if (-not $NoStart -and !(Select-String -Quiet -Path $ConfigFile -Pattern "vpn[.]example[.]org|YOUR_PASSWORD_HERE")) {
    Start-ScheduledTask -TaskName $TaskName
    Write-Host "    VPN task started"
} else {
    Write-Host "    Skipped auto-start, check config and run start.bat when ready"
}

Write-Host ""
Write-Host "Done. Install directory: $VpnDir" -ForegroundColor Green
Write-Host ""
Write-Host "Next steps:"
Write-Host "  1. Edit local settings:  notepad $ConfigFile"
Write-Host "  2. Check status:   powershell -File $VpnDir\status.ps1"
Write-Host "  3. Manual test:    $ExeDest --config $ConfigFile"
Write-Host ""
Write-Host "Commands (run as Administrator):"
Write-Host "  Start:  $VpnDir\start.ps1"
Write-Host "  Stop:   $VpnDir\stop.ps1"
Write-Host "  Status: $VpnDir\status.ps1"
Write-Host "  Log:    $LogDir\vpn.log"
