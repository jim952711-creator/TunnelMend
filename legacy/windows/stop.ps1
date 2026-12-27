# 停止 VPN 自动重连及当前连接

$TaskName = "TunnelMendCLI"
$Log = "C:\ProgramData\tunnelmend\logs\vpn.log"

Stop-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue

Get-Process -Name "fortirustvpn" -ErrorAction SilentlyContinue | Stop-Process -Force

Write-Host "VPN stopped."
Write-Host "Log kept at: $Log"
