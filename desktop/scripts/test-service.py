"""Test macOS launchd transitions with temporary files and simulated launchctl."""
import plistlib
import subprocess
import tempfile
from pathlib import Path

root = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as folder:
    base = Path(folder)
    session = base / 'session'
    config = base / 'config'
    config.write_text('host = vpn.example.org\nport = 10443\nusername = demo\npassword = demo\ntrusted-cert = '+'a'*64+'\n')
    worker = (root / 'src/mac-worker.sh').read_text()
    script = (root / 'src/mac-service.sh').read_text().replace('__WORKER__',worker)
    assert 'dir=/private/var/run/tunnelmend-desktop' in script
    script=script.replace('dir=/private/var/run/tunnelmend-desktop',f'dir="{session}"')
    script='''
launchctl(){
    case "$1" in
        print-disabled)
            echo '"local.tunnelmend.cli.reconnect" => disabled'
            if test -f "$dir/disabled"; then echo '"local.tunnelmend.desktop.reconnect" => disabled'; fi
            ;;
        print)
            if test "$2" = system/local.tunnelmend.cli.reconnect; then test -f "$dir/legacy"; return; fi
            test "$2" = system/local.tunnelmend.desktop.reconnect || exit 43
            test -f "$dir/running" || return 1
            if test -f "$dir/exiting"; then
                test -s "$dir/config" || exit 41
                count=$(cat "$dir/exiting")
                if test "$count" = 0; then rm "$dir/running" "$dir/exiting"; return 1; fi
                echo $((count-1)) > "$dir/exiting"
            fi
            return 0 ;;
        bootstrap)
            test "$3" = "$dir/local.tunnelmend.desktop.reconnect.plist" || exit 44
            if test -f "$dir/reject"; then return 5; fi
            touch "$dir/running" ;;
        bootout) echo 3 > "$dir/exiting"; return 1 ;;
        *) exit 42 ;;
    esac
}
''' + script
    def run(action, error=None):
        r=subprocess.run(['/bin/sh','-c',script,'test',action,'/opt/homebrew/bin/openfortivpn',str(config)], capture_output=True,text=True)
        if error:
            assert r.returncode and error in r.stderr, r.stderr
        else:
            assert r.returncode == 0, r.stderr
    run('new')
    run('new')
    spec=plistlib.loads(next(session.glob('*.plist')).read_bytes())
    assert spec['Label']=='local.tunnelmend.desktop.reconnect'
    assert spec['ExitTimeOut']==20 and spec['KeepAlive']
    assert spec['ProgramArguments']==['/bin/sh',str(session/'worker.sh'),'/opt/homebrew/bin/openfortivpn',str(session/'config'),str(base/'local.tunnelmend.desktop.reconnect.connected')]
    assert (session/'worker.sh').read_text().strip()==worker.strip()
    (session/'changing').mkdir()
    run('stop','TUNNELMEND_BUSY')
    (session/'changing').rmdir()
    run('stop')
    assert not list(session.iterdir())
    run('stop')
    run('new')
    run('stop')
    (session/'legacy').touch()
    run('new','TUNNELMEND_LEGACY_RUNNING')
    (session/'legacy').unlink()
    (session/'reject').touch()
    run('new','TUNNELMEND_BOOTSTRAP_5')
    assert list(session.iterdir()) == [session/'reject']
    (session/'disabled').touch()
    run('new','TUNNELMEND_DISABLED')
    print('PASS: duplicate start/stop, overlapping actions, delayed exit, restart and failed registration')
