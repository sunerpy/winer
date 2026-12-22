"""Put a winer release on Cloudflare R2 (download.firlab.app) around its publication on GitHub.

The order release.yml runs it in (docs/r2-mirror.md):

  check-manifest  updater job, before SHA256SUMS: latest.json names exactly one origin's installer.
  stage-verify    r2-stage, no credentials: the five files, their attestation and signatures.
  stage           r2-stage, the one step with the credentials: winer/vX.Y.Z/ only, not cached,
                  rewritten only while GitHub still holds the release as a draft.
  gate            publish-release, no credentials: an R2 manifest is published only once
                  download.firlab.app serves the same five files; a GitHub one only while R2's
                  stable latest.json answers 404 or names the same version.
  prepare         mirror-r2.yml, no credentials: the published release's five files.
  promote         mirror-r2.yml, the one step with the credentials: the version directory becomes
                  immutable, then winer/install.ps1, then winer/latest.json, while still current.

Stdlib only, except `stage` and `promote`, which import boto3 from the hash-pinned
r2-requirements.txt. Nothing here ever deletes an object.
"""

import argparse
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
from urllib.parse import quote
import urllib.error
import urllib.request

REPO = "sunerpy/winer"
# The same address as R2_PUBLIC_BASE in release.yml, source.rs and install.ps1 (a test checks).
ORIGIN = "https://download.firlab.app/winer"
PLATFORMS = {"windows-x86_64", "windows-x86_64-nsis"}
MANIFEST_FIELDS = {"notes", "platforms", "pub_date", "version"}
IMMUTABLE = "public, max-age=31536000, immutable"
NO_STORE = "no-store, max-age=0"
LATEST, INSTALL, SUMS = "latest.json", "install.ps1", "SHA256SUMS"
R2_SECRETS = ("R2_ACCOUNT_ID", "R2_ACCESS_KEY_ID", "R2_SECRET_ACCESS_KEY")
REPO_SLUG = re.compile(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+")
BUCKET = re.compile(r"[a-z0-9][a-z0-9-]{1,61}[a-z0-9]")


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


def installer_urls(tag, repo=REPO):
    exe = quote(names(tag)[0], safe="")
    return {
        "r2": f"{ORIGIN}/{tag}/{exe}",
        "github": f"https://github.com/{repo}/releases/download/{tag}/{exe}",
    }


def digest(data):
    return hashlib.sha256(data).hexdigest()


def unique(items):
    obj = dict(items)
    require(len(obj) == len(items), "duplicate JSON key")
    return obj


def clean_env():
    # Child processes (gh, tauri-release.py) never see the R2 credentials.
    return {k: v for k, v in os.environ.items() if k not in R2_SECRETS}


def run(args):
    # gh only needs a read-only GitHub token, including the final check before promotion.
    return subprocess.run(args, check=True, stdout=subprocess.PIPE, env=clean_env()).stdout


def api(path):
    return json.loads(run(["gh", "api", f"repos/{REPO}/releases/{path}"]), object_pairs_hook=unique)


def github_latest():
    return api("latest")


def github_release(tag):
    return api(f"tags/{tag}")


def release_state(tag):
    """'draft' while GitHub's REST tag endpoint answers 404 (it never serves a draft), 'published'
    when it answers this tag's published release. Anything else stops the caller."""
    version(tag)
    result = subprocess.run(
        ["gh", "api", f"repos/{REPO}/releases/tags/{tag}"],
        check=False,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        env=clean_env(),
    )
    if result.returncode != 0:
        require(b"(HTTP 404)" in result.stderr, "GitHub release lookup failed")
        return "draft"
    meta = json.loads(result.stdout, object_pairs_hook=unique)
    require(
        isinstance(meta, dict) and meta.get("tag_name") == tag and meta.get("draft") is False,
        "GitHub release lookup returned another release",
    )
    return "published"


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


def check_manifest(files, tag, *, origin=None, repo=REPO):
    """latest.json against the installer and its signature. Both platforms name the same
    installer of this version, on R2 or on GitHub; an R2 manifest carries the installer's
    sha256 (the download page reads it), a GitHub one may. Returns (manifest, origin)."""
    exe, sig, *_ = names(tag)
    manifest = json.loads(files[LATEST], object_pairs_hook=unique)
    require(isinstance(manifest, dict), "latest.json is not an object")
    require(
        MANIFEST_FIELDS <= set(manifest) <= MANIFEST_FIELDS | {"sha256"},
        "unexpected manifest fields",
    )
    require(manifest["version"] == tag[1:], "manifest version does not match tag")
    require(
        isinstance(manifest["notes"], str) and isinstance(manifest["pub_date"], str),
        "invalid manifest notes or date",
    )
    platforms = manifest["platforms"]
    require(isinstance(platforms, dict) and set(platforms) == PLATFORMS, "invalid platform set")
    signature = files[sig].decode("ascii").strip()
    urls = set()
    for entry in platforms.values():
        require(isinstance(entry, dict) and set(entry) == {"url", "signature"}, "invalid platform")
        require(signature and entry["signature"] == signature, "manifest signature mismatch")
        urls.add(entry["url"])
    named = [name for name, url in installer_urls(tag, repo).items() if urls == {url}]
    require(named, "updater URLs must all name this version's installer, on R2 or on GitHub")
    found = named[0]
    require(origin in (None, found), f"latest.json names {found}, expected {origin}")
    if found == "r2" or "sha256" in manifest:
        require(manifest.get("sha256") == digest(files[exe]), "manifest sha256 mismatch")
    return manifest, found


def verified_sums(files, tag):
    """The original four sorted checksum lines, never paths supplied by the file."""
    require(set(files) == set(names(tag)), "unexpected release files")
    expected = "".join(f"{digest(files[name])}  {name}\n" for name in sorted(files) if name != SUMS)
    require(files[SUMS] == expected.encode(), "incorrect or incomplete SHA256SUMS")


def verified_manifest(files, tag):
    """The bytes of R2's stable winer/latest.json for these five verified files: a copy of an
    R2 manifest, or, for a release whose manifest names GitHub (0.0.30 and earlier, or one cut
    without WINER_R2_BUCKET), that manifest pointed at the R2 copy with the installer's sha256."""
    verified_sums(files, tag)
    manifest, origin = check_manifest(files, tag)
    if origin == "r2":
        return files[LATEST]
    for entry in manifest["platforms"].values():
        entry["url"] = installer_urls(tag)["r2"]
    manifest["sha256"] = digest(files[names(tag)[0]])
    return (json.dumps(manifest, sort_keys=True, indent=2) + "\n").encode()


def read_files(directory, tag, expected=None):
    expected = sorted(expected or names(tag))
    require(sorted(p.name for p in directory.iterdir()) == expected, "bad asset directory")
    return {name: (directory / name).read_bytes() for name in expected}


def check_dir(tag, directory, origin, repo=REPO):
    """check-manifest: the updater job's four files, before SHA256SUMS is written."""
    files = read_files(directory, tag, [n for n in names(tag) if n != SUMS])
    check_manifest(files, tag, origin=origin, repo=repo)
    print(f"latest.json names {origin}: {installer_urls(tag, repo)[origin]}")


def attest_and_sign(tag, directory, key):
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
            *key,
            "--expect-updater",
        ]
    )


def stage_verify(tag, directory, pubkey):
    """Runs without any R2 credentials, on the files the updater job attested."""
    files = read_files(directory, tag)
    verified_sums(files, tag)
    check_manifest(files, tag, origin="r2")
    attest_and_sign(tag, directory, ["--pubkey", pubkey])
    return digest(files[SUMS])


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
    attest_and_sign(tag, directory, ["--pubkey-from", "app/src-tauri"])
    return ident, digest(files[SUMS])


class NoRedirect(urllib.request.HTTPRedirectHandler):
    """The gate reads R2's own objects: a redirect is an error, never followed."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def no_redirect_opener():
    return urllib.request.build_opener(NoRedirect)


def fetch(url, size, opener, sleep, attempts=3, missing=False):
    """At most size + 1 bytes of a 200 answer; a failed read is retried, a wrong one is not.
    With `missing`, a 404 is an answer: None."""
    request = urllib.request.Request(
        url, headers={"Cache-Control": "no-cache", "User-Agent": "winer-release-gate"}
    )
    for attempt in range(attempts):
        try:
            with opener.open(request, timeout=60) as response:
                require(response.status == 200, f"{url}: HTTP {response.status}")
                return response.read(size + 1)
        except (urllib.error.URLError, OSError) as error:
            failure = getattr(error, "code", None) or type(error).__name__
            if missing and failure == 404:
                return None
            if attempt + 1 < attempts:
                sleep(10)
    raise MirrorError(f"{url}: not readable ({failure})")


# R2's stable winer/latest.json is a few hundred bytes.
STABLE_LIMIT = 64 * 1024


def check_stable(tag, opener, sleep):
    """github mode: R2's stable winer/latest.json must answer 404 or name this version. A client
    after 0.0.30 takes R2's valid "no update" as final, so an older manifest left there would hide this
    release from it (docs/r2-mirror.md, 回退 step 2). Fails closed: an answer it cannot read,
    a network error, a 5xx or a redirect stops the publication too."""
    url = f"{ORIGIN}/{LATEST}"
    try:
        body = fetch(url, STABLE_LIMIT, opener, sleep, missing=True)
    except MirrorError as error:
        raise MirrorError(
            f"{error}: failing closed, since R2's stable latest.json must answer 404 or name {tag}"
        ) from None
    if body is None:
        print(f"{url}: 404, clients after 0.0.30 fall back to GitHub")
        return
    found = None
    if len(body) <= STABLE_LIMIT:
        try:
            manifest = json.loads(body, object_pairs_hook=unique)
        except ValueError:
            manifest = None
        if isinstance(manifest, dict):
            found = manifest.get("version")
    require(
        found == tag[1:],
        f"{url} names {found!r}, not {tag[1:]}: clients after 0.0.30 would take it as final. Delete "
        "winer/latest.json and winer/install.ps1 from the bucket (docs/r2-mirror.md, 回退), "
        "then re-run this job",
    )
    print(f"{url} names {tag[1:]}")


def gate(tag, directory, *, repo=REPO, opener=None, sleep=time.sleep):
    """publish-release's last check. A manifest that names R2 is published only once
    download.firlab.app serves these exact five files; one that names GitHub needs only R2's
    stable latest.json gone or naming this version (check_stable), and the next step checks
    GitHub's copies."""
    files = read_files(directory, tag)
    verified_sums(files, tag)
    _, origin = check_manifest(files, tag, repo=repo)
    opener = opener or no_redirect_opener()
    if origin == "github":
        check_stable(tag, opener, sleep)
        print("latest.json names GitHub: nothing else to read from R2")
        return
    for name in names(tag):
        url = f"{ORIGIN}/{tag}/{quote(name, safe='')}"
        body = fetch(url, len(files[name]), opener, sleep)
        require(body == files[name], f"{url}: the public bytes differ from SHA256SUMS")
        print(f"verified {url}")


def read_object(s3, bucket, key):
    try:
        response = s3.get_object(Bucket=bucket, Key=key)
    except s3.exceptions.NoSuchKey:
        return None
    with closing(response["Body"]) as stream:
        body = stream.read()
    require(len(body) == response["ContentLength"], f"{key}: incomplete read")
    return response | {"Body": body}


def put(s3, bucket, key, body, tag, current, *, policy):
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
    if policy == IMMUTABLE and current is not None:
        # A staged or manually seeded archive may only need corrected cache or MIME headers.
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


def stage(s3, bucket, tag, files):
    """winer/vX.Y.Z/ before publication, not cached, so a rebuilt draft can replace it. Never
    the stable winer/latest.json or winer/install.ps1, and never a published version's bytes."""
    verified_sums(files, tag)
    check_manifest(files, tag, origin="r2")
    keys = {name: f"winer/{tag}/{name}" for name in names(tag)}
    current = {name: read_object(s3, bucket, key) for name, key in keys.items()}
    if release_state(tag) == "published":
        # Installed copies may already download from here: compare, write nothing.
        for name, key in keys.items():
            obj = current[name]
            require(obj and obj["Body"] == files[name], f"{key}: {tag} is published; not rewritten")
        print(f"{tag} is published and R2 already holds its files")
        return
    for name, key in keys.items():
        put(s3, bucket, key, files[name], tag, current[name], policy=NO_STORE)


def is_latest(tag, ident):
    current = github_latest()
    latest_tag = current["tag_name"]
    same = release_id(current, latest_tag) == ident
    if latest_tag != tag:
        print(f"{tag} archived only, GitHub latest is {latest_tag}")
        return False
    require(same, "GitHub release ID changed")
    return True


def script_release(alias):
    """The version winer/install.ps1 was written for, from the metadata promote gives it."""
    tag = (alias.get("Metadata") or {}).get("release")
    try:
        return version(tag if isinstance(tag, str) else "")
    except MirrorError:
        raise MirrorError(
            "winer/install.ps1 has no release metadata; compare it with a release's install.ps1"
            " and delete it, so the next promotion writes it again"
        ) from None


def promote(s3, bucket, tag, ident, files):
    """After publication: this version's directory immutable, then the stable script, then the
    stable manifest last, each only while GitHub's latest release is this one."""
    stable = verified_manifest(files, tag)
    for name in names(tag):
        key = f"winer/{tag}/{name}"
        put(s3, bucket, key, files[name], tag, read_object(s3, bucket, key), policy=IMMUTABLE)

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
            require(previous == json.loads(stable), "same version has a different manifest")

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
            last = script_release(alias)
            if last > version(tag):
                print("archive only: the mirror already serves a newer installer script")
                return
            if last == version(tag):
                require(alias["Body"] == body, "same version has a different installer script")
        put(s3, bucket, script, body, tag, alias, policy=NO_STORE)

    if is_latest(tag, ident):
        put(s3, bucket, latest, stable, tag, old, policy=NO_STORE)
        print(f"{tag} promoted")


def r2_client():
    """The bucket and an S3 client from the step's environment. The values never reach a
    message; the SDK is imported only on the runner, after every check."""
    bucket = os.environ.get("WINER_R2_BUCKET", "")
    account, access, secret = (os.environ.get(name, "") for name in R2_SECRETS)
    require(BUCKET.fullmatch(bucket), "invalid WINER_R2_BUCKET")
    require(
        re.fullmatch(r"[a-f0-9]{32}", account) and access and secret,
        "missing or invalid R2 credentials",
    )
    import boto3
    from botocore.config import Config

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
    return s3, bucket


def verified_files(tag, directory):
    files = read_files(directory, tag)
    expected = os.environ.get("CHECKSUMS_SHA256", "")
    require(expected and digest(files[SUMS]) == expected, "verified checksum file changed")
    return files


def safe_message(error):
    # SDK exceptions may contain the private endpoint or request headers; their code may not.
    if isinstance(error, MirrorError):
        return str(error)
    response = getattr(error, "response", None)
    code = response.get("Error", {}).get("Code") if isinstance(response, dict) else None
    name = type(error).__name__
    return f"{name} {code}" if isinstance(code, str) and re.fullmatch(r"\w{1,64}", code) else name


def output(**values):
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
        for key, value in values.items():
            print(f"{key}={value}", file=out)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "action", choices=("check-manifest", "stage-verify", "stage", "gate", "prepare", "promote")
    )
    parser.add_argument("--tag", required=True)
    parser.add_argument("--dir", type=Path, required=True)
    parser.add_argument("--origin", choices=("r2", "github"))
    parser.add_argument("--repo", default=REPO)
    parser.add_argument("--pubkey")
    args = parser.parse_args(argv)
    try:
        require(REPO_SLUG.fullmatch(args.repo), "invalid --repo")
        if args.action == "check-manifest":
            require(args.origin, "check-manifest needs --origin")
            check_dir(args.tag, args.dir, args.origin, args.repo)
        elif args.action == "stage-verify":
            require(args.pubkey, "stage-verify needs --pubkey")
            output(checksums_sha256=stage_verify(args.tag, args.dir, args.pubkey))
        elif args.action == "gate":
            gate(args.tag, args.dir, repo=args.repo)
        elif args.action == "prepare":
            ident, checksum = prepare(args.tag, args.dir)
            output(release_id=ident, checksums_sha256=checksum)
        elif args.action == "stage":
            files = verified_files(args.tag, args.dir)
            s3, bucket = r2_client()
            stage(s3, bucket, args.tag, files)
        else:
            files = verified_files(args.tag, args.dir)
            ident = os.environ.get("RELEASE_ID", "")
            require(ident.isdigit(), "invalid RELEASE_ID")
            s3, bucket = r2_client()
            promote(s3, bucket, args.tag, int(ident), files)
    except subprocess.CalledProcessError as error:
        sys.exit(f"R2 {args.action} failed ({Path(str(error.cmd[0])).name} exited {error.returncode})")
    except Exception as error:
        sys.exit(f"R2 {args.action} failed ({safe_message(error)})")


if __name__ == "__main__":
    main()
