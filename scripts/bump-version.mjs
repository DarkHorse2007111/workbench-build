#!/usr/bin/env node
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

function replaceFirst(path, pattern, replacement) {
  const text = readFileSync(path, "utf8");
  const next = text.replace(pattern, replacement);
  if (next === text) {
    throw new Error(`failed to update ${path}`);
  }
  writeFileSync(path, next);
}

export function bumpVersion(root, version) {
  if (!version || !/^\d+\.\d+\.\d+$/.test(version)) {
    throw new Error("usage: npm run set-version -- 0.1.1");
  }

  replaceFirst(
    join(root, "package.json"),
    /("version": ")[^"]+(")/,
    `$1${version}$2`,
  );
  // The lockfile carries the version twice: once at the top and once on the
  // root package. Missing them left npm's lockfile claiming 0.1.0 sixteen
  // releases later. The second pattern is anchored on `packages` because the
  // top-level object repeats the same name/version pair.
  replaceFirst(
    join(root, "package-lock.json"),
    /^(\{\n\s*"name": "monocode-desktop",\n\s*"version": ")[^"]+(")/,
    `$1${version}$2`,
  );
  replaceFirst(
    join(root, "package-lock.json"),
    /("packages": \{\n\s*"": \{\n\s*"name": "monocode-desktop",\n\s*"version": ")[^"]+(")/,
    `$1${version}$2`,
  );
  replaceFirst(
    join(root, "Cargo.toml"),
    /^(\[workspace\.package\]\nversion = ")[^"]+(")/m,
    `$1${version}$2`,
  );
  replaceFirst(
    join(root, "src-tauri/tauri.conf.json"),
    /("version": ")[^"]+(")/,
    `$1${version}$2`,
  );
  replaceFirst(
    join(root, "Cargo.lock"),
    /(name = "monocode"\nversion = ")[^"]+(")/,
    `$1${version}$2`,
  );
  // Keep the standalone native GPUI workspace and its lockfile aligned with
  // the Tauri shell; `--locked` builds fail if either lags behind.
  replaceFirst(
    join(root, "crates/monocode-gpui/Cargo.toml"),
    /^(\[workspace\.package\]\nversion = ")[^"]+(")/m,
    `$1${version}$2`,
  );
  replaceFirst(
    join(root, "crates/monocode-gpui/Cargo.lock"),
    /(name = "monocode-core"\nversion = ")[^"]+(")/,
    `$1${version}$2`,
  );
  replaceFirst(
    join(root, "crates/monocode-gpui/Cargo.lock"),
    /(name = "monocode-gpui"\nversion = ")[^"]+(")/,
    `$1${version}$2`,
  );
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(resolve(process.argv[1])).href
) {
  const root = join(dirname(fileURLToPath(import.meta.url)), "..");
  const version = process.argv[2];
  try {
    bumpVersion(root, version);
    console.log(`version ${version}`);
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    process.exit(1);
  }
}
