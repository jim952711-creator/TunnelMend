"""Exercise the real macOS user launchd with a short-lived, offline client."""
from pathlib import Path
import os, subprocess, tempfile, time, uuid

root=Path(__file__).resolve().parents[1]
domain=f'gui/{os.getuid()}'
label=f'local.tunnelmend.desktop.reconnect.test.{uuid.uuid4().hex}'
target=f'{domain}/{label}'
def loaded():
    return subprocess.run(['launchctl','print',target],capture_output=True).returncode == 0
with tempfile.TemporaryDirectory(dir=Path.home()/'Library/Caches') as tmp:
    base=Path(tmp)
    client=base/'simulated-client'
    client.write_text(f'#!/bin/sh\necho $$ >> "{base}/starts"\nexec /bin/sleep 60\n')
    client.chmod(0o700)
    config=base/'sample'
    config.write_text('host = vpn.example.org\nport = 10443\nusername = demo\npassword = demo\ntrusted-cert = '+'a'*64+'\n')
    worker=(root/'src/mac-worker.sh').read_text()
    worker=worker.replace("peers=/etc/ppp/peers", f'peers="{base}/peers"')
    s=(root/'src/mac-service.sh').read_text().replace('__WORKER__',worker)
    s=s.replace('job=local.tunnelmend.desktop.reconnect',f'job={label}').replace('legacy=local.tunnelmend.cli.reconnect',f'legacy={label}.unused')
    s=s.replace('system/',domain+'/').replace('bootstrap system ',f'bootstrap {domain} ').replace('print-disabled system',f'print-disabled {domain}')
    s=s.replace('/private/var/run/tunnelmend-desktop',str(base/'session')).replace('/Library/Logs/tunnelmend-reconnect.log',str(base/'log'))
    s=s.replace('/opt/homebrew/bin/openfortivpn|/usr/local/bin/openfortivpn',str(client))
    assert 'system/' not in s and 'bootstrap system' not in s and f'job={label}\n' in s
    def run(mode):
        subprocess.run(['/bin/sh','-c',s,'test',mode,str(client),str(config)],check=True,timeout=30)
    try:
        for cycle in (1,2):
            run('new')
            assert loaded()
            for _ in range(40):
                if (base/'starts').exists() and len((base/'starts').read_text().splitlines())==cycle: break
                time.sleep(.1)
            else: raise RuntimeError('worker did not start simulated client')
            peers=list((base/'peers').glob('tunnelmend.*'))
            assert len(peers)==1 and 'lcp-echo-failure 3' in peers[0].read_text()
            run('stop')
            assert not peers[0].exists() and not list((base/'session').iterdir())
            assert not loaded()
            print(f'PASS: launchd cycle {cycle}')
    finally:
        if loaded(): subprocess.run(['launchctl','bootout',target],check=True)
