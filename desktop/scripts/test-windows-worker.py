"""Run the packaged worker with a fake native client on a Unix PowerShell host.
No access to the actual VPN, credentials or Task Scheduler.
"""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
shell = os.environ.get('PWSH', 'pwsh')
env = dict(os.environ, POWERSHELL_TELEMETRY_OPTOUT='1')
args = [shell, '-NoProfile', '-NonInteractive']

def run(*command, cwd=root, **values):
    return subprocess.run(args + list(command), cwd=cwd, timeout=20, check=True,
                          env={**env, **values}, capture_output=True, text=True).stdout.strip()

for script in ['scripts/worker.ps1', 'src/windows-control.ps1']:
    run('-Command', '''$errors = $null
[void][System.Management.Automation.Language.Parser]::ParseFile($env:SCRIPT,[ref]$null,[ref]$errors)
if ($errors) { throw $errors[0] }''', SCRIPT=str(root / script))

with tempfile.TemporaryDirectory(prefix='vpn test ') as folder:
    tmp = Path(folder)
    data = tmp/'data'
    data.mkdir()
    shutil.copy(root/'scripts/worker.ps1', tmp)
    client = tmp/'fortirustvpn.exe'
    client.write_text("""#!/bin/sh
echo "$2" >> calls
echo 'cookie=private username=alice password=hidden'
if test -f retry; then
  echo 'authenticated, cookie obtained'
  echo 'VPN connected;'
  touch data/stop
  exit 0
fi
touch retry
echo 'TUNNELMEND_DIAG os error 10061'
exit 1
""")
    client.chmod(0o700)
    (data/'desktop.toml').write_text('')
    run('-File',str(tmp/'worker.ps1'),cwd=tmp)
    log = (data/'vpn.log').read_text()
    assert all(word not in log for word in ('private','alice','hidden')), log
    assert log.count('Connecting...') == 2 and log.count('VPN exited') == 1, log
    assert 'ERROR: os error 10061' in log and 'VPN connected;' in log and 'VPN stopped' in log, log
    assert (tmp/'calls').read_text().count('desktop.toml') == 2
    print('PASS: worker retry, diagnostic, stop and no raw client output')
    # Exercise the same script with mock cmdlets. Never register a real task.
    mocks = r"""
function Get-ScheduledTask { if ($TaskName -eq 'TunnelMendCLI') { return }; [pscustomobject]@{ State=$env:STATE } }
function Get-Process {
    if ($env:STATE -in 'Online','NoStats') { [pscustomobject]@{ Path=$exe; Id=123; StartTime=(Get-Date) } }
}
function Get-NetAdapter { [pscustomobject]@{ Status='Up'; ifIndex=19 } }
function Get-NetIPAddress { [pscustomobject]@{ IPAddress='10.0.0.1' } }
function Get-NetAdapterStatistics {
    param($Name)
    if ($Name -ne 'FortiRustVPN' -or $env:STATE -eq 'NoStats') { throw 'unavailable' }
    [pscustomobject]@{ ReceivedBytes=5000000000; SentBytes=2500 }
}
function Start-Sleep { }
function New-ScheduledTaskAction { }
function New-ScheduledTaskSettingsSet { }
function Register-ScheduledTask { }
function Start-ScheduledTask { $env:STATE='Running' }
function Stop-ScheduledTask { $env:STATE='Ready' }
"""
    mocks=mocks.replace('function Get-ScheduledTask {','function Get-ScheduledTask { param($TaskName,$TaskPath,$ErrorAction)')
    body = mocks + (root/'src/windows-control.ps1').read_text()
    (tmp/'wintun.dll').touch()
    def action(cmd,state):
        return run('-Command',body,cwd=tmp,TUNNELMEND_ACTION=cmd,TUNNELMEND_HOME=str(tmp),STATE=state)
    assert action('status','Ready') == 'False|False|'
    assert action('status','Running') == 'True|False|'
    assert action('status','Online').split('|')[3:] == ['123:19','5000000000','2500']
    assert action('status','NoStats').startswith('True|True|')
    action('start','Ready')
    assert not (data/'stop').exists()
    action('stop','Running')
    assert (data/'stop').exists()
    print('PASS: control status, start and stop with simulated scheduled tasks')

# Real deadlines, no live gateway. The first process remains alive but stops
# reporting progress. Its replacement receives a manual stop while healthy.
with tempfile.TemporaryDirectory(prefix='vpn stalled ') as folder:
    tmp = Path(folder)
    data = tmp/'data'
    data.mkdir()
    shutil.copy(root/'scripts/worker.ps1',tmp)
    client=tmp/'fortirustvpn.exe'
    client.write_text("""#!/bin/sh
echo "$$" >> attempts
echo 'VPN connected;'
if test -f started; then
  echo TUNNELMEND_TICK
  sleep 1
  touch data/stop
  sleep 1
  exit 0
fi
touch started
sleep 6
echo TUNNELMEND_TICK
exec /bin/sleep 120
""")
    client.chmod(0o700)
    import time
    before=time.monotonic()
    subprocess.run(args+['-File',str(tmp/'worker.ps1')],cwd=tmp,env=env,timeout=85,check=True)
    elapsed=time.monotonic()-before
    log=(data/'vpn.log').read_text()
    pids=(tmp/'attempts').read_text().splitlines()
    assert len(pids)==2 and pids[0]!=pids[1],log
    assert elapsed>=56 and log.count('ERROR: Tunnel monitor stalled')==1,log
    assert log.count('VPN exited')==1 and log.count('VPN stopped')==1,log
    assert 'TUNNELMEND_TICK' not in log
    print(f'PASS: progress reset, live-but-stalled restart and manual stop in {elapsed:.1f}s')
