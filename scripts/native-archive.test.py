"""Exercise the private archive gate with synthetic data only."""

import json
import os
import plistlib
import runpy
import struct
import tempfile
import unittest
from pathlib import Path
from zipfile import ZipFile

gate = runpy.run_path(str(Path(__file__).with_name("native-archive.py")))
version = "1.0.12"
stem = "Monocode-Native-" + version
app_zip = Path(stem + ".zip")
outer = Path("artifact.zip")
source = {"sha": "1" * 40, "tree": {"sha": "2" * 40}}
mirror = {"sha": "3" * 40, "tree": source["tree"], "parents": []}


def save(name, contents):
    Path(name).write_text(json.dumps(contents))


class ArchiveTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.addCleanup(os.chdir, os.getcwd())
        os.chdir(tmp.name)
        repo = {"full_name": gate["MIRROR"]}
        save("run.json", dict(id=42, repository=repo, head_repository=repo,
                              head_sha=mirror["sha"], head_branch="main",
                              path=".github/workflows/macos-native.yml",
                              event="workflow_dispatch", status="completed",
                              conclusion="success", run_number=4, run_attempt=1))
        save("mirror.json", mirror)
        self.make_app()
        self.record = gate["build_record"](app_zip, version, 42, 4, 1, mirror["sha"])

    def make_app(self, cpu=0x0100000C):
        root = "Monocode Native.app/Contents/"
        info = dict(CFBundleIdentifier="dev.usemono.gpui", CFBundleExecutable="monocode-gpui",
                    CFBundleShortVersionString=version, MonocodeNativeVersion=version)
        with ZipFile(app_zip, "w") as app:
            app.writestr(root + "Info.plist", plistlib.dumps(info))
            app.writestr(root + "MacOS/monocode-gpui", struct.pack("<IIII", 0xFEEDFACF, cpu, 0, 2))

    def package(self):
        with ZipFile(outer, "w") as package:
            package.write(app_zip)
            package.writestr("signed-build.json", json.dumps(self.record))
        app_zip.unlink()
        artifact = dict(name=stem, expired=False, workflow_run=dict(id=42, head_sha=mirror["sha"]),
                        digest="sha256:" + gate["digest"](outer))
        save("artifacts.json", {"artifacts": [artifact]})

    def archive(self):
        gate["archive"](source, "v1.0.12-build.42", version, "42")

    def test_release_assets(self):
        self.package()
        self.archive()
        manifest = json.loads(Path("build-manifest.json").read_text())
        self.assertEqual(manifest["source_sha"], source["sha"])
        self.assertEqual(manifest["zip_sha256"], gate["digest"](app_zip))
        self.assertEqual(Path("SHA256SUMS.txt").read_text(),
                         f"{manifest['zip_sha256']}  {app_zip}\n")

    def test_wrong_tree(self):
        save("mirror.json", dict(mirror, tree={"sha": "4" * 40}))
        with self.assertRaisesRegex(ValueError, "Snapshot mismatch"):
            self.archive()

    def test_tampered_artifact(self):
        self.package()
        outer.write_bytes(b"tampered")
        with self.assertRaisesRegex(ValueError, "Artifact digest"):
            self.archive()

    def test_wrong_architecture(self):
        self.make_app(0x01000007)
        self.package()
        with self.assertRaisesRegex(ValueError, "arm64"):
            self.archive()

    def test_wrong_zip_digest(self):
        self.record["zip_sha256"] = "0" * 64
        self.package()
        with self.assertRaisesRegex(ValueError, "metadata mismatch"):
            self.archive()

    def test_wrong_certificate(self):
        self.record["certificate_sha256"] = "0" * 64
        self.package()
        with self.assertRaisesRegex(ValueError, "metadata mismatch"):
            self.archive()


if __name__ == "__main__":
    unittest.main()
