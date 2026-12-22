# TEKNAL STUDIO Y2 Updater

**Your crate in your pocket.**

A desktop app for Mac and Windows that installs [y2-rekordbox-player](https://github.com/teknal-studio/y2-rekordbox-player) on an Innioasis Y2, with no terminal and no other tools to find.

> [!WARNING]
> **The app can't install anything yet.** It is being built: so far it opens an empty window. For now, install the ROM by following the [y2-rekordbox-player README](https://github.com/teknal-studio/y2-rekordbox-player#install).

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

## License

GPL-3.0-or-later. See `LICENSE`.

The license covers the code. The TEKNAL STUDIO name and logos are not licensed for reuse: if you publish your own version of this app, give it your own name and artwork.
