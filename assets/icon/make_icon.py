#!/usr/bin/env python3
"""Draw the app icon: a Y2 with the TK mark on its screen.

    python3 assets/icon/make_icon.py

Reads assets/brand/tk-mark.png, writes assets/icon/app-icon-1024.png. Needs
Pillow. The Y2 sits on an Ink rounded square, on the 1024 px macOS icon grid
(824 px shape, 100 px margin). The mark keeps its own colours and shape, on
black, with no shadow or glow, as the brand guide asks.
"""
import os

from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
MARK = os.path.join(HERE, "..", "brand", "tk-mark.png")
OUT = os.path.join(HERE, "app-icon-1024.png")

SIZE, SS = 1024, 4          # final size, supersampling
INK = (11, 11, 18)
BODY_TOP, BODY_BOTTOM = (226, 226, 220), (178, 178, 171)
BODY_EDGE = (120, 120, 114)
BEZEL = (16, 16, 20)
WHEEL = (244, 244, 240)
CENTRE = (166, 166, 160)


def s(v):
    return int(round(v * SS))


def rounded(draw, box, radius, **kw):
    draw.rounded_rectangle([s(v) for v in box], radius=s(radius), **kw)


def main():
    img = Image.new("RGBA", (s(SIZE), s(SIZE)), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    rounded(d, (100, 100, 924, 924), 185, fill=INK)

    # the Y2's body: a vertical silver gradient inside a rounded mask
    bx0, by0, bx1, by1 = 322, 152, 702, 872
    grad = Image.new("RGBA", (s(bx1 - bx0), s(by1 - by0)))
    gd = ImageDraw.Draw(grad)
    for y in range(grad.height):
        t = y / (grad.height - 1)
        gd.line([(0, y), (grad.width, y)], fill=tuple(
            int(a + (b - a) * t) for a, b in zip(BODY_TOP, BODY_BOTTOM)) + (255,))
    mask = Image.new("L", grad.size, 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        [0, 0, grad.width - 1, grad.height - 1], radius=s(52), fill=255)
    img.paste(grad, (s(bx0), s(by0)), mask)
    rounded(d, (bx0, by0, bx1, by1), 52, outline=BODY_EDGE, width=s(3))

    # screen: a black bezel, a black display
    sx0, sy0, sx1, sy1 = 350, 182, 674, 440
    rounded(d, (sx0, sy0, sx1, sy1), 20, fill=BEZEL)
    rounded(d, (sx0 + 14, sy0 + 14, sx1 - 14, sy1 - 14), 8, fill=(0, 0, 0))

    # click wheel
    cx, cy, r = 512, 660, 150
    d.ellipse([s(cx - r), s(cy - r), s(cx + r), s(cy + r)], fill=WHEEL)
    d.ellipse([s(cx - 56), s(cy - 56), s(cx + 56), s(cy + 56)], fill=CENTRE)

    # the TK mark, centred on the display
    mark = Image.open(MARK).convert("RGBA")
    mark = mark.crop(mark.getchannel("A").point(lambda a: 255 if a > 40 else 0).getbbox())
    w = s(196)
    mark = mark.resize((w, round(mark.height * w / mark.width)), Image.LANCZOS)
    mx = s((sx0 + sx1) / 2) - mark.width // 2
    my = s((sy0 + sy1) / 2) - mark.height // 2
    img.alpha_composite(mark, (mx, my))

    img.resize((SIZE, SIZE), Image.LANCZOS).save(OUT)
    print(OUT)


if __name__ == "__main__":
    main()
