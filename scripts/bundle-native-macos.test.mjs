import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { access, chmod, mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));

test("Finder launches use development data for dev bundles and installed data for release bundles", {
  skip: process.platform === "win32",
}, async (t) => {
  const directory = await mkdtemp(join(tmpdir(), "monocode-bundle-data-"));
  t.after(() => rm(directory, { recursive: true, force: true }));
  const bin = join(directory, "bin");
  const target = join(directory, "target with spaces");
  await mkdir(bin);
  // Exercise packaging without signing or opening an app.
  for (const [name, script] of [
    ["uname", "#!/bin/sh\nprintf 'Darwin\\n'\n"],
    ["codesign", `#!/bin/sh
printf '%s\\n' "$@" > "$SIGN_LOG"
`],
  ]) {
    await writeFile(join(bin, name), script);
    await chmod(join(bin, name), 0o755);
  }
  for (const [profile, override, mode] of [
    ["native-dev", undefined, "dev-data"],
    ["release", undefined, "monocode-data"],
    ["release", "dev-data", "dev-data"],
    ["native-dev", "monocode-data", "monocode-data"],
  ]) {
    await t.test(`${profile}: ${override ?? "default"}`, async () => {
      const output = join(target, profile);
      await mkdir(output, { recursive: true });
      const executable = join(output, "monocode-gpui");
      await writeFile(executable, "#!/bin/sh\nprintf '%s\\n' \"$@\"\n");
      await chmod(executable, 0o755);
      const args = ["scripts/bundle-native-macos.sh", profile, target, "0.16.0"];
      if (override) args.push(override);
      const packaged = spawnSync("bash", args, {
        cwd: root,
        env: {
          ...process.env,
          PATH: `${bin}${delimiter}${process.env.PATH}`,
          MONOCODE_NATIVE_SIGNING_IDENTITY: profile === "release" ? "Test Identity" : "-",
          SIGN_LOG: join(output, "sign.log"),
        },
        encoding: "utf8",
      });
      assert.ifError(packaged.error);
      assert.equal(packaged.status, 0, packaged.stdout + packaged.stderr);
      if (profile === "release") {
        const signed = (await readFile(join(output, "sign.log"), "utf8")).split("\n");
        const index = signed.indexOf("--entitlements");
        assert.ok(index >= 0);
        assert.equal(signed[index + 1], "crates/monocode-gpui/macos/Entitlements.plist");
        const policy = await readFile(join(root, signed[index + 1]), "utf8");
        assert.doesNotMatch(policy, /allow-dyld-environment-variables/);
      }
      const bundle = join(output, "Monocode Native.app/Contents");
      const plist = await readFile(join(bundle, "Info.plist"), "utf8");
      assert.ok(plist.includes(`<key>MonocodeDataMode</key><string>${mode}</string>`));
      assert.ok(plist.includes("<key>CFBundleDevelopmentRegion</key><string>zh-Hans</string>"));
      assert.ok(plist.includes("<key>CFBundleLocalizations</key><array><string>zh-Hans</string></array>"));
      assert.doesNotMatch(plist, /and the agents it runs/);
      // macOS rejects menu bar items from a process that exec'd after launch.
      assert.ok(plist.includes("<key>CFBundleExecutable</key><string>monocode-gpui</string>"));
      await assert.rejects(access(join(bundle, "MacOS/monocode-launcher")));
      const launched = spawnSync(join(bundle, "MacOS/monocode-gpui"), ["--cwd", "a project with spaces"], {
        encoding: "utf8",
      });
      assert.ifError(launched.error);
      assert.equal(launched.status, 0, launched.stderr);
      assert.deepEqual(launched.stdout.trim().split("\n"), ["--cwd", "a project with spaces"]);
    });
  }
});

test("the signed entitlements stay the audited, commented set", async () => {
  const plist = await readFile(
    join(root, "crates/monocode-gpui/macos/Entitlements.plist"),
    "utf8",
  );
  const keys = [...plist.matchAll(/<key>([^<]+)<\/key>/g)].map((match) => match[1]);
  // Changing this list needs a matching audit note in the plist.
  assert.deepEqual(keys, [
    "com.apple.security.cs.allow-jit",
    "com.apple.security.cs.allow-unsigned-executable-memory",
    "com.apple.security.automation.apple-events",
    "com.apple.security.device.audio-input",
    "com.apple.security.device.camera",
    "com.apple.security.cs.disable-library-validation",
  ]);
  // Never ship debugging or dyld-injection holes in the hardened runtime.
  for (const forbidden of [
    "com.apple.security.get-task-allow",
    "com.apple.security.cs.allow-dyld-environment-variables",
  ]) {
    assert.ok(!plist.includes(forbidden), forbidden);
  }
  // Every group of keys is preceded by a comment explaining who needs it.
  for (const group of [
    "com.apple.security.cs.allow-jit",
    "com.apple.security.automation.apple-events",
    "com.apple.security.cs.disable-library-validation",
  ]) {
    const before = plist.slice(0, plist.indexOf(`<key>${group}</key>`)).trimEnd();
    assert.ok(before.endsWith("-->"), `${group} needs an explanatory comment`);
  }
});
