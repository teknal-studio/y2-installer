import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("./updater-manifest.mjs", import.meta.url));
const asset = "TEKNAL-STUDIO-Y2-Updater-1.1.1-apple-silicon.app.tar.gz";

function generate(t, { version = "1.1.1", tag = "v1.1.1", name = asset, signature = "test-signature\n" } = {}) {
  const directory = mkdtempSync(join(tmpdir(), "updater-manifest-"));
  t.after(() => rmSync(directory, { recursive: true, force: true }));
  const file = join(directory, "app.sig");
  if (signature !== null) writeFileSync(file, signature);
  return spawnSync(process.execPath, [script, version, tag, name, file], { encoding: "utf8" });
}

test("emits a manifest for the signed Apple silicon archive", (t) => {
  const result = generate(t);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(JSON.parse(result.stdout), {
    version: "1.1.1",
    platforms: {
      "darwin-aarch64": {
        url: `https://github.com/teknal-studio/y2-installer/releases/download/v1.1.1/${asset}`,
        signature: "test-signature",
      },
    },
  });
});

for (const [description, options] of [
  ["an empty signature", { signature: "  \n" }],
  ["a missing signature", { signature: null }],
  ["a mismatched version and tag", { tag: "v1.1.2" }],
  ["a mismatched archive name", { name: asset.replace("1.1.1", "1.1.2") }],
  ["a prerelease", { version: "1.1.1-beta", tag: "v1.1.1-beta" }],
]) {
  test(`rejects ${description} without emitting a manifest`, (t) => {
    const result = generate(t, options);
    assert.equal(result.status, 1);
    assert.equal(result.stdout, "");
    assert.ok(result.stderr);
  });
}
