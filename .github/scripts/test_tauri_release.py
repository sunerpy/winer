"""Offline tests of tauri-release.py's latest.json writer. Stdlib only, no network or signing key."""

import base64
import contextlib
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("tauri_release", HERE / "tauri-release.py")
release = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(release)

TAG = "v0.0.31"
EXE = "winer_0.0.31_x64-setup.exe"
GITHUB = f"https://github.com/sunerpy/winer/releases/download/{TAG}/{EXE}"
R2_BASE = f"https://download.firlab.app/winer/{TAG}"
SIGNATURE = base64.b64encode(
    b"untrusted comment: signature from tauri secret key\nRUQ=\n"
    b"trusted comment: timestamp:1\tfile:winer.exe\nAAAA\n"
).decode()


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


class UpdaterJson(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        root = Path(scratch.name)
        self.dist, self.evidence, self.out = root / "dist", root / "evidence", root / "latest.json"
        self.dist.mkdir()
        self.evidence.mkdir()
        self.notes = root / "body.md"
        self.notes.write_text("发布说明\n", encoding="utf-8")
        self.files = []
        self.add("nsis", EXE)
        self.write_evidence()

    def add(self, kind, name):
        payload = self.dist / name
        payload.write_bytes(f"installer {name}".encode())
        (self.dist / f"{name}.sig").write_text(SIGNATURE + "\n", encoding="utf-8")
        for item_kind, item in ((kind, payload), ("signature", self.dist / f"{name}.sig")):
            self.files.append(
                {
                    "kind": item_kind,
                    "name": item.name,
                    "sha256": digest(item),
                    "signature": item_kind != "signature",
                    "size": item.stat().st_size,
                }
            )

    def write_evidence(self):
        record = {
            "files": sorted(self.files, key=lambda item: item["name"]),
            "platform": "windows",
            "schema_version": 1,
            "target": "x86_64-pc-windows-msvc",
            "updater": {"kind": "nsis", "name": EXE, "signature": f"{EXE}.sig"},
            "updater_enabled": True,
            "updater_platform": "windows-x86_64",
        }
        (self.evidence / "x86_64-pc-windows-msvc.json").write_text(json.dumps(record))

    def run_writer(self, *extra):
        argv = [
            "updater-json",
            "--dist",
            str(self.dist),
            "--evidence-dir",
            str(self.evidence),
            "--repo",
            "sunerpy/winer",
            "--tag",
            TAG,
            "--version",
            TAG[1:],
            "--notes-file",
            str(self.notes),
            "--out",
            str(self.out),
            *extra,
        ]
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            release.main(argv)
        return json.loads(self.out.read_text(encoding="utf-8"))

    def assertRefused(self, *extra):
        """tauri-release's own failure, not argparse's usage error."""
        with self.assertRaises(SystemExit) as refused:
            self.run_writer(*extra)
        self.assertRegex(str(refused.exception.code), r"^tauri-release: ")
        self.assertFalse(self.out.exists(), "a refused manifest is never written")

    def test_without_the_new_options_the_manifest_is_unchanged(self):
        manifest = self.run_writer()
        self.assertEqual(set(manifest), {"notes", "platforms", "pub_date", "version"})
        self.assertEqual(manifest["version"], "0.0.31")
        self.assertEqual(manifest["notes"], "发布说明")
        entry = {"signature": SIGNATURE, "url": GITHUB}
        self.assertEqual(
            manifest["platforms"], {"windows-x86_64": entry, "windows-x86_64-nsis": entry}
        )

    def test_a_github_base_writes_the_same_urls_as_the_default(self):
        default = self.run_writer()["platforms"]
        based = self.run_writer("--url-base", f"https://github.com/sunerpy/winer/releases/download/{TAG}")
        self.assertEqual(based["platforms"], default)

    def test_the_r2_base_points_both_platforms_at_the_same_installer(self):
        manifest = self.run_writer("--url-base", R2_BASE)
        for entry in manifest["platforms"].values():
            self.assertEqual(entry["url"], f"{R2_BASE}/{EXE}")
            self.assertEqual(entry["signature"], SIGNATURE)
        self.assertNotIn("sha256", manifest)

    def test_with_sha256_writes_the_installer_digest(self):
        for base in (R2_BASE, None):
            extra = ("--with-sha256",) + (("--url-base", base) if base else ())
            manifest = self.run_writer(*extra)
            self.assertEqual(manifest["sha256"], digest(self.dist / EXE))

    def test_unsafe_bases_are_refused(self):
        for base in (
            f"http://download.firlab.app/winer/{TAG}",
            f"{R2_BASE}?x=1",
            f"{R2_BASE}#top",
            f"{R2_BASE}/",
            "https://download.firlab.app/winer/v0.0.30",
            f"https://user@download.firlab.app/winer/{TAG}",
            f"https://download.firlab.app:8443/winer/{TAG}",
            f"https://download.firlab.app/winer/../{TAG}",
            f"https://download.firlab.app/win er/{TAG}",
            TAG,
        ):
            with self.subTest(base=base):
                self.assertRefused("--url-base", base)

    def test_with_sha256_needs_one_installer_for_every_platform(self):
        self.add("msi", "winer_0.0.31_x64_en-US.msi")
        self.write_evidence()
        manifest = self.run_writer()
        self.assertIn("windows-x86_64-msi", manifest["platforms"])
        self.out.unlink()
        self.assertRefused("--with-sha256")


if __name__ == "__main__":
    unittest.main()
