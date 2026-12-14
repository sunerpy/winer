#!/usr/bin/env bash
# The privacy check: runs the real winer-stats binary on loopback in a temporary directory, sends it
# reports of every kind from one test address with send-test.py (Python signing, Rust verifying),
# runs the daily job and its backup, then searches the database, its WAL, the backups and
# everything the server logged for that address. Finds it anywhere, it fails. Contacts nothing but
# 127.0.0.1.
#   server/scripts/privacy-check.sh
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
server=$(cd "$here/.." && pwd)
ip=203.0.113.77
work=$(mktemp -d)
pid=
cleanup() {
  if [ -n "$pid" ]; then kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true; fi
  rm -rf "$work"
}
trap cleanup EXIT

cargo build --quiet --manifest-path "$server/Cargo.toml"
bin="$server/target/debug/winer-stats"

python3 -c 'import secrets; print(secrets.token_hex(32))' >"$work/master.key"
printf 'privacy-check-password\n' | "$bin" hash-password >"$work/admin.argon2" 2>/dev/null
"$bin" totp-secret "$work/admin.totp" >/dev/null
port=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
admin_port=$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')
cat >"$work/config.toml" <<TOML
report_listen = "127.0.0.1:$port"
admin_listen = "127.0.0.1:$admin_port"
state_dir = "$work/state"
[[keys]]
file = "master.key"
TOML

env -u CREDENTIALS_DIRECTORY "$bin" serve --config "$work/config.toml" >"$work/server.log" 2>&1 &
pid=$!
timeout 30 sh -c "until curl -sf --noproxy '*' http://127.0.0.1:$port/healthz >/dev/null; do sleep 0.2; done"

send() { python3 "$here/send-test.py" --endpoint "http://127.0.0.1:$port" --master-file "$work/master.key" --version 0.0.28 --client-ip "$ip" "$@" || true; }
results=()
for _ in 1 2 3; do results+=("$(send --event start)"); done
results+=("$(send --event start --time-offset -900)")
results+=("$(send --event beat --time-offset 900)")
for line in "${results[@]}"; do echo "  $line"; done
case "${results[0]}" in 204\ *) ;; *) echo "the first signed report was not taken: ${results[0]}" >&2; exit 1 ;; esac

env -u CREDENTIALS_DIRECTORY "$bin" daily --config "$work/config.toml" >>"$work/server.log" 2>&1 || {
  echo "the daily job failed" >&2; cat "$work/server.log" >&2; exit 1; }
kill "$pid"; wait "$pid" 2>/dev/null || true; pid=

found=0
for file in "$work"/state/stats.db* "$work"/state/backups/* "$work/server.log"; do
  [ -f "$file" ] || continue
  if grep -aqF "$ip" "$file"; then echo "FOUND $ip in $file" >&2; found=1; fi
done
ls "$work"/state/backups/*.db >/dev/null || { echo "no backup was written" >&2; exit 1; }
if [ "$found" -ne 0 ]; then exit 1; fi
echo "privacy check passed: $ip is in none of the database, its backups or the server's log"
