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

## License

GPL-3.0-or-later. See `LICENSE`.

The license covers the code. The TEKNAL STUDIO name and logos are not licensed for reuse: if you publish your own version of this app, give it your own name and artwork.
