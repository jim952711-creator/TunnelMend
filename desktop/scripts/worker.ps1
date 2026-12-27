# Run only from the installed, administrator-controlled application directory.
$ErrorActionPreference = 'Continue'
Set-Location -LiteralPath $PSScriptRoot
$log = Join-Path $PSScriptRoot 'data\vpn.log'
$stop = Join-Path $PSScriptRoot 'data\stop'
$env:TUNNELMEND_STOP = $stop
function Write-Event([string]$line) {
    if ((Get-Item -LiteralPath $log -ErrorAction SilentlyContinue).Length -gt 1048576) {
        Move-Item -LiteralPath $log -Destination "$log.old" -Force
    }
    Add-Content -LiteralPath $log -Encoding UTF8 -Value "[$(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')] $line"
}

# Independent deadline for a stuck native process. Never depend on the UI
# or on receiving another stdout line to check the deadline or stop file.
function Invoke-Client {
    $config = 'desktop.toml'
    $client = New-Object System.Diagnostics.Process
    $client.StartInfo.FileName = Join-Path $PSScriptRoot 'fortirustvpn.exe'
    $client.StartInfo.WorkingDirectory = $PSScriptRoot
    $client.StartInfo.Arguments = "--config data/$config --wintun-dll-path ./wintun.dll"
    $client.StartInfo.UseShellExecute = $false
    $client.StartInfo.CreateNoWindow = $true
    $client.StartInfo.RedirectStandardOutput = $true
    $reported = $false
    $started = $false
    $stopping = $false
    $limit = 150
    try {
        if (Test-Path -LiteralPath $stop) { return }
        $started = $client.Start()
        if (!$started) { throw 'start failed' }
        $timer = [System.Diagnostics.Stopwatch]::StartNew()
        $next = $client.StandardOutput.ReadLineAsync()
        while ($true) {
            if (!$stopping -and (Test-Path -LiteralPath $stop)) {
                # The native runtime also observes the file and restores routes.
                $stopping = $true
                $limit = 5
                $timer.Restart()
            }
            if ($null -eq $next) {
                if ($client.WaitForExit(250)) { break }
            } elseif ($next.Wait(250)) {
                $line = $next.Result
                if ($null -eq $line) {
                    $next = $null
                    continue
                }
                $next = $client.StandardOutput.ReadLineAsync()
                if (!$stopping) {
                    if ($line -ceq 'TUNNELMEND_TICK') {
                        $limit = 45
                        $timer.Restart()
                    } elseif ($line -cmatch '^TUNNELMEND_DIAG ([ -~]{1,220})$') {
                        Write-Event "ERROR: $($Matches[1])"
                        $reported = $true
                    } elseif ($line -match 'VPN connected;|reconnecting after|authenticated, cookie obtained|OTP may be required|restore system config failed') {
                        $eventText = $Matches[0]
                        if ($eventText -eq 'authenticated, cookie obtained') { Write-Event 'Authenticated' }
                        elseif ($eventText -in 'OTP may be required','restore system config failed') { Write-Event "ERROR: $eventText" }
                        else {
                            $limit = if ($eventText -eq 'VPN connected;') { 45 } else { 150 }
                            $timer.Restart()
                            Write-Event $eventText
                        }
                    }
                }
            }
            if ($timer.Elapsed.TotalSeconds -ge $limit -and !$client.HasExited) {
                if (!$stopping) {
                    if ($limit -eq 150) { Write-Event 'ERROR: VPN startup stalled' }
                    else { Write-Event 'ERROR: Tunnel monitor stalled' }
                }
                break
            }
        }
        if (!$stopping -and !$reported -and $client.HasExited -and $client.ExitCode -ne 0) {
            Write-Event 'ERROR: client launch failed'
        }
    } catch {
        Write-Event 'ERROR: client launch failed'
    } finally {
        if ($started -and !$client.HasExited) {
            # This handle belongs only to the child created by this iteration.
            $client.Kill()
            if (!$client.WaitForExit(5000)) { throw 'previous client still active' }
        }
        $client.Dispose()
    }
}

while (!(Test-Path -LiteralPath $stop)) {
    Write-Event 'Connecting...'
    Invoke-Client
    if (Test-Path -LiteralPath $stop) { break }
    Write-Event 'VPN exited'
    for ($i=0; $i -lt 10 -and !(Test-Path -LiteralPath $stop); $i++) { Start-Sleep -Milliseconds 500 }
}
Write-Event 'VPN stopped'
