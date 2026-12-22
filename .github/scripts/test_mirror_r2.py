"""Offline release fixtures. No credentials, SDK installation, signing key or network needed."""

import hashlib
import io
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import urllib.error

import mirror_r2 as mirror

ROOT = Path(__file__).resolve().parents[2]
GITHUB = "https://github.com/sunerpy/winer/releases/download"
SECRETS = ("R2_ACCOUNT_ID", "R2_ACCESS_KEY_ID", "R2_SECRET_ACCESS_KEY")


def release(tag="v0.0.31", release_id=31, origin="r2", sha=True):
    """A release's five files as release.yml writes them; v0.0.30 and earlier name GitHub."""
    exe = f"winer_{tag[1:]}_x64-setup.exe"
    base = mirror.ORIGIN if origin == "r2" else GITHUB
    entry = {"url": f"{base}/{tag}/{exe}", "signature": "test-signature"}
    manifest = {
        "version": tag[1:],
        "notes": "发布说明\nhttps://github.com/sunerpy/winer",
        "pub_date": "2026-12-21T03:04:05Z",
        "platforms": {"windows-x86_64": entry, "windows-x86_64-nsis": entry},
    }
    if sha:
        manifest["sha256"] = digest(b"signed executable")
    script = (
        b"Windows installer"
        if tag == "v0.0.30"
        else (b"WINER_DOWNLOAD_SOURCE https://download.firlab.app/winer")
    )
    data = {
        exe: b"signed executable",
        exe + ".sig": b"test-signature\n",
        "install.ps1": script,
        "latest.json": (json.dumps(manifest, indent=2, sort_keys=True) + "\n").encode(),
    }
    data["SHA256SUMS"] = sums(data)
    metadata = {
        "tag_name": tag,
        "id": release_id,
        "draft": False,
        "prerelease": False,
        "assets": [
            {
                "state": "uploaded",
                "size": len(payload),
                "name": name,
                "digest": "sha256:" + digest(payload),
            }
            for name, payload in data.items()
        ],
    }
    return metadata, data


def old_release():
    return release("v0.0.30", 30, origin="github", sha=False)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def sums(data):
    return "".join(
        f"{digest(data[name])}  {name}\n" for name in sorted(data) if name != "SHA256SUMS"
    ).encode()


def with_manifest(files, change):
    """The files with latest.json changed by `change` and SHA256SUMS written to match."""
    obj = json.loads(files["latest.json"])
    raw = change(obj) or json.dumps(obj)
    files = files | {"latest.json": raw.encode()}
    files["SHA256SUMS"] = sums(files)
    return files


class Bucket:
    """A minimal S3 test double that enforces the same write preconditions."""

    class exceptions:
        class NoSuchKey(Exception):
            pass

    def __init__(self):
        self.objects = {}
        self.writes = []
        self.conditions = []
        self.fail = None
        self.corrupt = None

    def get_object(self, *, Bucket, Key):
        if Key not in self.objects:
            raise self.exceptions.NoSuchKey
        obj = self.objects[Key].copy()
        obj["Body"] = io.BytesIO(obj["Body"])
        return obj

    def put_object(
        self,
        *,
        Bucket,
        Key,
        Body,
        ContentType,
        CacheControl,
        Metadata,
        IfNoneMatch=None,
        IfMatch=None,
    ):
        if Key == self.fail:
            raise RuntimeError("conditional write rejected")
        if Key in self.objects:
            if IfMatch != self.objects[Key]["ETag"] or IfNoneMatch is not None:
                raise AssertionError("missing If-Match")
            self.conditions.append((Key, "IfMatch"))
        elif IfNoneMatch != "*" or IfMatch is not None:
            raise AssertionError("missing If-None-Match")
        else:
            self.conditions.append((Key, "IfNoneMatch"))
        self.writes.append(Key)
        self.objects[Key] = {
            "Body": b"corrupt" if Key == self.corrupt else Body,
            "ContentLength": len(Body),
            "ETag": f'"{digest(Body)}"',
            "ContentType": ContentType,
            "CacheControl": CacheControl,
            "Metadata": Metadata,
        }


class Response:
    def __init__(self, body, status=200):
        self.stream, self.status = io.BytesIO(body), status

    def read(self, size=-1):
        return self.stream.read(size)

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        return False


class Public:
    """download.firlab.app as the gate reads it: URL -> bytes, an HTTP status, or an exception."""

    def __init__(self, objects):
        self.objects, self.requests = dict(objects), []

    def open(self, request, timeout):
        self.requests.append(request)
        value = self.objects.get(request.full_url, 404)
        if isinstance(value, int):
            raise urllib.error.HTTPError(request.full_url, value, "refused", {}, None)
        if isinstance(value, Exception):
            raise value
        return Response(value)


class ManifestTests(unittest.TestCase):
    """latest.json as release.yml writes it, before anything is attested or uploaded."""

    def setUp(self):
        self.addCleanup(patch.stopall)
        patch("builtins.print").start()
        self.tag = "v0.0.31"
        self.meta, self.files = release()

    def test_r2_and_github_manifests_pass_for_their_own_origin_only(self):
        _, github = release(origin="github")
        self.assertEqual(mirror.check_manifest(self.files, self.tag, origin="r2")[1], "r2")
        self.assertEqual(mirror.check_manifest(github, self.tag, origin="github")[1], "github")
        for files, origin in ((self.files, "github"), (github, "r2")):
            with self.subTest(origin=origin), self.assertRaises(ValueError):
                mirror.check_manifest(files, self.tag, origin=origin)

    def test_a_fork_names_its_own_github_release(self):
        _, github = release(origin="github")
        files = with_manifest(github, lambda obj: json.dumps(obj).replace("sunerpy/", "fork/"))
        mirror.check_manifest(files, self.tag, origin="github", repo="fork/winer")
        with self.assertRaises(ValueError):
            mirror.check_manifest(files, self.tag, origin="github")

    def test_wrong_manifest_even_when_checksums_are_consistent(self):
        exe = "winer_0.0.31_x64-setup.exe"

        def url(value):
            def change(obj):
                obj["platforms"]["windows-x86_64-nsis"]["url"] = value

            return change

        def mixed(obj):
            obj["platforms"]["windows-x86_64"]["url"] = f"{GITHUB}/{self.tag}/{exe}"

        def drop(*path):
            def change(obj):
                target = obj
                for key in path[:-1]:
                    target = target[key]
                del target[path[-1]]

            return change

        def put(path, value):
            def change(obj):
                target = obj
                for key in path[:-1]:
                    target = target[key]
                target[path[-1]] = value

            return change

        cases = {
            "mixed": mixed,
            "evil host": url(f"https://download.firlab.app.evil/winer/{self.tag}/{exe}"),
            "http": url(f"http://download.firlab.app/winer/{self.tag}/{exe}"),
            "query": url(f"{mirror.ORIGIN}/{self.tag}/{exe}?x=1"),
            "other version": url(f"{mirror.ORIGIN}/v0.0.32/{exe}"),
            "missing platform": drop("platforms", "windows-x86_64"),
            "extra platform": put(["platforms", "darwin-aarch64"], {}),
            "extra entry field": put(["platforms", "windows-x86_64", "with"], "x"),
            "signature": put(["platforms", "windows-x86_64", "signature"], "invalid"),
            "version": put(["version"], "0.0.32"),
            "sha256": put(["sha256"], "0" * 64),
            "no sha256": drop("sha256"),
            "extra field": put(["mirror"], True),
            "duplicate": lambda obj: '{"version":"1.0.0",' + json.dumps(obj)[1:],
        }
        for name, change in cases.items():
            files = with_manifest(self.files, change)
            with self.subTest(change=name), self.assertRaises(ValueError):
                mirror.check_manifest(files, self.tag, origin="r2")
            with self.subTest(change=name, check="verified"), self.assertRaises(ValueError):
                mirror.verified_manifest(files, self.tag)

    def test_checksum_manifest_is_exact_including_names_and_line_count(self):
        for value in (
            b"",
            self.files["SHA256SUMS"] * 2,
            self.files["SHA256SUMS"].replace(b"install.ps1", b"../install.ps1"),
            self.files["SHA256SUMS"].replace(b"latest.json", b"latest2.json"),
        ):
            with self.assertRaises(ValueError):
                mirror.verified_manifest(self.files | {"SHA256SUMS": value}, self.tag)
        for name in ["install.ps1", "latest.json", "winer_0.0.31_x64-setup.exe"]:
            with self.assertRaises(ValueError):
                mirror.verified_manifest(self.files | {name: b"tampered"}, self.tag)

    def test_the_stable_manifest_is_the_original_or_derived_from_a_github_one(self):
        self.assertEqual(mirror.verified_manifest(self.files, self.tag), self.files["latest.json"])
        _, old = old_release()
        derived = json.loads(mirror.verified_manifest(old, "v0.0.30"))
        expected = json.loads(old["latest.json"])
        exe = "winer_0.0.30_x64-setup.exe"
        for item in expected["platforms"].values():
            item["url"] = f"{mirror.ORIGIN}/v0.0.30/{exe}"
        self.assertEqual(derived, expected | {"sha256": digest(old[exe])})

    def test_check_manifest_reads_the_four_files_before_checksums_exist(self):
        with tempfile.TemporaryDirectory() as root:
            for name, body in self.files.items():
                if name != "SHA256SUMS":
                    (Path(root) / name).write_bytes(body)
            mirror.check_dir(self.tag, Path(root), "r2")
            (Path(root) / "stray.txt").write_bytes(b"x")
            with self.assertRaises(ValueError):
                mirror.check_dir(self.tag, Path(root), "r2")


class StageTests(unittest.TestCase):
    """r2-stage: this version's directory on R2 while the release is still a draft."""

    def setUp(self):
        self.addCleanup(patch.stopall)
        patch("builtins.print").start()
        self.tag = "v0.0.31"
        self.meta, self.files = release()
        self.s3 = Bucket()
        self.state = patch.object(mirror, "release_state", return_value="draft").start()

    def stage(self, files=None):
        mirror.stage(self.s3, "test-only", self.tag, files or self.files)

    def keys(self):
        return [f"winer/{self.tag}/{name}" for name in mirror.names(self.tag)]

    def test_only_the_version_directory_is_written_and_not_cached(self):
        self.stage()
        self.assertEqual(sorted(self.s3.writes), sorted(self.keys()))
        self.assertEqual({c for _, c in self.s3.conditions}, {"IfNoneMatch"})
        for key in self.keys():
            obj = self.s3.objects[key]
            self.assertEqual(obj["CacheControl"], mirror.NO_STORE)
            self.assertEqual(obj["Body"], self.files[key.rsplit("/", 1)[1]])
        self.assertNotIn("winer/latest.json", self.s3.objects)
        self.assertNotIn("winer/install.ps1", self.s3.objects)
        self.stage()
        self.assertEqual(len(self.s3.writes), 5, "a matching retry writes nothing")

    def test_a_rebuilt_draft_overwrites_with_if_match(self):
        self.stage()
        rebuilt = self.files | {"winer_0.0.31_x64-setup.exe": b"rebuilt executable"}
        rebuilt = with_manifest(rebuilt, lambda obj: obj.update(sha256=digest(b"rebuilt executable")))
        self.stage(rebuilt)
        exe = f"winer/{self.tag}/winer_0.0.31_x64-setup.exe"
        self.assertIn((exe, "IfMatch"), self.s3.conditions)
        self.assertEqual(self.s3.objects[exe]["Body"], b"rebuilt executable")

    def test_a_published_release_is_never_rewritten(self):
        self.stage()
        self.state.return_value = "published"
        before = list(self.s3.writes)
        self.stage()
        self.assertEqual(self.s3.writes, before)
        changed = with_manifest(self.files, lambda obj: obj.update(notes="changed"))
        with self.assertRaises(ValueError):
            self.stage(changed)
        self.assertEqual(self.s3.writes, before)

    def test_a_failed_release_lookup_writes_nothing(self):
        self.state.side_effect = mirror.MirrorError("GitHub release lookup failed")
        with self.assertRaises(ValueError):
            self.stage()
        self.assertEqual(self.s3.writes, [])

    def test_a_github_manifest_is_never_staged(self):
        _, github = release(origin="github")
        with self.assertRaises(ValueError):
            self.stage(github)
        self.assertEqual(self.s3.writes, [])

    def test_a_tampered_read_back_fails(self):
        self.s3.corrupt = f"winer/{self.tag}/install.ps1"
        with self.assertRaises(ValueError):
            self.stage()

    def test_missing_or_invalid_credentials_fail_without_their_values(self):
        good = {
            "WINER_R2_BUCKET": "winer-releases",
            "R2_ACCOUNT_ID": "a" * 32,
            "R2_ACCESS_KEY_ID": "id-value-1234",
            "R2_SECRET_ACCESS_KEY": "secret-value-5678",
        }
        for name, value in [*((name, "") for name in good), ("R2_ACCOUNT_ID", "x-secret-value")]:
            env = good | {name: value}
            with self.subTest(missing=name), patch.dict(os.environ, env, clear=True):
                with self.assertRaises(mirror.MirrorError) as failure:
                    mirror.r2_client()
                for secret in env.values():
                    if secret and secret != "winer-releases":
                        self.assertNotIn(secret, str(failure.exception))

    def test_stage_verify_needs_the_attestation_and_the_signatures(self):
        with tempfile.TemporaryDirectory() as root:
            for name, body in self.files.items():
                (Path(root) / name).write_bytes(body)
            with patch.object(mirror, "run") as call:
                self.assertEqual(
                    mirror.stage_verify(self.tag, Path(root), "PUBKEY"),
                    digest(self.files["SHA256SUMS"]),
                )
                commands = [" ".join(args.args[0]) for args in call.call_args_list]
                self.assertTrue(any("attestation verify" in c and "SHA256SUMS" in c for c in commands))
                self.assertTrue(any("verify-signatures" in c and "--pubkey PUBKEY" in c for c in commands))
                for check in ["attestation", "verify-signatures"]:

                    def reject(args):
                        if check in args:
                            raise RuntimeError("bad proof")

                    call.side_effect = reject
                    with self.assertRaisesRegex(RuntimeError, "bad proof"):
                        mirror.stage_verify(self.tag, Path(root), "PUBKEY")
            _, github = release(origin="github")
            for name, body in github.items():
                (Path(root) / name).write_bytes(body)
            with patch.object(mirror, "run") as call, self.assertRaises(ValueError):
                mirror.stage_verify(self.tag, Path(root), "PUBKEY")
            call.assert_not_called()


class ReleaseStateTests(unittest.TestCase):
    """Whether GitHub still holds a release as a draft, as r2-stage asks before rewriting."""

    def test_release_state_only_treats_404_as_a_draft(self):
        def answer(code, out=b"", err=b""):
            return subprocess.CompletedProcess([], code, out, err)

        published = json.dumps({"tag_name": "v0.0.31", "draft": False}).encode()
        cases = [
            (answer(1, err=b"gh: Not Found (HTTP 404)\n"), "draft"),
            (answer(0, out=published), "published"),
        ]
        with patch.object(mirror.subprocess, "run") as run:
            for reply, state in cases:
                run.return_value = reply
                self.assertEqual(mirror.release_state("v0.0.31"), state)
            for reply in (
                answer(1, err=b"gh: Server Error (HTTP 502)\n"),
                answer(1, err=b"error connecting to api.github.com\n"),
                answer(0, out=json.dumps({"tag_name": "v9.9.9", "draft": False}).encode()),
                answer(0, out=json.dumps({"tag_name": "v0.0.31", "draft": True}).encode()),
            ):
                run.return_value = reply
                with self.assertRaises(ValueError):
                    mirror.release_state("v0.0.31")
            self.assertNotIn("R2_SECRET_ACCESS_KEY", run.call_args.kwargs["env"])


class GateTests(unittest.TestCase):
    """publish-release's gate: the draft is published only once R2 serves the same bytes."""

    def setUp(self):
        self.addCleanup(patch.stopall)
        patch("builtins.print").start()
        self.tag = "v0.0.31"
        self.meta, self.files = release()
        self.public = Public(self.served(self.files))

    def served(self, files):
        return {f"{mirror.ORIGIN}/{self.tag}/{name}": body for name, body in files.items()}

    def gate(self, files=None):
        with tempfile.TemporaryDirectory() as root:
            for name, body in (files or self.files).items():
                (Path(root) / name).write_bytes(body)
            mirror.gate(self.tag, Path(root), opener=self.public, sleep=lambda _: None)

    def test_five_public_objects_with_the_right_bytes_pass(self):
        self.gate()
        urls = [request.full_url for request in self.public.requests]
        self.assertEqual(sorted(urls), sorted(self.served(self.files)))
        for request in self.public.requests:
            self.assertEqual(request.get_header("Cache-control"), "no-cache")

    def test_missing_redirected_wrong_or_oversized_objects_fail(self):
        exe = f"{mirror.ORIGIN}/{self.tag}/winer_0.0.31_x64-setup.exe"
        sums_url = f"{mirror.ORIGIN}/{self.tag}/SHA256SUMS"
        for name, change in {
            "404": {exe: 404},
            "301": {exe: 301},
            "302": {sums_url: 302},
            "wrong bytes": {exe: b"signed executablX"},
            "truncated": {exe: b"signed"},
            "longer": {exe: b"signed executable and more"},
            "sums": {sums_url: b"0" * 64 + b"  latest.json\n"},
            "network": {exe: urllib.error.URLError("unreachable")},
        }.items():
            self.public = Public(self.served(self.files) | change)
            with self.subTest(case=name), self.assertRaises(ValueError):
                self.gate()

    def test_the_local_manifest_must_be_in_the_checksums(self):
        files = self.files | {"latest.json": self.files["latest.json"] + b" "}
        with self.assertRaises(ValueError):
            self.gate(files)
        self.assertEqual(self.public.requests, [])

    def test_a_github_manifest_reads_only_the_stable_manifest(self):
        _, github = release(origin="github")
        self.gate(github)
        urls = [request.full_url for request in self.public.requests]
        self.assertEqual(urls, [f"{mirror.ORIGIN}/latest.json"])

    def test_a_github_manifest_needs_the_stable_manifest_gone_or_naming_it(self):
        stable = f"{mirror.ORIGIN}/latest.json"
        _, github = release(origin="github")
        _, older = old_release()
        for name, answer in {
            "404": 404,
            "same version": github["latest.json"],
            "the R2 copy of it": mirror.verified_manifest(github, self.tag),
        }.items():
            self.public = Public({stable: answer})
            with self.subTest(case=name):
                self.gate(github)
        for name, answer in {
            "older": older["latest.json"],
            "not JSON": b"<html>",
            "no version": b"{}",
            "oversized": b" " * (mirror.STABLE_LIMIT + 1) + github["latest.json"],
        }.items():
            self.public = Public({stable: answer})
            with self.subTest(case=name), self.assertRaises(ValueError) as caught:
                self.gate(github)
            message = str(caught.exception)
            self.assertIn("Delete winer/latest.json and winer/install.ps1 from the bucket", message)
            self.assertIn("docs/r2-mirror.md", message)
        for name, answer in {
            "500": 500,
            "503": 503,
            "301": 301,
            "302": 302,
            "network": urllib.error.URLError("unreachable"),
            "reset": ConnectionResetError(),
        }.items():
            self.public = Public({stable: answer})
            with self.subTest(case=name), self.assertRaises(ValueError) as caught:
                self.gate(github)
            self.assertIn("failing closed", str(caught.exception))
            self.assertEqual({r.full_url for r in self.public.requests}, {stable})

    def test_mixed_or_other_hosts_fail_without_a_request(self):
        exe = "winer_0.0.31_x64-setup.exe"

        def mixed(obj):
            obj["platforms"]["windows-x86_64"]["url"] = f"{GITHUB}/{self.tag}/{exe}"

        def other(obj):
            for entry in obj["platforms"].values():
                entry["url"] = f"https://example.com/{self.tag}/{exe}"

        for change in (mixed, other):
            with self.subTest(change=change.__name__), self.assertRaises(ValueError):
                self.gate(with_manifest(self.files, change))
        self.assertEqual(self.public.requests, [])

    def test_the_real_opener_never_follows_a_redirect(self):
        handler = mirror.NoRedirect()
        self.assertIsNone(handler.redirect_request(None, None, 301, "Moved", {}, "https://x"))
        opener = mirror.no_redirect_opener()
        self.assertTrue(any(isinstance(h, mirror.NoRedirect) for h in opener.handlers))


class PromoteTests(unittest.TestCase):
    """r2-promote and mirror-r2.yml: after the release is published on GitHub."""

    def setUp(self):
        self.addCleanup(patch.stopall)
        patch("builtins.print").start()
        self.tag = "v0.0.31"
        self.meta, self.files = release()
        self.s3 = Bucket()
        self.bucket = "test-only"
        self.latest = "winer/latest.json"
        self.alias = "winer/install.ps1"
        self.current = patch.object(mirror, "github_latest", return_value=self.meta).start()
        patch.object(mirror, "release_state", return_value="draft").start()

    def promote(self, files=None, tag=None, release_id=31):
        mirror.promote(self.s3, self.bucket, tag or self.tag, release_id, files or self.files)

    def test_staged_files_become_immutable_then_script_then_manifest_last(self):
        mirror.stage(self.s3, self.bucket, self.tag, self.files)
        staged = len(self.s3.writes)
        self.promote()
        promoted = self.s3.writes[staged:]
        self.assertEqual(promoted[-2:], [self.alias, self.latest])
        self.assertEqual(sorted(promoted[:-2]), sorted(f"winer/{self.tag}/{n}" for n in self.files))
        for name, payload in self.files.items():
            obj = self.s3.objects[f"winer/{self.tag}/{name}"]
            self.assertEqual(obj["Body"], payload)
            self.assertEqual(obj["CacheControl"], mirror.IMMUTABLE)
        for name in (self.latest, self.alias):
            self.assertEqual(self.s3.objects[name]["CacheControl"], mirror.NO_STORE)
        self.assertEqual(self.s3.objects[self.alias]["Body"], self.files["install.ps1"])
        self.assertEqual(self.s3.objects[self.latest]["Body"], self.files["latest.json"])
        self.promote()
        self.assertEqual(len(self.s3.writes), staged + 7, "a matching retry overwrites nothing")

    def test_a_staged_object_with_other_bytes_is_never_promoted(self):
        exe = f"winer/{self.tag}/winer_0.0.31_x64-setup.exe"
        mirror.stage(self.s3, self.bucket, self.tag, self.files)
        self.s3.objects[exe] |= {"Body": b"other bytes", "ContentLength": 11}
        with self.assertRaisesRegex(ValueError, "immutable archive mismatch"):
            self.promote()
        self.assertNotIn(self.latest, self.s3.objects)

    def test_v030_archive_only_script_and_conditional_upgrade(self):
        old, files = old_release()
        self.current.return_value = old
        self.promote(files, "v0.0.30", 30)
        self.assertIn("winer/v0.0.30/install.ps1", self.s3.objects)
        self.assertNotIn(self.alias, self.s3.objects)
        derived = json.loads(self.s3.objects[self.latest]["Body"])
        self.assertEqual(derived["version"], "0.0.30")
        self.assertTrue(derived["platforms"]["windows-x86_64"]["url"].startswith(mirror.ORIGIN))
        self.current.return_value = self.meta
        self.promote()
        self.assertEqual(self.s3.objects[self.latest]["Body"], self.files["latest.json"])
        self.assertEqual(self.s3.writes[-2:], [self.alias, self.latest])

    def test_future_github_only_script_fails_closed(self):
        files = self.files | {"install.ps1": b"download from github only"}
        files["SHA256SUMS"] = sums(files)
        with self.assertRaises(ValueError):
            self.promote(files)
        self.assertNotIn(self.alias, self.s3.objects)
        self.assertNotIn(self.latest, self.s3.objects)

    def test_retry_can_repair_headers_only_for_identical_bytes(self):
        self.promote()
        key = "winer/v0.0.31/latest.json"
        self.s3.objects[key]["CacheControl"] = "no-cache"
        self.promote()
        self.assertEqual(self.s3.objects[key]["CacheControl"], mirror.IMMUTABLE)
        self.assertEqual(self.s3.writes.count(key), 2)

    def test_changed_release_id_or_same_version_manifest_fails_closed(self):
        self.current.return_value = self.meta | {"id": 12345}
        with self.assertRaises(ValueError):
            self.promote()
        self.assertNotIn(self.alias, self.s3.objects)
        self.current.return_value = self.meta
        self.promote()
        self.s3.objects[self.latest]["Body"] = b'{"version":"0.0.31"}'
        with self.assertRaises(ValueError):
            self.promote()
        self.assertEqual(self.s3.writes.count(self.latest), 1)

    def test_archive_readback_failure_or_changed_bytes_cannot_publish(self):
        self.s3.corrupt = "winer/v0.0.31/install.ps1"
        for _ in range(2):
            with self.assertRaises(ValueError):
                self.promote()
            self.assertNotIn(self.alias, self.s3.objects)
            self.assertNotIn(self.latest, self.s3.objects)
        self.assertEqual(self.s3.writes.count(self.s3.corrupt), 1)

    def test_failed_alias_or_manifest_can_be_retried_without_reupload(self):
        for key in [self.alias, self.latest]:
            self.s3.fail = key
            with self.assertRaises(RuntimeError):
                self.promote()
            self.assertNotIn(self.latest, self.s3.objects)
        self.s3.fail = None
        self.promote()
        self.assertEqual(len(self.s3.writes), 7)

    def test_a_script_without_release_metadata_is_named_not_a_key_error(self):
        self.s3.objects[self.alias] = {
            "Body": b"seeded by hand",
            "ContentLength": 14,
            "ETag": '"seeded"',
            "ContentType": "text/plain",
            "CacheControl": "no-store",
            "Metadata": {},
        }
        with self.assertRaisesRegex(mirror.MirrorError, "winer/install.ps1"):
            self.promote()
        self.assertNotIn(self.latest, self.s3.objects)

    def test_historical_release_archives_only_even_if_github_latest_rolls_back(self):
        old, files = old_release()
        self.promote(files, "v0.0.30", 30)
        self.assertEqual(len(self.s3.writes), 5)
        self.promote()
        self.current.return_value = old
        self.promote(files, "v0.0.30", 30)
        self.assertEqual(json.loads(self.s3.objects[self.latest]["Body"])["version"], "0.0.31")

    def test_latest_moves_while_updating_install_script(self):
        self.current.side_effect = [self.meta, release("v0.0.32", 32)[0]]
        self.promote()
        self.assertNotIn(self.latest, self.s3.objects)

    def test_prepare_requires_both_attestation_and_signature(self):
        with tempfile.TemporaryDirectory() as root:
            for name, body in self.files.items():
                (Path(root) / name).write_bytes(body)
            with (
                patch.object(mirror, "github_release", return_value=self.meta),
                patch.object(mirror, "run") as call,
            ):
                for check in ["attestation", "verify-signatures"]:

                    def reject(args):
                        if check in args:
                            raise RuntimeError("bad proof")

                    call.side_effect = reject
                    with self.assertRaisesRegex(RuntimeError, "bad proof"):
                        mirror.prepare(self.tag, Path(root))
                call.side_effect = None
                self.assertEqual(
                    mirror.prepare(self.tag, Path(root)), (31, digest(self.files["SHA256SUMS"]))
                )
        self.assertFalse(self.s3.writes)

    def test_exact_remote_inventory_digest_and_size(self):
        mirror.check_assets(self.meta, self.files, self.tag)
        assets = self.meta["assets"]
        for invalid in (
            assets[:-1],
            assets + [assets[0]],
            [assets[0] | {"name": "../escape"}, *assets[1:]],
            [assets[0] | {"state": "pending"}, *assets[1:]],
            [assets[0] | {"size": 1}, *assets[1:]],
            [*assets[:-1], assets[-1] | {"digest": "sha256:" + "0" * 64}],
        ):
            with self.assertRaises(ValueError):
                mirror.check_assets(self.meta | {"assets": invalid}, self.files, self.tag)

    def test_unsafe_input_and_unpublished_releases_are_rejected(self):
        for tag in ("0.0.31", "v01.0.0", "v1.2.3-beta.1", "v1.2.3/../test", "v1.2.3\n"):
            with self.subTest(tag=tag), self.assertRaises(ValueError):
                mirror.version(tag)
        for change in (
            {"draft": True},
            {"prerelease": True},
            {"id": None},
            {"tag_name": "v9.9.9"},
            {"draft": 0},
        ):
            with self.subTest(change=change), self.assertRaises(ValueError):
                mirror.release_id(self.meta | change, self.tag)


def jobs(path):
    """A workflow's jobs (two spaces in under `jobs:`), each split into its steps by name. The
    lines before the first step are under ''."""
    lines = (ROOT / path).read_text(encoding="utf-8").splitlines()
    start = lines.index("jobs:")
    found, job, step = {"": {"": lines[:start]}}, None, ""
    for line in lines[start + 1 :]:
        if name := re.fullmatch(r"  ([a-z0-9-]+):", line):
            job, step = name.group(1), ""
            found[job] = {"": []}
            continue
        if name := re.fullmatch(r"      - name: (.+)", line):
            step = name.group(1)
            found[job][step] = []
        assert not re.match(r"      - (uses|run):", line), f"{path}: a step without a name"
        found[job][step].append(line)
    return {job: {step: "\n".join(text) for step, text in steps.items()} for job, steps in found.items()}


R2_SECRET = re.compile(r"R2_(ACCOUNT_ID|ACCESS_KEY_ID|SECRET_ACCESS_KEY)")
PRESENCE = re.compile(r"secrets\.R2_(ACCOUNT_ID|ACCESS_KEY_ID|SECRET_ACCESS_KEY) != ''")


class WorkflowTests(unittest.TestCase):
    """The R2 credentials reach two steps, through environment `release`, and nothing else."""

    def assertPresenceOnly(self, text):
        """Each credential read once, and only compared to the empty string (its name may appear
        in a message)."""
        self.assertEqual(len(re.findall(r"secrets\.R2_", text)), 3)
        self.assertEqual(len(PRESENCE.findall(text)), 3, "only compared to the empty string")

    def assertValues(self, text):
        for name in SECRETS:
            self.assertIn(f"{name}: ${{{{ secrets.{name} }}}}", text)

    def test_release_yml_hands_the_credentials_to_r2_stage_and_r2_promote_only(self):
        workflow = jobs(".github/workflows/release.yml")
        for job, steps in workflow.items():
            if job not in {"r2-stage", "r2-promote"}:
                for step, text in steps.items():
                    self.assertNotRegex(text, R2_SECRET, f"{job} › {step or 'job keys'}")
        stage = workflow["r2-stage"]
        self.assertIn("environment: release", stage[""])
        self.assertNotRegex(stage[""], R2_SECRET)
        names = list(stage)[1:]
        self.assertPresenceOnly(stage[names[0]])
        writer = [name for name in names if "secrets.R2_" in stage[name] and name != names[0]]
        self.assertEqual(len(writer), 1, "one step holds the credentials")
        self.assertValues(stage[writer[0]])
        self.assertRegex(stage[writer[0]], r"mirror_r2\.py stage\s")
        promote = workflow["r2-promote"][""]
        self.assertIn("uses: ./.github/workflows/mirror-r2.yml", promote)
        self.assertValues(promote)

    def test_mirror_r2_yml_declares_the_environment_and_one_writing_step(self):
        workflow = jobs(".github/workflows/mirror-r2.yml")
        header = workflow[""][""]
        for name in SECRETS:
            self.assertRegex(header, rf"\n      {name}:\n        required: true")
        self.assertEqual(len(R2_SECRET.findall(header)), 3)
        (job,) = [job for job in workflow if job]
        steps = workflow[job]
        self.assertIn("environment: release", steps[""])
        self.assertNotRegex(steps[""], R2_SECRET)
        names = list(steps)[1:]
        self.assertPresenceOnly(steps[names[0]])
        writer = [name for name in names[1:] if R2_SECRET.search(steps[name])]
        self.assertEqual(len(writer), 1)
        self.assertValues(steps[writer[0]])
        self.assertRegex(steps[writer[0]], r"mirror_r2\.py promote\s")

    def test_no_workflow_inherits_secrets(self):
        for path in (ROOT / ".github/workflows").glob("*.yml"):
            with self.subTest(workflow=path.name):
                self.assertNotRegex(path.read_text(encoding="utf-8"), r"secrets:\s*inherit")
        self.assertNotRegex((ROOT / ".github/workflows/ci.yml").read_text(), R2_SECRET)

    def test_publish_waits_for_r2_stage_and_the_gate(self):
        workflow = jobs(".github/workflows/release.yml")
        publish = workflow["publish-release"]
        self.assertRegex(publish[""], r"needs: \[[^\]]*\br2-stage\b")
        names = list(publish)
        gate = [name for name in names if "mirror_r2.py gate" in publish[name]]
        self.assertEqual(len(gate), 1)
        self.assertLess(names.index(gate[0]), names.index("Publish the completed draft"))
        updater = workflow["updater"]
        names = list(updater)
        check = [name for name in names if "mirror_r2.py check-manifest" in updater[name]]
        self.assertEqual(len(check), 1)
        self.assertLess(names.index(check[0]), names.index("Generate SHA256SUMS"))

    def test_the_r2_origin_is_one_address_everywhere(self):
        def found(path, pattern):
            match = re.search(pattern, (ROOT / path).read_text(encoding="utf-8"), re.M)
            self.assertIsNotNone(match, path)
            return match.group(1)

        self.assertEqual(mirror.ORIGIN, "https://download.firlab.app/winer")
        for path, pattern in {
            ".github/workflows/release.yml": r"^  R2_PUBLIC_BASE: (\S+)$",
            "app/src-tauri/src/updater/source.rs": r'^const R2_ORIGIN: &str = "([^"]+)";$',
            "scripts/install.ps1": r'^\$Mirror = "([^"]+)"$',
        }.items():
            with self.subTest(path=path):
                self.assertEqual(found(path, pattern), mirror.ORIGIN)
        config = json.loads((ROOT / "app/src-tauri/tauri.conf.json").read_text(encoding="utf-8"))
        self.assertEqual(config["plugins"]["updater"]["endpoints"][0], f"{mirror.ORIGIN}/latest.json")


if __name__ == "__main__":
    unittest.main()
