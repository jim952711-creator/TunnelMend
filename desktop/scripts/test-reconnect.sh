#!/bin/bash
# Offline test of the real worker with simulated PPP and accelerated timers.
set -euo pipefail
cd "$(dirname "$0")/.."
export TEST_DIR=$(mktemp -d)
worker=
cleanup(){
  if [[ -n "$worker" ]]; then kill -TERM "$worker" 2>/dev/null || :; wait "$worker" || :; fi
  if [[ -f "$TEST_DIR/log" ]]; then cat "$TEST_DIR/log"; fi
  rm -rf -- "$TEST_DIR"
}
trap cleanup EXIT
mkdir "$TEST_DIR/session" "$TEST_DIR/run"
sed -e 's|^peers=/etc/ppp/peers$|peers="$TEST_DIR/peers"|' -e 's|/var/run/|$TEST_DIR/run/|g' src/mac-worker.sh > "$TEST_DIR/worker"
grep -q '^peers="\$TEST_DIR/peers"' "$TEST_DIR/worker"
printf '%s\n' 'password = offline-test-secret' > "$TEST_DIR/session/config"
cat > "$TEST_DIR/client" <<'CLIENT'
#!/bin/sh
[ "$1" = -c ] && [ "$2" = "$TEST_DIR/session/config" ] || exit 1
grep -qx 'password = offline-test-secret' "$2" || exit 1
[ /dev/stdin -ef /dev/null ] || exit 1
echo "$$ ${3:-defaults}" >> "$TEST_DIR/pids"
echo "Mon Dec 28 10:00:00 2026 : Using interface ppp7" >&2
echo "INFO:   Interface ppp7 is UP."
while :; do
  if [ -f "$TEST_DIR/echo" ]; then
    rm "$TEST_DIR/echo"
    echo 'No response to 3 echo-requests' >&2
    exec /bin/sleep 60
  fi
  /bin/sleep 0.04
done
CLIENT
cat > "$TEST_DIR/pgrep" <<'PROBE'
#!/bin/sh
[ "$1" = -P ] && [ "$4" = pppd ] || exit 1
if grep -q missing "$TEST_DIR/state"; then exit 1; fi
echo "$2"
PROBE
cat > "$TEST_DIR/ifconfig" <<'IFCONFIG'
#!/bin/sh
if [ "$1" = -lu ]; then echo "lo0 en0 ppp0 ppp7"; exit 0; fi
[ "$1" = ppp7 ] || exit 1
state=$(cat "$TEST_DIR/state")
echo "$state" >> "$TEST_DIR/probes"
if [ "$state" = down ]; then exit 1; fi
echo "ppp7: flags=8051<UP,POINTOPOINT,RUNNING,MULTICAST> mtu 1354"
if [ "$state" = changed ]; then echo " inet 10.2.0.9 --> 169.254.2.1 netmask 0xffffffff"
elif [ "$state" != noip ]; then echo " inet 10.2.0.1 --> 169.254.2.1 netmask 0xffffffff"; fi
IFCONFIG
cat > "$TEST_DIR/sleep" <<'SLEEP'
#!/bin/sh
exec /bin/sleep 0.10
SLEEP
chmod +x "$TEST_DIR/"{client,pgrep,ifconfig,sleep}
status=$TEST_DIR/connected
attempt(){
  for i in {1..130}; do
    if [[ -s "$TEST_DIR/pids" ]] && [[ $(wc -l < "$TEST_DIR/pids") -eq $1 ]]; then return; fi
    /bin/sleep 0.05
  done
  echo "Failed to reach attempt $1"; exit 1
}
ready(){
  for i in {1..80}; do
    if [[ -f "$status" ]] && [[ $(cat "$status") = "$(tail -1 "$TEST_DIR/pids" | cut -d' ' -f1) ppp7" ]]; then return; fi
    /bin/sleep 0.05
  done
  echo "No healthy session"; exit 1
}
state(){ echo "$1" > "$TEST_DIR/state"; }
state up
PATH="$TEST_DIR:/usr/bin:/bin" /bin/sh "$TEST_DIR/worker" "$TEST_DIR/client" "$TEST_DIR/session/config" "$status" >"$TEST_DIR/log" 2>&1 &
worker=$!
attempt 1
ready
peer="$TEST_DIR/peers/$(cut -d= -f2 "$TEST_DIR/pids")"
grep -qx 'lcp-echo-interval 5' "$peer"
grep -qx 'lcp-echo-failure 3' "$peer"
test "$(stat -f %OLp "$peer")" = 600
state down
for i in {1..40}; do grep -q down "$TEST_DIR/probes" && break; /bin/sleep 0.02; done
state up
/bin/sleep 0.45
attempt 1
kill -TERM "$(head -1 "$TEST_DIR/pids" | cut -d' ' -f1)"
attempt 2
ready
state changed
attempt 3
state up
ready
state noip
attempt 4
state up
ready
state down
attempt 5
state missing
attempt 6
grep -q 'PPP unavailable' "$TEST_DIR/log"
test "$(grep -c 'WARN: PPP interface lost' "$TEST_DIR/log")" -eq 3
state up
ready
touch "$TEST_DIR/echo"
attempt 7
ready
touch "$TEST_DIR/echo"
attempt 8
ready
grep -q 'defaults' "$TEST_DIR/pids"
test ! -e "$peer"
test "$(grep -c 'WARN: PPP echo timeout' "$TEST_DIR/log")" -eq 2
grep -q 'WARN: PPP echo unavailable' "$TEST_DIR/log"
# A live but suspended process is still visible to kill -0.
kill -STOP "$(tail -1 "$TEST_DIR/pids" | cut -d' ' -f1)"
attempt 9
ready
kill -TERM "$worker"; wait "$worker"; worker=
/bin/sleep 0.4
test ! -f "$status"
if grep -q 'offline-test-secret' "$TEST_DIR/log"; then exit 1; fi
rm "$TEST_DIR/session/config"
test -z "$(ls -A "$TEST_DIR/session")"
test "$(wc -l < "$TEST_DIR/pids")" -eq 9
while read -r pid args; do if kill -0 "$pid" 2>/dev/null; then exit 1; fi; done < "$TEST_DIR/pids"
grep -q 'VPN stopped' "$TEST_DIR/log"
echo 'PASS: client exit, transient loss, wrong IP, missing address/interface, initial timeout, echo loss with live client, fallback, suspended client and manual stop'
