#!/bin/bash
# Build y2-flash, the bundled flashing engine, into src-tauri/binaries/y2-flash/.
#
# Needs uv (https://docs.astral.sh/uv/). Builds for the machine it runs on.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
out="$here/../src-tauri/binaries/y2-flash"
python_version="$(grep '^python=' "$here/PIN" | cut -d= -f2)"

"$here/fetch.sh"

if [ ! -x "$here/.venv/bin/python" ]; then
    uv venv -q --python "$python_version" "$here/.venv"
fi
uv pip install -q --python "$here/.venv/bin/python" -r "$here/requirements.txt"

rm -rf "$here/build" "$here/dist"
"$here/.venv/bin/python" -m PyInstaller --noconfirm --log-level WARN \
    --workpath "$here/build" --distpath "$here/dist" "$here/y2-flash.spec"

rm -rf "$out"
mkdir -p "$(dirname "$out")"
cp -R "$here/dist/y2-flash" "$out"
echo "built $out ($(du -sh "$out" | cut -f1))"
