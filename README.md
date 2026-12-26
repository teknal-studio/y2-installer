# TEKNAL STUDIO Y2 Updater

**Your crate in your pocket.**

A desktop app for Mac and Windows that installs [y2-rekordbox-player](https://github.com/teknal-studio/y2-rekordbox-player) on an Innioasis Y2, with no terminal and no other tools to find.

## What it will do

- **Install the ROM on a fresh Y2**, start to finish, inside one app.
- **Set your boot logo.** Keep the TEKNAL STUDIO logo, or use your own image. The app animates it and shows a preview first.

Planned for later: a guide to how the Y2 works, updates, and a way to send bug reports and feature requests.

## How it fits with the other repos

| Repo | What's in it |
| --- | --- |
| [teknal-studio/y2-rekordbox-player](https://github.com/teknal-studio/y2-rekordbox-player) | The ROM: its build, tools, theme, tests and docs. Its releases carry the kit this app downloads. |
| [teknal-studio/rockbox](https://github.com/teknal-studio/rockbox) | Our fork of Rockbox, the player inside the ROM. |
| teknal-studio/y2-installer (this one) | The desktop app. |

This repo contains no firmware. The app downloads Innioasis's stock firmware on your own computer and applies our changes there.

This project is not affiliated with rekordbox, AlphaTheta, Pioneer DJ or Innioasis.

## Developing

You need Rust, Node 22 or newer, and pnpm.

```bash
pnpm install
pnpm tauri dev      # run the app
pnpm check          # type-check the front end
cargo test --manifest-path src-tauri/Cargo.toml
```

The plan the app is built from is in `docs/superpowers/plans/`.

### Apple silicon releases

Build the bundled flasher with `flasher/build.sh` on Apple silicon. Align the
versions in `package.json`, `src-tauri/Cargo.toml` and
`src-tauri/tauri.conf.json` with the stable release tag (`v<version>`).

Before the first updater-enabled release, provision a Tauri updater signing key
with `pnpm tauri signer generate`. Store the private key outside the repository
and reuse the same key for later updates. Provide the contents of the matching
public key as `UPDATER_PUBLIC_KEY` when building the release. Provide the private
key file via `TAURI_SIGNING_PRIVATE_KEY_PATH` and its password via
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.

Run `scripts/release-mac.sh` with a Developer ID Application signing identity
(`SIGN_IDENTITY`) and a notarytool keychain profile (`NOTARY_PROFILE`). The
script staples the app before packaging it in both the DMG and the updater
archive. It signs the exact archive referenced in the manifest.
`NOTARY_PROFILE=skip` produces a local DMG only.

Upload the DMG, the `.app.tar.gz` archive, its `.sig` and `latest.json` from
the versioned output directory together on the stable GitHub release matching
the bundle version. Before making that release latest, use a separate HTTPS QA
feed and two builds signed by the same key to exercise **Update & Restart** on
an Apple silicon Mac. Confirm the newer version appears after relaunch and that
the public release assets are reachable without credentials.

Existing copies without the desktop updater need a one-time DMG install to
enter the update channel.

### Windows 11 x64

Download `TEKNAL-STUDIO-Y2-Updater-<version>-windows-x64-setup.exe` from
[GitHub Releases](https://github.com/teknal-studio/y2-installer/releases) and
run it. Open TEKNAL STUDIO Y2 Updater from the Start menu. The setup file
includes the flashing helper and can download WebView2 if Windows needs it.
To upgrade, close the app after any Y2 installation finishes and run the
newer setup file. To uninstall, use **Settings → Apps → Installed apps**.

If the app can't see your Y2, check that it's powered off, use the original
USB cable, and try another USB port. If Windows shows a device setup error
when you connect it, check the release notes for the USB setup tested for
that version.

#### Building the Windows release

Use a Windows x64 machine with PowerShell 7, Git for Windows, uv, the Rust
MSVC toolchain, Visual Studio C++ Build Tools, Node 22 or newer, and pnpm.
Build from the same revision and version as the matching Mac release. Use the
stable tag for that source, which must match the three app version files.

```powershell
pnpm install --frozen-lockfile
$version = node -p "require('./package.json').version"
pwsh -File scripts/release-windows.ps1 -ReleaseTag "v$version"
```

The script stages one EXE under `release/v<version>/` and prints its SHA-256.
For a signed build, put the Windows SDK's `signtool.exe` on PATH and supply
the signing certificate thumbprint using `WINDOWS_SIGNING_THUMBPRINT`. The
certificate's private key stays in the Windows signing environment.

Before publishing, install the staged EXE on a clean Windows 11 x64 system
with a standard user account. Check launch, paths containing spaces and
non-ASCII characters, upgrade and uninstall. Record observed Windows prompts
and any required signed USB driver setup. Verify timeout, close, retry and the
write warning, then flash a physical Y2 and check that it boots with the
default and a custom logo. Include the Windows version, signing status and
verified setup steps in the release notes.

Attach the tested EXE alongside the Mac DMG, archive, signature and
`latest.json` on the matching stable release. Verify the EXE download and
hash while signed out, and check the macOS updater links before making the
release latest.

## License

GPL-3.0-or-later. See `LICENSE`.

The license covers the code. The TEKNAL STUDIO name and logos are not licensed for reuse: if you publish your own version of this app, give it your own name and artwork.
