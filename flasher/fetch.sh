#!/bin/bash
# Fetch the flashing engine's source at the pinned commit into flasher/upstream/.
#
# Only what the engine needs is fetched. The upstream repository is over
# 500 MB, most of it not source, so it is not a submodule.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
repo="https://github.com/y1-community/updater-ce-neo"
commit="$(grep '^commit=' "$here/PIN" | cut -d= -f2)"
dest="$here/upstream"

if [ -d "$dest/.git" ] && [ "$(git -C "$dest" rev-parse HEAD 2>/dev/null)" = "$commit" ]; then
    echo "upstream is already at $commit"
    exit 0
fi

rm -rf "$dest"
git init -q "$dest"
git -C "$dest" remote add origin "$repo"
git -C "$dest" sparse-checkout init --no-cone
(
    cd "$dest"
    # Git Bash must pass these repository-relative patterns to native Git verbatim.
    MSYS2_ARG_CONV_EXCL='*' git sparse-checkout set \
        '/src/' '/vendor/mtkclient/' '/requirements*.txt' '/LICENSE*' \
        '/macos.spec' '/build_macos.sh' '/README.md'
)
git -C "$dest" fetch -q --depth 1 --filter=blob:none origin "$commit"
git -C "$dest" checkout -q FETCH_HEAD

got="$(git -C "$dest" rev-parse HEAD)"
if [ "$got" != "$commit" ]; then
    echo "fetched $got, wanted $commit" >&2
    exit 1
fi
echo "upstream is at $commit"
