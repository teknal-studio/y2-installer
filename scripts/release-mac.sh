#!/bin/bash
# Build the signed, notarized disk image and updater archive for Apple silicon.
#
#     scripts/release-mac.sh
#
# Tauri does not sign the flasher it copies into the app, so the app is signed
# here from the inside out, and the disk image is made here too.
# Needs: the Developer ID certificate in the keychain, a notarytool keychain
# profile, python3, and `pnpm install` to have run.
#
#     SIGN_IDENTITY    the certificate's name
#     NOTARY_PROFILE   the notarytool keychain profile; "skip" makes a local DMG
#     RELEASE_TAG      stable tag, defaults to v<bundle version>
#     UPDATER_PUBLIC_KEY              contents of the Tauri updater public key
#     TAURI_SIGNING_PRIVATE_KEY_PATH  path to the matching Tauri private key
#     TAURI_SIGNING_PRIVATE_KEY_PASSWORD  password for the private key
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT="$PWD"
IDENTITY="${SIGN_IDENTITY:-Developer ID Application: Human Balance AI LLC (T6R96J3XD3)}"
PROFILE="${NOTARY_PROFILE:-y2-notary}"
NAME="TEKNAL STUDIO Y2 Updater"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' src-tauri/Cargo.toml | head -1)"
TARGET="${CARGO_TARGET_DIR:-$ROOT/src-tauri/target}"
TRIPLE="aarch64-apple-darwin"
APP="$TARGET/$TRIPLE/release/bundle/macos/$NAME.app"
OUT="$ROOT/release"
TAG="${RELEASE_TAG:-v$VERSION}"
STEM="TEKNAL-STUDIO-Y2-Updater-$VERSION-apple-silicon"
CONFIG_VERSION="$(node -p 'require("./src-tauri/tauri.conf.json").version')"
PACKAGE_VERSION="$(node -p 'require("./package.json").version')"
if [[ "$(uname -m)" != arm64 || "$VERSION" != "$CONFIG_VERSION" || "$VERSION" != "$PACKAGE_VERSION" || "$TAG" != "v$VERSION" ]]; then
  echo "Build on Apple silicon with matching package, Cargo, Tauri and release tag versions." >&2
  exit 1
fi

mkdir -p "$OUT"
LOCK="$OUT/.build-lock"
if ! mkdir "$LOCK"; then
  echo "Another release build holds $LOCK." >&2
  exit 1
fi
WORK=""
trap 'if [ -n "$WORK" ]; then rm -rf "$WORK"; fi; rmdir "$LOCK"' EXIT
WORK="$(mktemp -d "$OUT/.build.XXXXXX")"
STAGE="$WORK/assets"
mkdir "$STAGE"
DMG="$STAGE/$STEM.dmg"
ARCHIVE="$STAGE/$STEM.app.tar.gz"
RELEASE="$OUT/$TAG"

set -- --target "$TRIPLE" --bundles app
if [ "$PROFILE" != "skip" ]; then
  : "${UPDATER_PUBLIC_KEY:?Set the release updater public key}"
  : "${TAURI_SIGNING_PRIVATE_KEY_PATH:?Set the release updater private key path}"
  if [ ! -r "$TAURI_SIGNING_PRIVATE_KEY_PATH" ] || [ -e "$RELEASE" ]; then
    echo "The signing key must be readable and the release output directory must be new." >&2
    exit 1
  fi
  node -e '
    const pubkey = process.env.UPDATER_PUBLIC_KEY.trim();
    if (!pubkey) throw new Error("The updater public key is empty.");
    process.stdout.write(JSON.stringify({ plugins: { updater: { pubkey } } }));
  ' \
    > "$WORK/updater.json"
  set -- "$@" --config "$WORK/updater.json"
fi

echo "== Building $NAME $VERSION"
# Keep signing credentials out of the app and its build subprocesses.
(
  unset TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PATH TAURI_SIGNING_PRIVATE_KEY_PASSWORD
  pnpm tauri build "$@"
)
BUNDLE_VERSION="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")"
if [ "$VERSION" != "$BUNDLE_VERSION" ]; then
  echo "The built app version does not match the release version." >&2
  exit 1
fi

echo "== Signing"
FLASH="$APP/Contents/Resources/y2-flash"
cat > "$WORK/flash.entitlements" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>com.apple.security.cs.allow-unsigned-executable-memory</key><true/>
</dict></plist>
PLIST
while IFS= read -r -d '' file; do
  if [ "$file" != "$FLASH/y2-flash" ] && file -b "$file" | grep -q "Mach-O"; then
    codesign --force --options runtime --timestamp -s "$IDENTITY" "$file" 2>/dev/null
  fi
done < <(find "$FLASH" -type f -print0)
codesign --force --options runtime --timestamp \
  --entitlements "$WORK/flash.entitlements" -s "$IDENTITY" "$FLASH/y2-flash"
codesign --force --options runtime --timestamp -s "$IDENTITY" "$APP"
codesign --verify --deep --strict "$APP"

if [ "$PROFILE" != "skip" ]; then
  echo "== Notarizing the app"
  ditto -c -k --keepParent "$APP" "$WORK/app.zip"
  xcrun notarytool submit "$WORK/app.zip" --keychain-profile "$PROFILE" --wait
  xcrun stapler staple "$APP"
  xcrun stapler validate "$APP"
  codesign --verify --deep --strict "$APP"
fi

echo "== Making the disk image"
VENV="$ROOT/.venv-dmg"
if [ ! -x "$VENV/bin/dmgbuild" ]; then
  python3 -m venv "$VENV"
  "$VENV/bin/pip" install --quiet "dmgbuild==1.6.7"
fi
tiffutil -cathidpicheck assets/dmg/background.png "assets/dmg/background@2x.png" \
  -out "$WORK/background.tiff" 2>/dev/null
"$VENV/bin/dmgbuild" -s assets/dmg/settings.py \
  -D app="$APP" -D background="$WORK/background.tiff" "$NAME" "$DMG"
codesign --force --timestamp -s "$IDENTITY" "$DMG"

if [ "$PROFILE" = "skip" ]; then
  mv -f "$DMG" "$OUT/$STEM.dmg"
  echo "== Local DMG (NOTARY_PROFILE=skip): $OUT/$STEM.dmg"
  exit 0
fi

echo "== Notarizing the disk image"
xcrun notarytool submit "$DMG" --keychain-profile "$PROFILE" --wait
xcrun stapler staple "$DMG"
spctl -a -t open --context context:primary-signature -vv "$DMG"
xcrun stapler validate "$DMG"

echo "== Packaging the updater"
# Preserve bundle paths, modes and symlinks. Tauri unpacks the tar entries
# directly, so keep macOS AppleDouble sidecars out of the archive.
tar --no-mac-metadata --no-xattrs -czf "$ARCHIVE" -C "$(dirname "$APP")" "$(basename "$APP")"
mkdir "$WORK/extracted"
tar -xzf "$ARCHIVE" -C "$WORK/extracted"
codesign --verify --deep --strict "$WORK/extracted/$NAME.app"
xcrun stapler validate "$WORK/extracted/$NAME.app"
(
  unset TAURI_SIGNING_PRIVATE_KEY
  pnpm tauri signer sign --app-version "$BUNDLE_VERSION" "$ARCHIVE"
)
node scripts/updater-manifest.mjs "$BUNDLE_VERSION" "$TAG" "$(basename "$ARCHIVE")" "$ARCHIVE.sig" \
  > "$STAGE/latest.json"

# Stage all outputs on the same filesystem and expose them in one rename.
mv "$STAGE" "$RELEASE"
echo "== Done: $RELEASE"
