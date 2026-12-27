# 启动 VPN 自动重连任务

$TaskName = "TunnelMendCLI"

$task = Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue
if (-not $task) {
    Write-Host "Task '$TaskName' not found. Run install.bat first."
    exit 1
}

Start-ScheduledTask -TaskName $TaskName
Write-Host "VPN started (task: $TaskName)."
Write-Host "Log: C:\ProgramData\tunnelmend\logs\vpn.log"
