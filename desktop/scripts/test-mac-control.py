"""Exercise real on-demand launchd sockets and code requirements without root or VPN traffic."""
import plistlib
import os, subprocess, tempfile, socket, time, re, uuid, platform
from pathlib import Path
os.chdir(Path(__file__).resolve().parents[1])
uid=os.getuid()
domain=f'gui/{uid}'
label='local.tunnelmend.test.'+uuid.uuid4().hex[:10]
sockname='/tmp/'+label+'.sock'
def command(*args):
    return subprocess.run(args,check=True,capture_output=True,text=True)
def cdhash(path):
    data=command('codesign','-dvvv','--arch',platform.machine(),path).stderr
    return re.search(r'^CDHash=([0-9a-f]{40})$',data,re.M)[1]
def invoke(action, data=b''):
    with socket.socket(socket.AF_UNIX,socket.SOCK_STREAM) as s:
        s.settimeout(8)
        s.connect(sockname)
        assert s.recv(3)==b'OK\n'
        s.sendall(action+data)
        s.shutdown(socket.SHUT_WR)
        return s.makefile('rb').read()
with tempfile.TemporaryDirectory(dir=Path.home()/'Library/Caches') as d:
    base=Path(d)
    control=base/label
    daemon=base/(label+'.plist')
    src=base/'source'
    src.mkdir()
    command('clang','-Wall','-Werror','-Oz',f'-DCONTROL_DIR="{control}"','src/mac-control.c','-o',src/'control','-framework','Security','-framework','CoreFoundation')
    job=label+'.worker'
    command('/usr/bin/codesign','--force','--options','runtime','--sign','-',src/'control')
    worker=Path('src/mac-worker.sh').read_text().replace('peers=/etc/ppp/peers',f'peers="{base}/peers"')
    script=Path('src/mac-service.sh').read_text().replace('__WORKER__',worker)
    script=script.replace('/Library/PrivilegedHelperTools/local.tunnelmend.desktop.control/openfortivpn',str(control/'openfortivpn'))
    script=script.replace('local.tunnelmend.desktop.reconnect',job).replace('local.tunnelmend.cli.reconnect',job+'.legacy')
    script=script.replace('system/',domain+'/').replace('bootstrap system','bootstrap '+domain).replace('print-disabled system','print-disabled '+domain)
    script=script.replace('/private/var/run/tunnelmend-desktop',str(base/'session')).replace('/Library/Logs/tunnelmend-reconnect.log',str(base/'log'))
    assert 'system/' not in script and 'bootstrap system' not in script
    (src/'service.sh').write_text(script)
    (src/'openfortivpn').write_text(f'#!/bin/sh\necho $$ >> "{base}/starts"\nexec /bin/sleep 60\n')
    for key in ['ssl.dylib','crypto.dylib']:
        (src/key).write_text('dummy')
    sums=command('/bin/sh','-c','cd "$1" && shasum -a 256 control service.sh openfortivpn ssl.dylib crypto.dylib','test',src).stdout.strip()
    raw=Path('src/mac-permission.sh').read_text()
    raw=raw.replace('label=local.tunnelmend.desktop.control','label='+label).replace('/Library/PrivilegedHelperTools',d).replace('/Library/LaunchDaemons',d).replace('/private/var/run/','/tmp/').replace('system/',domain+'/').replace('bootstrap system','bootstrap '+domain)
    assert '/Library/LaunchDaemons/' not in raw and 'system/' not in raw
    def run(op, code=None, digest=sums):
        return command('/bin/sh','-c',raw,'test',op,str(uid),code or cdhash(command('ps','-p',str(os.getpid()),'-o','comm=').stdout.strip()),src,digest)
    try:
        try: run('grant',digest='tampered')
        except subprocess.CalledProcessError as e: assert 'TUNNELMEND_HELPER' in e.stderr
        else: raise AssertionError('accepted modified files')
        assert not control.exists()
        run('grant',code='0'*40)
        try: invoke(b'?')
        except (AssertionError,ConnectionResetError): pass
        else: raise AssertionError('accepted untrusted client')
        # Re-grant replaces the old helper without leaving a second login item.
        (control/'TunnelMend Helper').rename(control/'control')
        run('grant')
        helper=control/'TunnelMend Helper'
        assert plistlib.loads(daemon.read_bytes())['ProgramArguments'][0]==str(helper)
        assert os.access(helper,os.X_OK) and not (control/'control').exists()
        command('/usr/bin/codesign','--verify','--strict',helper)
        assert (os.stat(sockname).st_mode & 0o777)==0o600
        assert invoke(b'?')==b''
        profile=b'host = vpn.example.org\nport = 10443\nusername = demo\npassword = test=x\ntrusted-cert = '+b'a'*64+b'\n'
        assert b'TUNNELMEND_PROFILE' in invoke(b'N',profile.replace(b'10443',b'0'))
        for cycle in (1,2):
            result=invoke(b'N',profile)
            assert result==b'TUNNELMEND_OK\n', result
            for _ in range(60):
                if (base/'starts').exists() and len((base/'starts').read_text().splitlines())==cycle: break
                time.sleep(.1)
            else: raise AssertionError('fake client did not start')
            assert (base/'session/config').read_bytes()==profile
            assert invoke(b'S')==b'TUNNELMEND_OK\n'
            assert not (base/'session/config').exists()
        assert invoke(b'X')==b''
        print('PASS: modified staging files and foreign code rejected, approved socket start/stop and unknown command')
    finally:
        subprocess.run(['launchctl','bootout',domain+'/'+job],capture_output=True)
        run('revoke')
    assert not control.exists() and not daemon.exists() and not os.path.exists(sockname)
    print('PASS: revoke removed permissions and on-demand job')
