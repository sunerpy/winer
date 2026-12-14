#!/usr/bin/env bash
# Downloads ip2region's IPv4 database at the commit ip2region.lock pins, and installs it only if its
# size and git blob id are the pinned ones. The first download writes its SHA-256 into the lock;
# every later one must match it. About 11 MB.
#   deploy/fetch-ip2region.sh [destination]   (default /usr/local/share/winer-stats/ip2region_v4.xdb)
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
lock="$here/ip2region.lock"
dest=${1:-/usr/local/share/winer-stats/ip2region_v4.xdb}
field() { sed -n "s/^$1=//p" "$lock"; }
commit=$(field commit)
path=$(field path)
size=$(field size)
blob=$(field blob)
recorded=$(field sha256)

tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
curl --fail --location --proto '=https' --tlsv1.2 --max-time 1800 \
  -o "$tmp" "https://raw.githubusercontent.com/lionsoul2014/ip2region/$commit/$path"

got_size=$(stat -c %s "$tmp")
if [ "$got_size" != "$size" ]; then
  echo "refused: $got_size bytes, the lock says $size" >&2
  exit 1
fi
got_blob=$(git hash-object "$tmp")
if [ "$got_blob" != "$blob" ]; then
  echo "refused: git blob $got_blob, the lock says $blob" >&2
  exit 1
fi
sha=$(sha256sum "$tmp" | cut -c1-64)
if [ -z "$recorded" ]; then
  sed -i "s/^sha256=$/sha256=$sha/" "$lock"
  echo "first download: sha256 $sha written to $lock (commit it)"
elif [ "$sha" != "$recorded" ]; then
  echo "refused: sha256 $sha, the lock says $recorded" >&2
  exit 1
fi
install -D -m 0644 "$tmp" "$dest"
echo "installed $dest"
