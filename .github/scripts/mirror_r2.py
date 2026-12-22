"""Archive a published winer release, then advance two stable R2 URLs without rebuilding."""

import argparse
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

REPO = "sunerpy/winer"
ORIGIN = "https://download.firlab.app/winer"
PLATFORMS = {"windows-x86_64", "windows-x86_64-nsis"}
IMMUTABLE = "public, max-age=31536000, immutable"
NO_STORE = "no-store, max-age=0"
LATEST, INSTALL, SUMS = "latest.json", "install.ps1", "SHA256SUMS"
R2_SECRETS = ("R2_ACCOUNT_ID", "R2_ACCESS_KEY_ID", "R2_SECRET_ACCESS_KEY")


class MirrorError(ValueError):
    """Messages safe for the workflow log."""


def require(ok, message):
    if not ok:
        raise MirrorError(message)


def version(tag):
    number = r"(0|[1-9][0-9]*)"
    match = re.fullmatch(rf"v{number}\.{number}\.{number}", tag)
    require(match, "expected a stable vMAJOR.MINOR.PATCH tag")
    return tuple(map(int, match.groups()))


def names(tag):
    version(tag)
    exe = f"winer_{tag[1:]}_x64-setup.exe"
    return (exe, exe + ".sig", INSTALL, LATEST, SUMS)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def unique(items):
    obj = dict(items)
    require(len(obj) == len(items), "duplicate JSON key")
    return obj


def run(args):
    # gh only needs a read-only GitHub token, including the final check before promotion.
    env = {k: v for k, v in os.environ.items() if k not in R2_SECRETS}
    return subprocess.run(args, check=True, stdout=subprocess.PIPE, env=env).stdout


def api(path):
    return json.loads(run(["gh", "api", f"repos/{REPO}/releases/{path}"]), object_pairs_hook=unique)


def github_latest():
    return api("latest")


def github_release(tag):
    return api(f"tags/{tag}")


def release_id(meta, tag):
    version(tag)
    require(meta["tag_name"] == tag, "release tag mismatch")
    require(
        meta["draft"] is False and meta["prerelease"] is False, "not a published stable release"
    )
    require(type(meta["id"]) is int and meta["id"] > 0, "invalid release ID")
    return meta["id"]


def inventory(meta, tag):
    assets = meta["assets"]
    expected = names(tag)
    require(sorted(a["name"] for a in assets) == sorted(expected), "unexpected release asset set")
    return assets


def check_assets(meta, files, tag):
    for asset in inventory(meta, tag):
        name = asset["name"]
        body = files[name]
        require(
            asset["state"] == "uploaded" and len(body) == asset["size"] > 0,
            f"{name}: invalid state or size",
        )
        require(asset["digest"] == "sha256:" + digest(body), f"{name}: GitHub digest mismatch")


def verified_manifest(files, tag):
    """Validate the original four sorted checksum lines, never paths supplied by the file."""
    exe, sig, *_ = names(tag)
    require(set(files) == set(names(tag)), "unexpected downloaded files")
    expected = "".join(f"{digest(files[name])}  {name}\n" for name in sorted(files) if name != SUMS)
    require(files[SUMS] == expected.encode(), "incorrect or incomplete SHA256SUMS")
    manifest = json.loads(files[LATEST], object_pairs_hook=unique)
    require(manifest["version"] == tag[1:], "manifest version does not match tag")
    require(
        isinstance(manifest["notes"], str)
        and isinstance(manifest["pub_date"], str)
        and "sha256" not in manifest,
        "unexpected source manifest fields",
    )
    platforms = manifest["platforms"]
    require(set(platforms) == PLATFORMS, "invalid updater platform set")
    signature = files[sig].decode("ascii").strip()
    original_url = f"https://github.com/{REPO}/releases/download/{tag}/{exe}"
    for platform in platforms.values():
        require(platform["url"] == original_url, "unexpected updater URL")
        require(signature and platform["signature"] == signature, "manifest signature mismatch")
        platform["url"] = f"{ORIGIN}/{tag}/{exe}"
    manifest["sha256"] = digest(files[exe])
    return manifest


def read_files(directory, tag):
    require(
        sorted(p.name for p in directory.iterdir()) == sorted(names(tag)), "bad asset directory"
    )
    return {name: (directory / name).read_bytes() for name in names(tag)}


def prepare(tag, directory):
    """Runs without any R2 credentials. Only execute tooling from the protected checkout."""
    version(tag)
    meta = github_release(tag)
    ident = release_id(meta, tag)
    inventory(meta, tag)
    run(
        [
            "gh",
            "release",
            "download",
            tag,
            "--repo",
            REPO,
            "--dir",
            str(directory),
            *[arg for name in names(tag) for arg in ("--pattern", name)],
        ]
    )
    files = read_files(directory, tag)
    check_assets(meta, files, tag)
    verified_manifest(files, tag)
    run(
        [
            "gh",
            "attestation",
            "verify",
            str(directory / SUMS),
            "--repo",
            REPO,
            "--signer-workflow",
            f"{REPO}/.github/workflows/release.yml",
            "--source-ref",
            "refs/heads/main",
        ]
    )
    run(
        [
            sys.executable,
            ".github/scripts/tauri-release.py",
            "verify-signatures",
            "--dist",
            str(directory),
            "--pubkey-from",
            "app/src-tauri",
            "--expect-updater",
        ]
    )
    return ident, digest(files[SUMS])


def read_object(s3, bucket, key):
    try:
        response = s3.get_object(Bucket=bucket, Key=key)
    except s3.exceptions.NoSuchKey:
        return None
    with closing(response["Body"]) as stream:
        body = stream.read()
    require(len(body) == response["ContentLength"], f"{key}: incomplete read")
    return response | {"Body": body}


def put(s3, bucket, key, body, tag, current, *, immutable=False):
    policy = IMMUTABLE if immutable else NO_STORE
    mime = (
        "application/octet-stream"
        if key.endswith(".exe")
        else "application/json"
        if key.endswith(".json")
        else "text/plain; charset=utf-8"
    )

    def matches(obj):
        return (
            obj
            and obj["Body"] == body
            and obj.get("CacheControl") == policy
            and obj.get("ContentType") == mime
        )

    if matches(current):
        return
    if immutable and current is not None:
        # A manually seeded archive may only need corrected cache or MIME headers.
        require(current["Body"] == body, f"{key}: immutable archive mismatch")
    # A changed object (412) aborts the run. Never retry without the precondition.
    condition = {"IfMatch": current["ETag"]} if current else {"IfNoneMatch": "*"}
    s3.put_object(
        Bucket=bucket,
        Key=key,
        Body=body,
        ContentType=mime,
        CacheControl=policy,
        Metadata={"release": tag},
        **condition,
    )
    require(matches(read_object(s3, bucket, key)), f"{key}: R2 verification failed")
    print(f"verified {key}")


def is_latest(tag, ident):
    current = github_latest()
    latest_tag = current["tag_name"]
    same = release_id(current, latest_tag) == ident
    if latest_tag != tag:
        print(f"{tag} archived only, GitHub latest is {latest_tag}")
        return False
    require(same, "GitHub release ID changed")
    return True


def publish(s3, bucket, tag, ident, files):
    manifest = verified_manifest(files, tag)
    for name in names(tag):
        key = f"winer/{tag}/{name}"
        put(s3, bucket, key, files[name], tag, read_object(s3, bucket, key), immutable=True)

    if not is_latest(tag, ident):
        return
    latest, script = f"winer/{LATEST}", f"winer/{INSTALL}"
    old = read_object(s3, bucket, latest)
    if old:
        previous = json.loads(old["Body"], object_pairs_hook=unique)
        before = version("v" + previous["version"])
        if before > version(tag):
            print("archive only: the mirror already serves a newer version")
            return
        if before == version(tag):
            require(previous == manifest, "same version has a different manifest")

    # Historical installers only know GitHub. Do not promote their PowerShell scripts.
    if version(tag) > (0, 0, 30):
        body = files[INSTALL]
        require(
            ORIGIN.encode() in body and b"WINER_DOWNLOAD_SOURCE" in body,
            "refusing a script without mirror support",
        )
        alias = read_object(s3, bucket, script)
        if alias:
            # A previous attempt may have written the script but failed before latest.json.
            last = version(alias["Metadata"]["release"])
            if last > version(tag):
                print("archive only: the mirror already serves a newer installer script")
                return
            if last == version(tag):
                require(alias["Body"] == body, "same version has a different installer script")
        put(s3, bucket, script, body, tag, alias)

    if is_latest(tag, ident):
        data = (json.dumps(manifest, sort_keys=True, indent=2) + "\n").encode()
        put(s3, bucket, latest, data, tag, old)
        print(f"{tag} mirrored")


def upload(tag, directory, ident, expected):
    # The SDK is installed only on the mirror runner, after source verification.
    import boto3
    from botocore.config import Config

    files = read_files(directory, tag)
    require(digest(files[SUMS]) == expected, "verified checksum file changed")
    bucket = os.environ["WINER_R2_BUCKET"]
    account, access, secret = (os.environ[name] for name in R2_SECRETS)
    require(re.fullmatch(r"[a-z0-9][a-z0-9-]{1,61}[a-z0-9]", bucket), "invalid WINER_R2_BUCKET")
    require(
        re.fullmatch(r"[a-f0-9]{32}", account) and access and secret,
        "missing or invalid R2 credentials",
    )
    s3 = boto3.client(
        "s3",
        region_name="auto",
        endpoint_url=f"https://{account}.r2.cloudflarestorage.com",
        aws_access_key_id=access,
        aws_secret_access_key=secret,
        config=Config(
            signature_version="s3v4",
            s3={"addressing_style": "path"},
            request_checksum_calculation="when_required",
            response_checksum_validation="when_required",
            retries={"mode": "standard", "total_max_attempts": 4},
        ),
    )
    publish(s3, bucket, tag, ident, files)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("prepare", "upload"))
    parser.add_argument("--tag", required=True)
    parser.add_argument("--dir", type=Path, required=True)
    args = parser.parse_args()
    if args.action == "prepare":
        ident, checksum = prepare(args.tag, args.dir)
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
            print(f"release_id={ident}\nchecksums_sha256={checksum}", file=out)
    else:
        try:
            upload(
                args.tag, args.dir, int(os.environ["RELEASE_ID"]), os.environ["CHECKSUMS_SHA256"]
            )
        except Exception as error:
            # SDK exceptions may contain the private endpoint or request headers.
            message = str(error) if isinstance(error, MirrorError) else type(error).__name__
            sys.exit(f"R2 sync failed ({message})")
