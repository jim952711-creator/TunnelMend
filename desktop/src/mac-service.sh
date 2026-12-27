set -eu
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
umask 077
job=local.tunnelmend.desktop.reconnect
legacy=local.tunnelmend.cli.reconnect
dir=/private/var/run/tunnelmend-desktop
plist=$dir/$job.plist
status=${dir%/*}/$job.connected
loaded() { launchctl print "system/${1:-$job}" >/dev/null 2>&1; }
fail() { echo "TUNNELMEND_$1" >&2; exit 1; }
clear_session() { rm -f "$dir/config" "$dir/worker.sh" "$plist" "$status" "$dir/output" "$dir/interface" "$dir/echo-lost" "$dir/bad-options" "$dir/ready"; }

# launchctl can return before launchd has finished reaping the client.
# Serialize changes across different copies of the desktop application.
mkdir -p "$dir" || fail DIRECTORY
mkdir "$dir/changing" 2>/dev/null || fail BUSY
cleanup=0
trap 'if [ "$cleanup" = 1 ] && ! loaded; then clear_session; fi; rmdir "$dir/changing"' EXIT
case "$1" in
  stop)
    target=$job
    if ! loaded && loaded "$legacy"; then
        [ "$3" != "-" ] || fail LEGACY_RUNNING
        target=$legacy
    fi
    if loaded "$target"; then
        launchctl bootout "system/$target" 2>/dev/null || :
        remaining=110
        while loaded "$target"; do
            [ "$remaining" -gt 0 ] || fail STOP_TIMEOUT
            sleep 0.2
            remaining=$((remaining - 1))
        done
    fi
    clear_session
    ;;
  new)
    # Only the installed helper uses stdin and the administrator-owned copy.
    if [ "$3" = "-" ]; then
        [ "$2" = "/Library/PrivilegedHelperTools/local.tunnelmend.desktop.control/openfortivpn" ] || fail CLIENT
    else
        case "$2" in /opt/homebrew/bin/openfortivpn|/usr/local/bin/openfortivpn) ;; *) fail CLIENT ;; esac
    fi
    if loaded; then echo TUNNELMEND_OK; exit 0; fi
    # Do not start two clients or change the old startup policy.
    if loaded "$legacy"; then fail LEGACY_RUNNING; fi
    cleanup=1
    clear_session
    # Recheck the file at launch in case it changed during authorization.
    # Only the five approved profile fields come from disk. The worker reuses this snapshot.
    awk '
        /^[[:space:]]*(host|port|username|password|trusted-cert)[[:space:]]*=/ {
            key = value = $0
            sub(/^[[:space:]]*/, "", key)
            sub(/[[:space:]]*=.*/, "", key)
            sub(/^[^=]*=[[:space:]]*/, "", value)
            sub(/[[:space:]]+$/, "", value)
            if (key in fields) duplicate = 1
            fields[key] = value
        }
        END {
            host = fields["host"]
            port = fields["port"]
            cert = fields["trusted-cert"]
            if (duplicate || length(host)>253 || host !~ /^[A-Za-z0-9][A-Za-z0-9.-]*$/ ||
                port !~ /^[0-9]+$/ || port+0<1 || port+0>65535 ||
                !length(fields["username"]) || !length(fields["password"]) ||
                fields["username"] ~ /[[:cntrl:]]/ || fields["password"] ~ /[[:cntrl:]]/ ||
                length(cert)!=64 || cert !~ /^[a-fA-F0-9]+$/) exit 1
            print "host = " host
            print "port = " port
            print "username = " fields["username"]
            print "password = " fields["password"]
            print "trusted-cert = " tolower(cert)
        }
    ' "$3" > "$dir/config" || fail PROFILE
    test -s "$dir/config" || fail PROFILE
    cat > "$dir/worker.sh" <<'TUNNELMEND_WORKER'
__WORKER__
TUNNELMEND_WORKER
    plutil -create xml1 "$plist"
    plutil -insert Label -string "$job" "$plist"
    plutil -insert ProgramArguments -array "$plist"
    plutil -insert ProgramArguments.0 -string "/bin/sh" "$plist"
    plutil -insert ProgramArguments.1 -string "$dir/worker.sh" "$plist"
    plutil -insert ProgramArguments.2 -string "$2" "$plist"
    plutil -insert ProgramArguments.3 -string "$dir/config" "$plist"
    plutil -insert ProgramArguments.4 -string "$status" "$plist"
    plutil -insert EnvironmentVariables -dictionary "$plist"
    plutil -insert EnvironmentVariables.PATH -string "$PATH" "$plist"
    if [ "$3" = "-" ]; then
        plutil -insert EnvironmentVariables.OPENSSL_CONF -string /dev/null "$plist"
        plutil -insert EnvironmentVariables.OPENSSL_MODULES -string /var/empty "$plist"
        plutil -insert EnvironmentVariables.OPENSSL_ENGINES -string /var/empty "$plist"
        plutil -insert EnvironmentVariables.SSL_CERT_FILE -string /etc/ssl/cert.pem "$plist"
        plutil -insert EnvironmentVariables.SSL_CERT_DIR -string /etc/ssl/certs "$plist"
    fi
    plutil -insert RunAtLoad -bool YES "$plist"
    plutil -insert KeepAlive -bool YES "$plist"
    plutil -insert ThrottleInterval -integer 5 "$plist"
    plutil -insert ExitTimeOut -integer 20 "$plist"
    log=/Library/Logs/tunnelmend-reconnect.log
    plutil -insert StandardOutPath -string "$log" "$plist"
    plutil -insert StandardErrorPath -string "$log" "$plist"
    plutil -lint "$plist" >/dev/null || fail INVALID_PLIST
    launchctl bootstrap system "$plist" || {
        result=$?
        if launchctl print-disabled system | grep -Fq "\"$job\" => disabled"; then
            fail DISABLED
        fi
        fail "BOOTSTRAP_$result"
    }
    # Registration and availability of launchctl print may not be simultaneous.
    remaining=15
    until loaded; do
        [ "$remaining" -gt 0 ] || fail START_TIMEOUT
        sleep 0.2
        remaining=$((remaining - 1))
    done
    cleanup=0
    ;;
  *) exit 1 ;;
esac
echo TUNNELMEND_OK
