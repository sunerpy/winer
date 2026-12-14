#!/usr/bin/env python3
"""Sends one signed report to a winer-stats server, as winer does, with Python's standard library
alone: the check after a deployment (server/README.md) and the privacy check's traffic.

    send-test.py --endpoint https://stats.example.com --master-file master.key --version 0.0.28

The key is derived from the master here and never printed; the install id is printed so the test
device can be deleted from the dashboard. --client-ip is for a server without Caddy in front
(127.0.0.1 only): Caddy replaces the header with the connection's own address.
"""

import argparse
import base64
import hashlib
import hmac
import json
import secrets
import sys
import time
import urllib.error
import urllib.request
import uuid

SCHEME = "winer-telemetry/v1"
PATH = "/v1/beat"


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
    parser.add_argument("--id", default=None, help="an install id (a new random one by default)")
    parser.add_argument("--client-ip", default=None, help="X-Winer-Client-IP, without Caddy only")
    parser.add_argument("--time-offset", type=int, default=0, help="seconds added to the clock")
    args = parser.parse_args()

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
    request = urllib.request.Request(args.endpoint.rstrip("/") + PATH, data=body, headers=headers, method="POST")
    # Direct, as winer sends: no proxy from the environment.
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    try:
        with opener.open(request, timeout=15) as response:
            status = response.status
    except urllib.error.HTTPError as error:
        status = error.code
    except urllib.error.URLError as error:
        print(f"no answer: {error.reason}", file=sys.stderr)
        return 2
    print(f"{status} {install_id}")
    return 0 if status == 204 else 1


if __name__ == "__main__":
    sys.exit(main())
