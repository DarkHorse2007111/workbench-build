import assert from "node:assert/strict";
import { copyFile, mkdir, mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { bumpVersion } from "./bump-version.mjs";

const repoRoot = fileURLToPath(new URL("../", import.meta.url));
const managedFiles = [
  "package.json",
  "package-lock.json",
  "Cargo.toml",
  "Cargo.lock",
  "src-tauri/tauri.conf.json",
  "crates/monocode-gpui/Cargo.toml",
  "crates/monocode-gpui/Cargo.lock",
];

test("bumpVersion updates Tauri and native GPUI manifests without touching dependency versions", async (t) => {
  const work = await mkdtemp(join(tmpdir(), "monocode-bump-version-"));
  t.after(() => rm(work, { recursive: true, force: true }));

  for (const rel of managedFiles) {
    const dest = join(work, rel);
    await mkdir(dirname(dest), { recursive: true });
    await copyFile(join(repoRoot, rel), dest);
  }

  bumpVersion(work, "9.8.7");

  const pkg = JSON.parse(await readFile(join(work, "package.json"), "utf8"));
  assert.equal(pkg.version, "9.8.7");

  const pkgLock = JSON.parse(await readFile(join(work, "package-lock.json"), "utf8"));
  assert.equal(pkgLock.version, "9.8.7");
  assert.equal(pkgLock.packages[""].version, "9.8.7");

  const tauriConf = JSON.parse(
    await readFile(join(work, "src-tauri/tauri.conf.json"), "utf8"),
  );
  assert.equal(tauriConf.version, "9.8.7");

  const rootCargo = await readFile(join(work, "Cargo.toml"), "utf8");
  assert.match(rootCargo, /\[workspace\.package\]\nversion = "9\.8\.7"/);
  assert.match(rootCargo, /serde = \{ version = "1"/);

  const rootLock = await readFile(join(work, "Cargo.lock"), "utf8");
  assert.match(rootLock, /name = "monocode"\nversion = "9\.8\.7"/);

  const nativeCargo = await readFile(
    join(work, "crates/monocode-gpui/Cargo.toml"),
    "utf8",
  );
  assert.match(nativeCargo, /\[workspace\.package\]\nversion = "9\.8\.7"/);
  assert.match(nativeCargo, /version\.workspace = true/);
  assert.match(nativeCargo, /rusqlite = \{ version = "0\.40\.2"/);

  const nativeLock = await readFile(
    join(work, "crates/monocode-gpui/Cargo.lock"),
    "utf8",
  );
  assert.match(nativeLock, /name = "monocode-core"\nversion = "9\.8\.7"/);
  assert.match(nativeLock, /name = "monocode-gpui"\nversion = "9\.8\.7"/);
  assert.match(nativeLock, /name = "rusty-leveldb"\nversion = "1\.0\.8"/);
});

test("bumpVersion rejects invalid semver arguments", async (t) => {
  const work = await mkdtemp(join(tmpdir(), "monocode-bump-invalid-"));
  t.after(() => rm(work, { recursive: true, force: true }));
  assert.throws(() => bumpVersion(work, "1.0"), /usage:/);
  assert.throws(() => bumpVersion(work, "v1.0.8"), /usage:/);
});
