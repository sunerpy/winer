"""Offline release fixtures. No credentials, SDK installation, signing key or network needed."""

import hashlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import mirror_r2 as mirror


def release(tag="v0.0.31", release_id=31):
    exe = f"winer_{tag[1:]}_x64-setup.exe"
    entry = {
        "url": f"https://github.com/sunerpy/winer/releases/download/{tag}/{exe}",
        "signature": "test-signature",
    }
    manifest = {
        "version": tag[1:],
        "notes": "发布说明\nhttps://github.com/sunerpy/winer",
        "pub_date": "2026-12-21T03:04:05Z",
        "platforms": {"windows-x86_64": entry, "windows-x86_64-nsis": entry},
    }
    script = (
        b"Windows installer"
        if tag == "v0.0.30"
        else (b"WINER_DOWNLOAD_SOURCE https://download.firlab.app/winer")
    )
    data = {
        exe: b"signed executable",
        exe + ".sig": b"test-signature\n",
        "install.ps1": script,
        "latest.json": json.dumps(manifest).encode(),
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


def digest(data):
    return hashlib.sha256(data).hexdigest()


def sums(data):
    return "".join(
        f"{digest(data[name])}  {name}\n" for name in sorted(data) if name != "SHA256SUMS"
    ).encode()


class Bucket:
    """A minimal S3 test double that enforces the same write preconditions."""

    class exceptions:
        class NoSuchKey(Exception):
            pass

    def __init__(self):
        self.objects = {}
        self.writes = []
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
        elif IfNoneMatch != "*" or IfMatch is not None:
            raise AssertionError("missing If-None-Match")
        self.writes.append(Key)
        self.objects[Key] = {
            "Body": b"corrupt" if Key == self.corrupt else Body,
            "ContentLength": len(Body),
            "ETag": f'"{digest(Body)}"',
            "ContentType": ContentType,
            "CacheControl": CacheControl,
            "Metadata": Metadata,
        }


class MirrorTests(unittest.TestCase):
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

    def publish(self, files=None, tag=None, release_id=31):
        mirror.publish(self.s3, self.bucket, tag or self.tag, release_id, files or self.files)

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

    def test_wrong_manifest_even_when_checksums_are_consistent(self):
        for change in ("key", "url", "signature", "version", "extra", "duplicate"):
            obj = json.loads(self.files["latest.json"])
            platforms = obj["platforms"]
            if change == "key":
                del platforms["windows-x86_64"]
            elif change == "url":
                platforms["windows-x86_64-nsis"]["url"] += "?wrong"
            elif change == "signature":
                platforms["windows-x86_64"]["signature"] = "invalid"
            elif change == "version":
                obj["version"] = "0.0.32"
            elif change == "extra":
                platforms["unexpected"] = {}
            raw = json.dumps(obj)
            if change == "duplicate":
                raw = '{"version":"1.0.0",' + raw[1:]
            files = self.files | {"latest.json": raw.encode()}
            files["SHA256SUMS"] = sums(files)
            with self.subTest(change=change), self.assertRaises(ValueError):
                mirror.verified_manifest(files, self.tag)

    def test_origin_files_unchanged_and_both_platform_urls_promoted_last(self):
        self.publish()
        self.assertEqual(self.s3.writes[-2:], [self.alias, self.latest])
        self.assertEqual(len(self.s3.writes), 7)
        for name, payload in self.files.items():
            obj = self.s3.objects[f"winer/{self.tag}/{name}"]
            self.assertEqual(obj["Body"], payload)
            self.assertIn("immutable", obj["CacheControl"])
        for name in (self.latest, self.alias):
            self.assertIn("no-store", self.s3.objects[name]["CacheControl"])
        self.assertEqual(self.s3.objects[self.alias]["Body"], self.files["install.ps1"])
        manifest = json.loads(self.s3.objects[self.latest]["Body"])
        expected = json.loads(self.files["latest.json"])
        exe = "winer_0.0.31_x64-setup.exe"
        for item in expected["platforms"].values():
            item["url"] = f"https://download.firlab.app/winer/{self.tag}/{exe}"
        self.assertEqual(manifest, expected | {"sha256": digest(self.files[exe])})
        self.publish()
        self.assertEqual(len(self.s3.writes), 7, "a matching retry does not overwrite any object")

    def test_v030_archive_only_script_and_conditional_upgrade(self):
        old, files = release("v0.0.30", 30)
        self.current.return_value = old
        self.publish(files, "v0.0.30", 30)
        self.assertIn("winer/v0.0.30/install.ps1", self.s3.objects)
        self.assertNotIn(self.alias, self.s3.objects)
        self.assertEqual(json.loads(self.s3.objects[self.latest]["Body"])["version"], "0.0.30")
        self.current.return_value = self.meta
        self.publish()
        self.assertEqual(json.loads(self.s3.objects[self.latest]["Body"])["version"], "0.0.31")
        self.assertEqual(self.s3.writes[-2:], [self.alias, self.latest])

    def test_future_github_only_script_fails_closed(self):
        files = self.files | {"install.ps1": b"download from github only"}
        files["SHA256SUMS"] = sums(files)
        with self.assertRaises(ValueError):
            self.publish(files)
        self.assertNotIn(self.alias, self.s3.objects)
        self.assertNotIn(self.latest, self.s3.objects)

    def test_retry_can_repair_headers_only_for_identical_bytes(self):
        self.publish()
        key = "winer/v0.0.31/latest.json"
        self.s3.objects[key]["CacheControl"] = "no-cache"
        self.publish()
        self.assertIn("immutable", self.s3.objects[key]["CacheControl"])
        self.assertEqual(self.s3.writes.count(key), 2)

    def test_changed_release_id_or_same_version_manifest_fails_closed(self):
        self.current.return_value = self.meta | {"id": 12345}
        with self.assertRaises(ValueError):
            self.publish()
        self.assertNotIn(self.alias, self.s3.objects)
        self.current.return_value = self.meta
        self.publish()
        self.s3.objects[self.latest]["Body"] = b'{"version":"0.0.31"}'
        with self.assertRaises(ValueError):
            self.publish()
        self.assertEqual(self.s3.writes.count(self.latest), 1)

    def test_archive_readback_failure_or_changed_bytes_cannot_publish(self):
        self.s3.corrupt = "winer/v0.0.31/install.ps1"
        for _ in range(2):
            with self.assertRaises(ValueError):
                self.publish()
            self.assertNotIn(self.alias, self.s3.objects)
            self.assertNotIn(self.latest, self.s3.objects)
        self.assertEqual(self.s3.writes.count(self.s3.corrupt), 1)

    def test_failed_alias_or_manifest_can_be_retried_without_reupload(self):
        for key in [self.alias, self.latest]:
            self.s3.fail = key
            with self.assertRaises(RuntimeError):
                self.publish()
            self.assertNotIn(self.latest, self.s3.objects)
        self.s3.fail = None
        self.publish()
        self.assertEqual(len(self.s3.writes), 7)

    def test_historical_release_archives_only_even_if_github_latest_rolls_back(self):
        old, files = release("v0.0.30", 30)
        self.publish(files, "v0.0.30", 30)
        self.assertEqual(len(self.s3.writes), 5)
        self.publish()
        self.current.return_value = old
        self.publish(files, "v0.0.30", 30)
        self.assertEqual(json.loads(self.s3.objects[self.latest]["Body"])["version"], "0.0.31")

    def test_latest_moves_while_updating_install_script(self):
        self.current.side_effect = [self.meta, release("v0.0.32", 32)[0]]
        self.publish()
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


if __name__ == "__main__":
    unittest.main()
