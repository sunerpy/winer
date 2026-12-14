#!/usr/bin/env python3
"""The release's usage statistics key (使用统计), for .github/workflows/release.yml.

    telemetry-key.py derive       before the build: from TELEMETRY_MASTER_KEY, TELEMETRY_ENDPOINT,
                                  VERSION and the optional TELEMETRY_KEY_LABEL (k2 after a rotation),
                                  masks the per-release key and writes WINER_TELEMETRY_KEY and
                                  WINER_TELEMETRY_ENDPOINT to GITHUB_ENV. Neither secret set, it writes
                                  nothing and the build sends nothing; one alone, it fails.
    telemetry-key.py --self-test  the shared vectors (crates/telemetry/vectors.json) and the rules.

The key is HMAC-SHA256(master, "winer-telemetry/v1/" + version), as winer_telemetry::derive_key
computes it; it ships inside winer.exe. The master never leaves this step, and nothing here prints
it or the key (the key's ::add-mask:: line is the runner's instruction, not shown in the log).
"""

import hashlib
import hmac
import json
import os
import re
import sys
import tempfile
from pathlib import Path

SCHEME = "winer-telemetry/v1"
HEX64 = re.compile(r"[0-9a-fA-F]{64}")
DOTTED = re.compile(r"[0-9]{1,6}(\.[0-9]{1,6}){0,3}")
# The same rule as winer_telemetry::config: https:// and a host, an optional port, nothing else.
ENDPOINT = re.compile(r"https://[A-Za-z0-9](?:[A-Za-z0-9.-]{0,251}[A-Za-z0-9])?(?::[0-9]{1,5})?/?")
LABEL = re.compile(r"(k[0-9]{1,3})?")


class Refused(Exception):
    pass


def derive_key(master: bytes, version: str, label: str = "") -> str:
    message = f"{SCHEME}/{label}/{version}" if label else f"{SCHEME}/{version}"
    return hmac.new(master, message.encode(), hashlib.sha256).hexdigest()


def derive(env: dict) -> list:
    """The lines to append to GITHUB_ENV; empty for a build that sends nothing."""
    master = env.get("TELEMETRY_MASTER_KEY", "")
    endpoint = env.get("TELEMETRY_ENDPOINT", "")
    if not master and not endpoint:
        return []
    if not master or not endpoint:
        raise Refused("set both TELEMETRY_MASTER_KEY and TELEMETRY_ENDPOINT, or neither")
    if not HEX64.fullmatch(master):
        raise Refused("TELEMETRY_MASTER_KEY is not 64 hexadecimal digits")
    if not ENDPOINT.fullmatch(endpoint) or ".." in endpoint:
        raise Refused("TELEMETRY_ENDPOINT is not https:// followed by a host (and an optional port)")
    version = env.get("VERSION", "")
    if not DOTTED.fullmatch(version):
        raise Refused("VERSION is not dotted numbers")
    label = env.get("TELEMETRY_KEY_LABEL", "")
    if not LABEL.fullmatch(label):
        raise Refused("TELEMETRY_KEY_LABEL is not empty or k2, k3 …")
    key = derive_key(bytes.fromhex(master), version, label)
    return [f"WINER_TELEMETRY_KEY={key}", f"WINER_TELEMETRY_ENDPOINT={endpoint}"]


def run_derive() -> int:
    try:
        lines = derive(dict(os.environ))
    except Refused as error:
        print(f"::error::{error}")
        return 1
    if not lines:
        print("No usage statistics secrets: this build sends nothing.")
        return 0
    key = lines[0].split("=", 1)[1]
    print(f"::add-mask::{key}")
    # LF alone, also on the Windows runner, where text mode would write CRLF.
    with open(os.environ["GITHUB_ENV"], "a", encoding="utf-8", newline="\n") as file:
        for line in lines:
            file.write(line + "\n")
    print("The per-release statistics key and the server's address are set for the build.")
    return 0


def self_test() -> int:
    vectors = json.loads((Path(__file__).resolve().parents[2] / "crates/telemetry/vectors.json").read_text())
    master = bytes.fromhex(vectors["master"])
    assert derive_key(master, vectors["version"]) == vectors["key"]
    assert derive_key(master, vectors["version"], "k2") == vectors["keyK2"]
    base = {"VERSION": vectors["version"], "TELEMETRY_MASTER_KEY": vectors["master"]}
    lines = derive({**base, "TELEMETRY_ENDPOINT": "https://stats.example.com"})
    assert lines == [f"WINER_TELEMETRY_KEY={vectors['key']}", "WINER_TELEMETRY_ENDPOINT=https://stats.example.com"]
    assert derive({**base, "TELEMETRY_ENDPOINT": "https://stats.example.com", "TELEMETRY_KEY_LABEL": "k2"})[0].endswith(
        vectors["keyK2"]
    )
    assert derive({"VERSION": "0.0.28"}) == [], "neither secret: a build that sends nothing"
    assert derive({"VERSION": "0.0.28", "TELEMETRY_MASTER_KEY": "", "TELEMETRY_ENDPOINT": ""}) == []
    for env in [
        {**base},
        {"VERSION": "0.0.28", "TELEMETRY_ENDPOINT": "https://stats.example.com"},
        {**base, "TELEMETRY_ENDPOINT": "http://stats.example.com"},
        {**base, "TELEMETRY_ENDPOINT": "https://stats.example.com/v1/beat"},
        {**base, "TELEMETRY_ENDPOINT": "https://stats.example.com\nWINER_X=1"},
        {**base, "TELEMETRY_ENDPOINT": "https://stats..example.com"},
        {**base, "TELEMETRY_MASTER_KEY": "00" * 31, "TELEMETRY_ENDPOINT": "https://stats.example.com"},
        {**base, "TELEMETRY_ENDPOINT": "https://stats.example.com", "VERSION": "0.0.28-qa"},
        {**base, "TELEMETRY_ENDPOINT": "https://stats.example.com", "TELEMETRY_KEY_LABEL": "x/y"},
    ]:
        try:
            derive(env)
        except Refused:
            continue
        raise AssertionError(f"accepted {sorted(env)}")
    # The step itself: masked, appended to GITHUB_ENV, the master in neither.
    with tempfile.TemporaryDirectory() as directory:
        github_env = Path(directory) / "env"
        saved = dict(os.environ)
        os.environ.update({**base, "TELEMETRY_ENDPOINT": "https://stats.example.com", "GITHUB_ENV": str(github_env)})
        try:
            assert run_derive() == 0
        finally:
            os.environ.clear()
            os.environ.update(saved)
        written = github_env.read_text()
        assert vectors["key"] in written and vectors["master"] not in written
    print("telemetry-key self-test passed")
    return 0


if __name__ == "__main__":
    if sys.argv[1:] == ["derive"]:
        sys.exit(run_derive())
    if sys.argv[1:] == ["--self-test"]:
        sys.exit(self_test())
    print(__doc__, file=sys.stderr)
    sys.exit(2)
