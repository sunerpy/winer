#!/usr/bin/env python3
"""Sends one signed report to a winer-stats server, as winer does, with Python's standard library
alone (3.6 or later): the check after a deployment (server/README.md) and the privacy check's
traffic.

    send-test.py --endpoint https://stats.example.com --master-file master.key --version 0.0.28
    send-test.py --endpoint https://stats.example.com --master-file master.key --version 0.0.28 \
        --id 0f8c3a1e-5b1d-4c8e-9a0f-3e6b2d1c41d8 --repeat

The key is derived from the master here and never printed; the install id is printed so the test
device can be deleted from the dashboard (scripts/admin-delete.py). --id is the caller's own, a
lowercase UUID v4 as winer's. --repeat sends the identical signed request (the same id,
timestamp, nonce and body) a second time, which the server must refuse as a replay.
--client-ip is for a server without Caddy or nginx in front (127.0.0.1 only): either replaces the
header with the connection's own address.

Exit status: 0 for 204 (with --repeat: 204, then 409 for the same request again); 1 for any other
answer; 2 for no answer (refused, timed out, or closed before an answer) or a wrong argument.
"""

import argparse
import base64
import hashlib
import hmac
import http.client
import json
import re
import secrets
import sys
import time
import urllib.error
import urllib.request
import uuid

SCHEME = "winer-telemetry/v1"
PATH = "/v1/beat"
# An install id as winer makes it (winer_telemetry::valid_id).
INSTALL_ID = re.compile(r"\A[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}\Z")


def derive_key(master: bytes, version: str, label: str = "") -> bytes:
    message = f"{SCHEME}/{label}/{version}" if label else f"{SCHEME}/{version}"
    return hmac.new(master, message.encode(), hashlib.sha256).digest()


def signature(key: bytes, timestamp: int, nonce: str, body: bytes) -> str:
    text = "\n".join([SCHEME, "POST", PATH, str(timestamp), nonce, hashlib.sha256(body).hexdigest()])
    return base64.b64encode(hmac.new(key, text.encode(), hashlib.sha256).digest()).decode()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--endpoint", required=True, help="https://host, or http://127.0.0.1:8080 locally")
    parser.add_argument("--master-file", required=True, help="the master key, 64 hex digits")
    parser.add_argument("--label", default="", help="the master's label after a rotation (k2)")
    parser.add_argument("--version", required=True, help="the winer version to pose as")
    parser.add_argument("--event", default="start", choices=["start", "beat", "stop"])
    parser.add_argument("--id", default=None, help="the install id, a lowercase UUID v4 (a new random one by default)")
    parser.add_argument("--client-ip", default=None, help="X-Winer-Client-IP, without Caddy or nginx only")
    parser.add_argument("--time-offset", type=int, default=0, help="seconds added to the clock")
    parser.add_argument(
        "--repeat",
        action="store_true",
        help="send the identical signed request again: exit 0 only for 204, then 409",
    )
    args = parser.parse_args()
    if args.id is not None and not INSTALL_ID.match(args.id):
        print("--id: not an install id (a lowercase UUID v4)", file=sys.stderr)
        return 2

    with open(args.master_file, encoding="ascii") as file:
        master = bytes.fromhex(file.read().strip())
    install_id = args.id or str(uuid.uuid4())
    body = json.dumps(
        {
            "id": install_id,
            "event": args.event,
            "version": args.version,
            "os": "10.0.26100",
            "lang": "zh-CN",
            "osLang": "zh-CN",
            "client": False,
        },
        separators=(",", ":"),
    ).encode()
    timestamp = int(time.time()) + args.time_offset
    nonce = secrets.token_hex(16)
    headers = {
        "Content-Type": "application/json",
        "X-Winer-Version": args.version,
        "X-Winer-Time": str(timestamp),
        "X-Winer-Nonce": nonce,
        "X-Winer-Signature": signature(derive_key(master, args.version, args.label), timestamp, nonce, body),
    }
    if args.client_ip:
        headers["X-Winer-Client-IP"] = args.client_ip
    url = args.endpoint.rstrip("/") + PATH
    # Direct, as winer sends: no proxy from the environment.
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))

    status = send(opener, url, body, headers)
    if status is None:
        return 2
    print(f"{status} {install_id}")
    if not args.repeat:
        return 0 if status == 204 else 1
    if status != 204:
        print("the first request was not taken: the same request is not sent again", file=sys.stderr)
        return 1
    again = send(opener, url, body, headers)
    if again is None:
        return 2
    print(f"{again} {install_id} (the same request again)")
    return 0 if again == 409 else 1


def send(opener, url: str, body: bytes, headers: dict):
    """The answer's status, or None (said on stderr) when there is none."""
    request = urllib.request.Request(url, data=body, headers=dict(headers), method="POST")
    try:
        with opener.open(request, timeout=15) as response:
            return response.status
    except urllib.error.HTTPError as error:
        return error.code
    except urllib.error.URLError as error:
        print(f"no answer: {error.reason}", file=sys.stderr)
        return None
    except (OSError, http.client.HTTPException) as error:
        # urllib wraps only what fails while sending: a timeout or a closed connection while
        # waiting for the answer comes as it is.
        print(f"no answer: {error.__class__.__name__}: {error}", file=sys.stderr)
        return None


if __name__ == "__main__":
    sys.exit(main())
