import { readFileSync } from "node:fs";

try {
  const args = process.argv.slice(2);
  if (args.length !== 4) {
    throw new Error("Usage: updater-manifest.mjs <bundle-version> <release-tag> <asset-name> <signature-file>");
  }

  const [version, tag, asset, signatureFile] = args;
  if (!/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version) || tag !== `v${version}`) {
    throw new Error("The bundle version must be a stable release version matching its tag.");
  }
  if (asset !== `TEKNAL-STUDIO-Y2-Updater-${version}-apple-silicon.app.tar.gz`) {
    throw new Error("The updater archive name must match the bundle version and platform.");
  }

  const signature = readFileSync(signatureFile, "utf8").trim();
  if (!signature) throw new Error("The updater signature file is empty.");

  const releases = "https://github.com/teknal-studio/y2-installer/releases/download";
  const manifest = {
    version,
    platforms: {
      "darwin-aarch64": { url: `${releases}/${tag}/${asset}`, signature },
    },
  };

  process.stdout.write(JSON.stringify(manifest, null, 2) + "\n");
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
