"""Validate the signed ZIP without executing its contents (macOS and Linux)."""

import hashlib
import json
import plistlib
import re
import shutil
import struct
import sys
from pathlib import Path
from zipfile import ZipFile

MIRROR = "DarkHorse2007111/workbench-build"
SHA1 = "59fb1d01825509899c98042090c22713bdd15dd4"
SHA256 = "D1A7F188FE1A8D25A1BBCE3D8CC42E34B6149AA32B226C138D4B454563277015"
BUNDLE = "dev.usemono.gpui"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def inspect_zip(path, version):
    root = "Monocode Native.app/Contents/"
    with ZipFile(path) as app:
        names = app.namelist()
        require(len(names) == len(set(names)) and not app.testzip(), "Invalid app ZIP")
        info = plistlib.loads(app.read(root + "Info.plist"))
        require(info["CFBundleIdentifier"] == BUNDLE, "Unexpected bundle ID")
        require(info["CFBundleShortVersionString"] == version == info["MonocodeNativeVersion"],
                "Unexpected version")
        require(info["CFBundleExecutable"] == "monocode-gpui", "Unexpected executable")
        with app.open(root + "MacOS/monocode-gpui") as binary:
            # Thin 64-bit little-endian Mach-O, CPU_TYPE_ARM64, MH_EXECUTE.
            magic, cpu, _, kind = struct.unpack("<IIII", binary.read(16))
            require((magic, cpu, kind) == (0xFEEDFACF, 0x0100000C, 2), "Expected arm64")


def build_record(path, version, run_id, number, attempt, commit):
    inspect_zip(path, version)
    return dict(version=version, mirror_repository=MIRROR, mirror_run_id=int(run_id),
                run_number=int(number), run_attempt=int(attempt), mirror_sha=commit,
                zip=path.name, zip_sha256=digest(path), certificate_sha1=SHA1,
                certificate_sha256=SHA256, bundle_id=BUNDLE, architecture="arm64")


def archive(source, tag, version, run_id):
    require(re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version), "Invalid version")
    require(re.fullmatch(r"v" + re.escape(version) + r"(-build\.[0-9]+(\.[0-9]+)*)?", tag),
            "Tag must match version")
    run = json.loads(Path("run.json").read_text())
    require(run["id"] == int(run_id) and run["repository"]["full_name"] == MIRROR
            and run["head_repository"]["full_name"] == MIRROR
            and run["path"] == ".github/workflows/macos-native.yml"
            and run["event"] == "workflow_dispatch" and run["head_branch"] == "main"
            and run["status"] == "completed" and run["conclusion"] == "success",
            "Unexpected mirror run")
    mirror = json.loads(Path("mirror.json").read_text())
    require(mirror["sha"] == run["head_sha"] and not mirror["parents"]
            and mirror["tree"]["sha"] == source["tree"]["sha"], "Snapshot mismatch")

    stem = "Monocode-Native-" + version
    artifacts = json.loads(Path("artifacts.json").read_text())["artifacts"]
    artifact, = [a for a in artifacts if a["name"] == stem and not a["expired"]]
    require(artifact["workflow_run"]["id"] == run["id"] and
            artifact["workflow_run"]["head_sha"] == mirror["sha"], "Wrong artifact")
    outer = Path("artifact.zip")
    require(artifact["digest"] == "sha256:" + digest(outer), "Artifact digest mismatch")
    path = Path(stem + ".zip")
    with ZipFile(outer) as package:
        require(sorted(package.namelist()) == sorted([path.name, "signed-build.json"]),
                "Unexpected artifact contents")
        with package.open(path.name) as src, path.open("xb") as dst:
            shutil.copyfileobj(src, dst)
        # The trusted macOS workflow writes this only after codesign and policy checks.
        signed = json.loads(package.read("signed-build.json"))
    record = build_record(path, version, run_id, run["run_number"], run["run_attempt"], mirror["sha"])
    require(record == signed, "ZIP or signing metadata mismatch")
    record.update(source_sha=source["sha"], tree_sha=source["tree"]["sha"], release_tag=tag)
    Path("SHA256SUMS.txt").write_text(f"{record['zip_sha256']}  {path.name}\n")
    Path("build-manifest.json").write_text(json.dumps(record, indent=2) + "\n")


if __name__ == "__main__":
    if sys.argv[1] == "record":
        leaf = Path(sys.argv[2]).read_bytes()
        require(hashlib.sha256(leaf).hexdigest().upper() == SHA256
                and hashlib.sha1(leaf).hexdigest() == SHA1, "Signing certificate mismatch")
        record = build_record(Path(sys.argv[3]), *sys.argv[4:])
        Path("signed-build.json").write_text(json.dumps(record, indent=2) + "\n")
        print(record["zip_sha256"])
    elif sys.argv[1] == "archive":
        archive(json.loads(Path("source.json").read_text()), *sys.argv[2:])
    else:
        sys.exit("Expected record or archive")
