#!/bin/sh
# launchd owns this worker. Only signal the foreground client started here.
set -u
umask 077
client=$1
config=$2
status=$3
dir=${config%/*}
peers=/etc/ppp/peers
peer=
pid=
reader=
timer=
pause() {
    sleep 5 &
    timer=$!
    wait "$timer" || :
    timer=
}
log() { printf '[%s] %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$1"; }
alive() { [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null; }
finish_client() {
    rm -f "$status"
    if alive; then
        kill -TERM "$pid" 2>/dev/null || :
        remaining=10
        while alive && [ "$remaining" -gt 0 ]; do
            sleep 1
            remaining=$((remaining - 1))
        done
        if alive; then kill -KILL "$pid" 2>/dev/null || :; fi
    fi
    if [ -n "$pid" ]; then wait "$pid" 2>/dev/null || :; fi
    pid=
    if [ -n "$reader" ]; then
        # A wedged descendant may still hold the write side of the pipe.
        for delay in 1 2 3; do
            kill -0 "$reader" 2>/dev/null || break
            sleep 0.1
        done
        kill -TERM "$reader" 2>/dev/null || :
        wait "$reader" 2>/dev/null || :
        reader=
    fi
    rm -f "$dir/output" "$dir/interface" "$dir/ready"
}
clear_peer() {
    if [ -n "$peer" ]; then rm -f "$peer"; peer=; fi
}
shutdown() {
    trap '' TERM INT HUP
    if [ -n "$timer" ]; then kill -TERM "$timer" 2>/dev/null || :; fi
    finish_client
    clear_peer
    rm -f "$dir/echo-lost" "$dir/bad-options"
    log 'VPN stopped'
    exit 0
}
trap shutdown TERM INT HUP

# --pppd-call replaces the default openfortivpn PPP arguments. Keep the
# same serial/IP negotiation options. Never change global /etc/ppp/options.
prepare_peer() {
    (umask 022; mkdir -p "$peers") || return 1
    peer=$(mktemp "$peers/tunnelmend.XXXXXXXX") || return 1
    cat > "$peer" <<'PPP'
230400
:169.254.2.1
noipdefault
ipcp-accept-local
noaccomp
noauth
default-asyncmap
nopcomp
receive-all
nodefaultroute
nodetach
lcp-max-configure 40
mru 1354
lcp-echo-interval 5
lcp-echo-failure 3
PPP
}

# Observe only this attempt. Forward normal logging unchanged and retain
# only the interface name and fixed diagnostic flags in the session directory.
observe() {
    while IFS= read -r line; do
        printf '%s\n' "$line"
        case "$line" in
            *"Using interface ppp"[0-9]*)
                name=${line##*Using interface }
                ;;
            *"Interface ppp"[0-9]*" is UP.")
                name=${line##*Interface }
                name=${name%% *}
                ;;
            *"No response to 3 echo-requests"*|*"peer is not responding to echo requests"*)
                : > "$dir/echo-lost"; continue ;;
            *"error was detected in processing the options"*|*"unrecognized option"*|*"Can't open options file /etc/ppp/peers/"*)
                : > "$dir/bad-options"; continue ;;
            *) continue ;;
        esac
        case "${name#ppp}" in ''|*[!0-9]*) continue ;; esac
        printf '%s\n' "$name" > "$dir/interface"
    done
}
tunnel_up() {
    child=$(pgrep -P "$pid" -x pppd 2>/dev/null) || return 1
    case "$child" in ''|*[!0-9]*) return 1 ;; esac
    if [ -z "$iface" ]; then
        if [ -s "$dir/interface" ]; then
            read -r iface < "$dir/interface" || return 1
        else
            for file in /var/run/ppp[0-9]*.pid; do
                [ -f "$file" ] && [ "$(head -n 1 "$file")" = "$child" ] || continue
                iface=${file##*/}
                iface=${iface%.pid}
                break
            done
        fi
    fi
    case "$iface" in ppp[0-9]*) ;; *) return 1 ;; esac
    case "${iface#ppp}" in *[!0-9]*) return 1 ;; esac
    owner=/var/run/$iface.pid
    if [ -f "$owner" ] && [ "$(head -n 1 "$owner")" != "$child" ]; then return 1; fi
    address=$(ifconfig "$iface" 2>/dev/null | awk '
        NR == 1 { up = $0 ~ /[<,]UP[,>]/ && $0 ~ /[<,]RUNNING[,>]/ }
        up && $1 == "inet" && $2 != "0.0.0.0" && $3 == "-->" {print $2; exit}
    ')
    [ -n "$address" ] || return 1
    if [ -z "$assigned" ]; then assigned=$address; fi
    [ "$address" = "$assigned" ] || return 1
    # A suspended process cannot send or respond to LCP echo requests.
    for proc in "$pid" "$child"; do
        case "$(ps -o state= -p "$proc" 2>/dev/null)" in *T*|*Z*|'') return 1 ;; esac
    done
}
log 'VPN reconnect daemon started'
rm -f "$status"
if ! prepare_peer; then
    clear_peer
    log 'WARN: PPP echo unavailable'
fi
early_timeouts=0
while :; do
    rm -f "$dir/output" "$dir/interface" "$dir/echo-lost" "$dir/bad-options"
    mkfifo "$dir/output" || { clear_peer; exit 1; }
    log 'Connecting...'
    observe < "$dir/output" &
    reader=$!
    set -- -c "$config"
    if [ -n "$peer" ]; then set -- "$@" "--pppd-call=${peer##*/}"; fi
    # Reuse the session config on every retry. Never request interactive input.
    "$client" "$@" </dev/null > "$dir/output" 2>&1 &
    pid=$!
    iface=
    assigned=
    limit=18
    missed=0
    checks=0
    while alive; do
        pause
        alive || break
        if [ -f "$dir/echo-lost" ] || [ -f "$dir/bad-options" ]; then break; fi
        if tunnel_up; then
            limit=3
            missed=0
            checks=$((checks + 1))
            if [ ! -f "$status" ]; then
                # Publish only the client PID and validated PPP name.
                printf '%s %s\n' "$pid" "$iface" > "$dir/ready" && chmod 644 "$dir/ready" && mv -f "$dir/ready" "$status"
            fi
        else
            missed=$((missed + 1))
            if [ "$missed" -ge "$limit" ]; then
                if [ "$limit" = 18 ]; then log 'PPP unavailable'
                else log 'WARN: PPP interface lost'; fi
                break
            fi
        fi
    done
    finish_client
    if [ -f "$dir/echo-lost" ]; then
        log 'WARN: PPP echo timeout'
        # Do not keep tearing down a working connection to a gateway that
        # never supports echo. Retry with native defaults for this session.
        if [ "$checks" -le 5 ]; then early_timeouts=$((early_timeouts + 1))
        else early_timeouts=0; fi
    else
        early_timeouts=0
    fi
    if [ -n "$peer" ] && { [ -f "$dir/bad-options" ] || [ "$early_timeouts" -ge 2 ]; }; then
        clear_peer
        log 'WARN: PPP echo unavailable'
    fi
    log 'VPN exited, retrying in 5s'
    pause
done
