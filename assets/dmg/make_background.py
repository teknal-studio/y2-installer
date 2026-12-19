#!/usr/bin/env python3
"""Draw the picture behind the disk image's window: drag the app to Applications.

    python3 assets/dmg/make_background.py

Reads assets/brand/lockup-white.png and the heading font from node_modules,
writes assets/dmg/background.png (660 x 400) and background@2x.png. Needs
Pillow, and `pnpm install` to have run.

Finder draws its own icon labels, black in light mode and white in dark mode,
and nothing here can change that. So each icon sits on a tile whose violet is
light enough for black text and dark enough for white. The positions here must
match assets/dmg/settings.py. The bottom 40 px stay empty, because the window's
title bar takes its height out of the picture.
"""
import os

from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.join(HERE, "..", "..")
LOCKUP = os.path.join(HERE, "..", "brand", "lockup-white.png")
FONT = os.path.join(
    ROOT, "node_modules", "@fontsource", "chakra-petch", "files",
    "chakra-petch-latin-600-normal.woff",
)

W, H = 660, 400
SS = 4                       # supersampling, on top of the 2x picture
INK = (11, 11, 18)
PAPER = (244, 244, 248)
AQUA = (18, 238, 219)
TILE = (128, 85, 245)        # contrast about 4.5 with black and with white

APP = (180, 200)             # icon centres, as in settings.py
APPLICATIONS = (480, 200)
HEADING = "Drag the Y2 Updater into Applications"


def draw(scale):
    k = scale * SS
    img = Image.new("RGB", (W * k, H * k), INK)
    d = ImageDraw.Draw(img)

    def p(*values):
        return [int(round(v * k)) for v in values]

    # A tile under each icon and its label (a 96 px icon, two lines of text).
    for cx, cy in (APP, APPLICATIONS):
        d.rounded_rectangle(p(cx - 88, cy - 68, cx + 88, cy + 100), radius=18 * k, fill=TILE)

    # The arrow from one tile to the other.
    y = APP[1] + 8
    left, right = APP[0] + 88 + 26, APPLICATIONS[0] - 88 - 26
    d.line(p(left, y, right - 4, y), fill=AQUA, width=5 * k)
    d.line(p(right - 16, y - 14, right, y, right - 16, y + 14), fill=AQUA, width=5 * k, joint="curve")
    for x, yy in ((left, y), (right - 16, y - 14), (right - 16, y + 14), (right, y)):
        r = 2.5
        d.ellipse(p(x - r, yy - r, x + r, yy + r), fill=AQUA)

    font = ImageFont.truetype(FONT, 22 * k)
    d.text(p(W / 2, 72), HEADING, font=font, fill=PAPER, anchor="mm")

    lockup = Image.open(LOCKUP).convert("RGBA")
    height = 30 * k
    width = round(lockup.width * height / lockup.height)
    lockup = lockup.resize((width, height), Image.LANCZOS)
    lockup.putalpha(lockup.getchannel("A").point(lambda a: int(a * 0.6)))
    img.paste(lockup, ((W * k - width) // 2, 322 * k), lockup)

    return img.resize((W * scale, H * scale), Image.LANCZOS)


def main():
    draw(1).save(os.path.join(HERE, "background.png"))
    draw(2).save(os.path.join(HERE, "background@2x.png"))


if __name__ == "__main__":
    main()
