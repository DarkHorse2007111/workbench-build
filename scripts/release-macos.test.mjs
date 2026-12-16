import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { test } from "node:test";

const script = resolve(import.meta.dirname, "release-macos.sh");

/** Runs the script with stub tools on PATH that record any call. */
function run(args) {
  const bin = mkdtempSync(join(tmpdir(), "release-macos-test-"));
  const log = join(bin, "calls.log");
  for (const tool of ["node", "cargo", "codesign", "hdiutil", "gh", "git", "uname"]) {
    const stub = join(bin, tool);
    writeFileSync(stub, `#!/bin/sh\necho "${tool} $*" >> "${log}"\nexit 1\n`);
    chmodSync(stub, 0o755);
  }
  const result = spawnSync("/bin/bash", [script, ...args], {
    encoding: "utf8",
    env: { PATH: `${bin}:/usr/bin:/bin`, HOME: bin },
  });
  const called = existsSync(log);
  rmSync(bin, { recursive: true, force: true });
  return { status: result.status, stderr: result.stderr, called };
}

test("a full local release build is refused without --allow-local-build", () => {
  for (const args of [[], ["--publish"]]) {
    const result = run(args);
    assert.equal(result.status, 3, `${args}: ${result.stderr}`);
    assert.match(result.stderr, /Refusing to run a full local release build/);
    assert.match(result.stderr, /github-build-install/);
    assert.match(result.stderr, /--allow-local-build/);
    assert.equal(result.called, false, "no build, git or signing tool may start");
  }
});

test("unknown arguments are rejected before anything runs", () => {
  const result = run(["--allow-local-build", "--bogus"]);
  assert.equal(result.status, 2);
  assert.match(result.stderr, /Usage: .*--allow-local-build \[--publish\]/);
  assert.equal(result.called, false);
});

test("the override passes the guard and reaches the platform check", () => {
  // The stub uname is not Darwin, so the script stops right after the guard.
  const result = run(["--allow-local-build"]);
  assert.equal(result.status, 1);
  assert.match(result.stderr, /Run on macOS/);
  assert.doesNotMatch(result.stderr, /Refusing/);
});
