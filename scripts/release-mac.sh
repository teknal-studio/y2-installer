#!/bin/bash
# Build the Mac release: a signed, notarized disk image for Apple silicon.
#
#     scripts/release-mac.sh
#
# Tauri does not sign the flasher it copies into the app, so the app is signed
# here from the inside out, and the disk image is made here too.
# Needs: the Developer ID certificate in the keychain, a notarytool keychain
# profile, python3, and `pnpm install` to have run.
#
#     SIGN_IDENTITY    the certificate's name
#     NOTARY_PROFILE   the notarytool keychain profile; "skip" leaves notarizing out
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT="$PWD"
IDENTITY="${SIGN_IDENTITY:-Developer ID Application: Human Balance AI LLC (T6R96J3XD3)}"
PROFILE="${NOTARY_PROFILE:-y2-notary}"
NAME="TEKNAL STUDIO Y2 Updater"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' src-tauri/Cargo.toml | head -1)"
TARGET="${CARGO_TARGET_DIR:-$ROOT/src-tauri/target}"
APP="$TARGET/release/bundle/macos/$NAME.app"
OUT="$ROOT/release"
DMG="$OUT/TEKNAL-STUDIO-Y2-Updater-$VERSION-apple-silicon.dmg"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

echo "== Building $NAME $VERSION"
pnpm tauri build --bundles app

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

echo "== Making the disk image"
VENV="$ROOT/.venv-dmg"
if [ ! -x "$VENV/bin/dmgbuild" ]; then
  python3 -m venv "$VENV"
  "$VENV/bin/pip" install --quiet "dmgbuild==1.6.7"
fi
tiffutil -cathidpicheck assets/dmg/background.png "assets/dmg/background@2x.png" \
  -out "$WORK/background.tiff" 2>/dev/null
mkdir -p "$OUT"
rm -f "$DMG"
"$VENV/bin/dmgbuild" -s assets/dmg/settings.py \
  -D app="$APP" -D background="$WORK/background.tiff" "$NAME" "$DMG"
codesign --force --timestamp -s "$IDENTITY" "$DMG"

if [ "$PROFILE" = "skip" ]; then
  echo "== Not notarized (NOTARY_PROFILE=skip): $DMG"
  exit 0
fi

echo "== Notarizing (this can take a while)"
xcrun notarytool submit "$DMG" --keychain-profile "$PROFILE" --wait
xcrun stapler staple "$DMG"
spctl -a -t open --context context:primary-signature -vv "$DMG"
echo "== Done: $DMG"
