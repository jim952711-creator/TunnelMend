$ErrorActionPreference = 'Stop'
$base = $env:TUNNELMEND_HOME
$name = 'TunnelMendDesktop'
$stop = Join-Path $base 'data\stop'
$exe = Join-Path $base 'fortirustvpn.exe'
function Test-Active {
    $task = Get-ScheduledTask -TaskPath '\' -TaskName $name -ErrorAction SilentlyContinue
    return [bool]($task.State -in 'Running','Queued')
}
function Get-Client {
    Get-Process -Name fortirustvpn -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | Select-Object -First 1
}
switch ($env:TUNNELMEND_ACTION) {
    'status' {
        $process = Get-Client
        $active = (Test-Active) -or [bool]$process
        $up = $false
        $elapsed = ''
        if ($process) {
            $elapsed = [long]((Get-Date) - $process.StartTime).TotalSeconds
            $adapter = Get-NetAdapter -Name FortiRustVPN -ErrorAction SilentlyContinue
            $up = $adapter.Status -eq 'Up' -and [bool](Get-NetIPAddress -InterfaceAlias FortiRustVPN -AddressFamily IPv4 -ErrorAction SilentlyContinue | Where-Object { $_.IPAddress -notlike '169.254.*' })
        }
        $traffic = ''
        if ($up) {
            try {
                $stats = Get-NetAdapterStatistics -Name FortiRustVPN -ErrorAction Stop
                $traffic = "|$($process.Id):$($adapter.ifIndex)|$($stats.ReceivedBytes)|$($stats.SentBytes)"
            } catch {
                # Missing interface counters must not change VPN status.
            }
        }
        Write-Output "$active|$up|$elapsed$traffic"
    }
    'start' {
        if (Test-Active) { return }
        $runner = Join-Path $base 'worker.ps1'
        if (!(Test-Path -LiteralPath $exe) -or !(Test-Path -LiteralPath $runner) -or !(Test-Path -LiteralPath (Join-Path $base 'wintun.dll'))) { exit 4 }
        $legacy = Get-ScheduledTask -TaskPath '\' -TaskName TunnelMendCLI -ErrorAction SilentlyContinue
        if ($legacy.State -in 'Running','Queued' -or (Get-Process -Name fortirustvpn -ErrorAction SilentlyContinue)) { exit 3 }
        if (Test-Path -LiteralPath $stop) { Remove-Item -LiteralPath $stop -Force }
        try {
            $action = New-ScheduledTaskAction -Execute "$PSHOME\powershell.exe" -WorkingDirectory $base -Argument ('-NoProfile -NonInteractive -ExecutionPolicy Bypass -File "' + $runner + '"')
            $settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero)
            Register-ScheduledTask -TaskName $name -Action $action -Settings $settings -User 'SYSTEM' -RunLevel Highest -Force | Out-Null
            Start-ScheduledTask -TaskName $name
            for ($i=0; $i -lt 12; $i++) {
                Start-Sleep -Milliseconds 200
                if (Test-Active) { return }
            }
            throw 'start failed'
        } catch {
            Add-Content -LiteralPath (Join-Path $base 'data\vpn.log') -Encoding UTF8 -Value "[$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')] ERROR: schedule registration failed"
            exit 2
        }
    }
    'stop' {
        New-Item -ItemType File -Path $stop -Force | Out-Null
        for ($i=0; $i -lt 24; $i++) {
            Start-Sleep -Milliseconds 250
            if (!(Test-Active) -and !(Get-Client)) { return }
        }
        if (Test-Active) { Stop-ScheduledTask -TaskName $name }
        $process = Get-Client
        if ($process -and !$process.HasExited) { $process.Kill() }
        for ($i=0; $i -lt 12; $i++) {
            Start-Sleep -Milliseconds 250
            if (!(Test-Active) -and !(Get-Client)) { return }
        }
        exit 1
    }
    default { exit 1 }
}
