#!/usr/bin/env bash
# The privacy scan on the production server, after the deployment's checks sent real traffic
# (server/README.md: 已有 nginx 时). Run as root on the server:
#   prod-privacy-scan.sh --nginx-before <access.log lines> <logs/access.log lines> <address>...
#
# - Each address given is searched for, as text, in winer-stats's database, its WAL and shm, its
#   backups (/var/lib/private/winer-stats/stats.db*, .../backups/*) and its journal
#   (journalctl -u winer-stats, read into a 0600 temporary file).
# - nginx's two access logs (/var/log/nginx/access.log, /etc/nginx/logs/access.log) are read from
#   the line after the count taken before the deployment (wc -l), and any of those lines naming
#   the two hosts, /v1/beat or the marker winer-deploy-check is a finding: their server blocks
#   write no access log. nginx's own formats (combined, main) log the request line and the
#   User-Agent but not the host, so the checks' requests to the two hosts carry the marker in
#   their URL (`?winer-deploy-check`) and User-Agent (`curl -A winer-deploy-check`).
#
# It prints `HIT <file>` for a finding, `ERROR <file>` for a file it could not read (also: no
# stats.db, or an access log shorter than its count, as after a rotation), and `clean` when there
# is neither; never an address. Exit 0 when clean, 1 on any HIT or ERROR, 2 for a wrong argument.
#
# WINER_STATS_SCAN_ROOT puts every path under another directory: the tests' tree
# (tests/deploy_files.rs), which also puts its own journalctl first on PATH.
set -euo pipefail
umask 077

usage() {
  echo "usage: prod-privacy-scan.sh --nginx-before <access.log lines> <logs/access.log lines> <address>..." >&2
  exit 2
}

[ "$#" -ge 4 ] && [ "$1" = --nginx-before ] || usage
before=("$2" "$3")
shift 3
for n in "${before[@]}"; do
  [[ $n =~ ^[0-9]{1,18}$ ]] || usage
done
ips=("$@")
for ip in "${ips[@]}"; do
  # An IPv4 address, or an IPv6 one (with a colon); the address itself is never echoed.
  [[ $ip =~ ^([0-9]{1,3}\.){3}[0-9]{1,3}$ || $ip =~ ^[0-9A-Fa-f.]*:[0-9A-Fa-f:.]*$ ]] || usage
done

root=${WINER_STATS_SCAN_ROOT:-}
state=$root/var/lib/private/winer-stats
logs=("$root/var/log/nginx/access.log" "$root/etc/nginx/logs/access.log")

failed=0
hit() {
  echo "HIT $1"
  failed=1
}
error() {
  echo "ERROR $1"
  failed=1
}

journal=$(mktemp)
new_lines=$(mktemp)
trap 'rm -f "$journal" "$new_lines"' EXIT

# Searches `file` for every address; reports it as `label`. grep's status is kept: 0 found,
# 1 not found, anything else unreadable.
search() {
  local file=$1 label=$2 ip status
  for ip in "${ips[@]}"; do
    if grep -a -F -q -- "$ip" "$file"; then status=0; else status=$?; fi
    case $status in
      0)
        hit "$label"
        return
        ;;
      1) ;;
      *)
        error "$label"
        return
        ;;
    esac
  done
}

# The service has run, so its database is there: without it the paths are wrong, or unreadable.
[ -f "$state/stats.db" ] || error "$state/stats.db"
for f in "$state"/stats.db* "$state"/backups/*; do
  [ -f "$f" ] || continue
  search "$f" "$f"
done

if journalctl -u winer-stats --no-pager >"$journal" 2>/dev/null; then
  search "$journal" "journalctl -u winer-stats"
else
  error "journalctl -u winer-stats"
fi

for i in 0 1; do
  log=${logs[$i]}
  n=${before[$i]}
  if [ ! -f "$log" ] || ! lines=$(wc -l 2>/dev/null <"$log"); then
    error "$log"
    continue
  fi
  # Shorter than before the deployment: rotated since, and its count no longer says where the
  # new lines start.
  if [ "$lines" -lt "$n" ]; then
    error "$log"
    continue
  fi
  if ! tail -n "+$((n + 1))" -- "$log" >"$new_lines" 2>/dev/null; then
    error "$log"
    continue
  fi
  if grep -a -q -E -- 'stats\.onethinker|admin\.onethinker|/v1/beat|winer-deploy-check' "$new_lines"; then status=0; else status=$?; fi
  case $status in
    0) hit "$log" ;;
    1) ;;
    *) error "$log" ;;
  esac
done

if [ "$failed" -ne 0 ]; then
  exit 1
fi
echo clean
