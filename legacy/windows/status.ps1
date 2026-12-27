# 查看 VPN 状态

$VpnDir = "C:\ProgramData\tunnelmend"
$Config = Join-Path $VpnDir "config.toml"
$Log    = Join-Path $VpnDir "logs\vpn.log"
$TaskName = "TunnelMendCLI"

Write-Host "=== VPN 目录 ==="
Write-Host $VpnDir
Write-Host "config -> $Config"

Write-Host ""
Write-Host "=== VPN 进程状态 ==="
$proc = Get-Process -Name "fortirustvpn" -ErrorAction SilentlyContinue | Select-Object -First 1
if ($proc) {
    Write-Host "OK fortirustvpn running (PID: $($proc.Id))"
    Write-Host "   Start time: $($proc.StartTime)"
} else {
    Write-Host "X  fortirustvpn not running"
}

Write-Host ""
Write-Host "=== Scheduled Task ==="
$task = Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
if ($task) {
    Write-Host "Task: $($task.TaskName)  State: $($task.State)"
} else {
    Write-Host "Task '$TaskName' not registered"
}

Write-Host ""
Write-Host "=== Latest log (last 30 lines) ==="
if (Test-Path $Log) {
    Get-Content $Log -Tail 30 -ErrorAction SilentlyContinue
} else {
    Write-Host "No log yet ($Log)"
}
