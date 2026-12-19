"""How the disk image's window looks. Read by dmgbuild, from scripts/release-mac.sh.

The icon positions must match assets/dmg/make_background.py.
"""
import os

app = defines["app"]                # noqa: F821 (dmgbuild passes `defines`)
background = defines["background"]  # noqa: F821

format = "UDZO"
files = [app]
symlinks = {"Applications": "/Applications"}

default_view = "icon-view"
include_icon_view_settings = True
show_status_bar = False
show_tab_view = False
show_toolbar = False
show_pathbar = False
show_sidebar = False
window_rect = ((200, 120), (660, 400))

arrange_by = None
icon_size = 96
text_size = 12
icon_locations = {
    os.path.basename(app): (180, 200),
    "Applications": (480, 200),
}
